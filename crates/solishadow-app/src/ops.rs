//! 删除操作记录与还原。
//!
//! 判定有历史栈，删除也必须有一条可回退的路（设计文档 §8.9 / §5.2）：
//! 文件进回收站之后，判定再撤回就会变成"判定说保留、文件却在回收站"的矛盾态，
//! 所以执行删除时冻结判定历史，把回退能力交给回收站，并在这里留一条操作记录。
//!
//! 记录是 JSON Lines：一次删除一行，`serde_json` 读写——
//!
//! ```text
//! {"time":1797790578,"count":2,"bytes":4096,
//!  "paths":["D:\\a.jpg","D:\\b.jpg"],
//!  "items":[{"id":"C:\\$Recycle.Bin\\S-1-5-21\\$RXXXX.jpg","name":"$RXXXX.jpg",
//!            "parent":"D:\\","deleted_at":1797790578}]}
//! ```
//!
//! 一行一条的用处：追加不用改前面的记录，坏行（写到一半、手改坏）跳过即可，
//! 不会像单块文本那样一处损坏整批作废。条目 id 是回收站自己给的标识
//! （Windows 上是 `$R` 文件的解析名），还原优先按它精确取；老记录没有条目时
//! 退回"原始父目录 + 文件名"匹配。

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::i18n::tf;

/// 回收站里的一个条目。系统标识只有删完再去枚举才知道，所以随批次一起留下。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashEntry {
    /// 系统给的条目标识（Windows：`SIGDN_DESKTOPABSOLUTEPARSING` 的完整名）。
    pub id: String,
    /// 回收站里的名字。
    pub name: String,
    /// 删除前所在目录。
    pub parent: PathBuf,
    /// 进回收站的时间（unix 秒）。
    pub deleted_at: i64,
}

/// 一次删除的完整记录。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpRecord {
    /// 批次时间（unix 秒）。
    pub time: u64,
    /// 文件数。
    pub count: usize,
    /// 字节数。
    pub bytes: u64,
    /// 原始路径。
    pub paths: Vec<PathBuf>,
    /// 对应的回收站条目；枚举失败时为空，还原退回按原路径匹配。
    #[serde(default)]
    pub items: Vec<TrashEntry>,
}

fn log_path_in(dir: &Path) -> PathBuf {
    dir.join("ops.log")
}

fn log_path() -> PathBuf {
    crate::prefs::base_dir().join("ops.log")
}

/// 追加一块操作记录，并返回记录本身（本次会话的撤销靠它，不依赖再读一遍文件）。
///
/// 写盘失败不该影响删除本身——文件已经在回收站里了，所以错误只打一行 stderr。
pub fn append(paths: &[PathBuf], bytes: u64) -> OpRecord {
    let rec = build_record(paths, bytes);
    if paths.is_empty() {
        return rec;
    }
    if let Err(err) = append_record(&log_path(), &rec) {
        eprintln!("ops.log 写入失败：{err}");
    }
    rec
}

fn build_record(paths: &[PathBuf], bytes: u64) -> OpRecord {
    OpRecord {
        time: now(),
        count: paths.len(),
        bytes,
        paths: paths.to_vec(),
        items: lookup_entries(paths),
    }
}

fn append_record(path: &Path, rec: &OpRecord) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let line = serde_json::to_string(rec)
        .map_err(|e| std::io::Error::other(tf("删除记录序列化失败：{}", &[&e])))?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(f, "{line}")?;
    // fsync：这条记录是跨启动还原的唯一凭据，宁可多等一次磁盘。
    f.sync_all()
}

/// 删完立刻去回收站里对号，把条目 id 记下来。
///
/// 同一路径可能被删过多次：只留最近进回收站的那一条，与"后进先出"的还原口径一致。
fn lookup_entries(paths: &[PathBuf]) -> Vec<TrashEntry> {
    let Ok(items) = trash::os_limited::list() else {
        return Vec::new();
    };
    let wanted: HashSet<String> = paths.iter().map(|p| key(p)).collect();
    let mut newest: HashMap<String, TrashEntry> = HashMap::new();
    for item in items {
        let k = key(&item.original_path());
        if !wanted.contains(&k) {
            continue;
        }
        let entry = TrashEntry {
            id: item.id.to_string_lossy().to_string(),
            name: item.name.to_string_lossy().to_string(),
            parent: item.original_parent,
            deleted_at: item.time_deleted,
        };
        match newest.get(&k) {
            Some(prev) if prev.deleted_at > entry.deleted_at => {}
            _ => {
                newest.insert(k, entry);
            }
        }
    }
    let mut out: Vec<TrashEntry> = newest.into_values().collect();
    out.sort_by(|a, b| a.parent.cmp(&b.parent).then(a.name.cmp(&b.name)));
    out
}

/// 最近一条能解析的记录（下次启动仍能据此还原）。
///
/// 坏行直接跳过：写到一半或手改坏的那行不该连累整份记录。
pub fn last() -> Option<OpRecord> {
    last_at(&crate::prefs::base_dir())
}

fn last_at(dir: &Path) -> Option<OpRecord> {
    let text = std::fs::read_to_string(log_path_in(dir)).ok()?;
    text.lines()
        .filter_map(|line| serde_json::from_str::<OpRecord>(line).ok())
        .next_back()
}

fn key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// 还原成功后清空记录，保留"最近一次"这件事只对可还原的那一批负责。
pub fn clear() {
    clear_at(&crate::prefs::base_dir());
}

fn clear_at(dir: &Path) {
    let _ = std::fs::write(log_path_in(dir), "");
}

/// 按记录从回收站还原。返回找到并提交还原的文件数。
///
/// 优先用记录里的条目 id 精确取；老记录没有条目、或条目已不在回收站时，退回
/// "原始父目录 + 文件名"匹配——同名但来自别处的文件绝不能被顺手还原。
pub fn restore(rec: &OpRecord) -> Result<usize, String> {
    if rec.paths.is_empty() && rec.items.is_empty() {
        return Ok(0);
    }
    let items = trash::os_limited::list().map_err(|e| tf("读取回收站失败：{}", &[&e]))?;
    let by_id: HashSet<&str> = rec.items.iter().map(|e| e.id.as_str()).collect();
    let wanted: HashSet<String> = rec.paths.iter().map(|p| key(p)).collect();

    let mut picked = Vec::new();
    let mut seen = HashSet::new();
    // 后进先出：同一路径被删过多次时，还原最近放进回收站的那一份。
    for item in items.iter().rev() {
        let id = item.id.to_string_lossy().to_string();
        if by_id.contains(id.as_str()) && seen.insert(key(&item.original_path())) {
            picked.push(item.clone());
        }
    }
    if picked.is_empty() {
        for item in items.into_iter().rev() {
            let k = key(&item.original_path());
            if wanted.contains(&k) && seen.insert(k) {
                picked.push(item);
            }
        }
    }
    if picked.is_empty() {
        return Err(crate::i18n::t("回收站里找不到这批文件（可能已被清空）").to_string());
    }
    let n = picked.len();
    trash::os_limited::restore_all(picked).map_err(|e| tf("还原失败：{}", &[&e]))?;
    Ok(n)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("solishadow-ops-{}-{tag}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn record(tag: u64) -> OpRecord {
        OpRecord {
            time: 1_700_000_000 + tag,
            count: 2,
            bytes: 4096,
            paths: vec![PathBuf::from(r"D:\a.jpg"), PathBuf::from(r"D:\b.jpg")],
            items: vec![TrashEntry {
                id: r"C:\$Recycle.Bin\S-1-5-21\$RABCDEF.jpg".to_string(),
                name: "$RABCDEF.jpg".to_string(),
                parent: PathBuf::from(r"D:\"),
                deleted_at: 1_700_000_000,
            }],
        }
    }

    #[test]
    fn appends_one_json_line_per_batch() {
        let dir = scratch("append");
        let a = record(1);
        let b = record(2);
        append_record(&log_path_in(&dir), &a).unwrap();
        append_record(&log_path_in(&dir), &b).unwrap();

        let text = std::fs::read_to_string(log_path_in(&dir)).unwrap();
        assert_eq!(text.lines().count(), 2, "一次删除一行");
        let first: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(first["count"], 2);
        assert_eq!(first["bytes"], 4096);
        assert!(first["time"].is_u64());
        assert_eq!(first["paths"][0], r"D:\a.jpg");
        assert_eq!(
            first["items"][0]["id"],
            r"C:\$Recycle.Bin\S-1-5-21\$RABCDEF.jpg"
        );
        assert_eq!(first["items"][0]["parent"], r"D:\");
        assert_eq!(last_at(&dir), Some(b));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_lines_are_skipped() {
        let dir = scratch("bad");
        let a = record(3);
        let b = record(4);
        let (la, lb) = (
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap(),
        );
        // 首行截断、中间一行结构不对、末尾又半行：只认中间两条合法记录。
        std::fs::write(
            log_path_in(&dir),
            format!("{{\"time\":\n{{\"op\":1}}\n{la}\n{lb}\n{{\"time\":"),
        )
        .unwrap();
        assert_eq!(last_at(&dir), Some(b), "最后一条能解析的记录胜出");

        std::fs::write(log_path_in(&dir), format!("{la}\n{{\"time\":")).unwrap();
        assert_eq!(last_at(&dir), Some(a), "末尾坏行不影响前一条");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_file_or_missing_log_has_no_record() {
        let dir = scratch("empty");
        assert_eq!(last_at(&dir), None);
        clear_at(&dir);
        assert_eq!(last_at(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_empties_the_log() {
        let dir = scratch("clear");
        append_record(&log_path_in(&dir), &record(5)).unwrap();
        assert!(last_at(&dir).is_some());
        clear_at(&dir);
        assert_eq!(last_at(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
