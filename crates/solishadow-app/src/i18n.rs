//! 界面文案的中/英双语。
//!
//! 词典以**中文原文为键**：这样在调用点直接写 `tr("开始扫描")`，
//! 漏翻的句子会原样回落成中文，不会出现空标签或 `missing.key`。
//!
//! 为什么不建独立的 key 命名空间：这个项目的中文文案本身就是产品语言，
//! 一 hundred 多个 `setup.start` 之类的键既难读又难核对，改文案要跑两处。

use gpui_kit::*;

use crate::prefs;

/// 按当前语言返回文案。英文缺失时回落中文。
pub fn t(zh: &'static str) -> SharedString {
    if !prefs::en() {
        return zh.into();
    }
    match en(zh) {
        Some(x) => x.into(),
        None => zh.into(),
    }
}

/// 带占位符的文案：模板里每个 `{}` 按顺序吃掉一个参数。
///
/// 词典以中文原文为键，数字与单位混排的句子也只能整句当键：
/// `tf("已用 {} · 剩余 {}", &[&elapsed, &remain])`。
/// 参数多出来就接在末尾，模板多出来就原样留 `{}`，两种情况都不丢内容。
pub fn tf(zh: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let tpl = t(zh);
    let mut out = String::with_capacity(tpl.len() + 24);
    let mut rest: &str = tpl.as_ref();
    let mut args = args.iter();
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        match args.next() {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

fn en(zh: &str) -> Option<&'static str> {
    Some(match zh {
        // ── 导航 ──
        "设置" => "Settings",
        "进度" => "Progress",
        "结果" => "Results",
        "缓存" => "Cache",

        // ── 页头 ──
        "扫描设置" => "Scan settings",
        "扫描进度" => "Scan progress",
        "重复结果" => "Duplicates",
        "缓存与索引" => "Cache & index",
        "选文件夹、确认级别，然后开扫" => "Pick folders, choose a level, then scan.",
        "看清每一步在读什么，随时可以停" => {
            "See what each step reads. Stop anytime."
        }
        "按组判定，一次改一批" => "Decide per group, change a batch at a time.",
        "已经算过的文件不重复读" => "Files already hashed are never read twice.",
        "还没有结果：选定位置与确认级别后开扫" => {
            "No results yet: pick locations and a level, then scan."
        }

        // ── 设置页卡片 ──
        "扫描位置" => "Scan locations",
        "比对选项" => "Comparison options",
        "保护区（永不删除）" => "Protected folders (never deleted)",
        "保护区" => "Protected",
        "预计开销" => "Estimated work",
        "外观与语言" => "Appearance & language",
        "外观" => "Appearance",
        "主题" => "Theme",
        "立即生效" => "Instant",
        "跟随系统" => "System",
        "界面语言" => "Interface language",
        "版本信息" => "About",
        "版本" => "Version",
        "功能里程碑" => "Milestone",
        "内核" => "Core",
        "界面框架" => "UI toolkit",
        "构建" => "Build",
        "许可" => "License",
        "数据目录" => "Data folder",
        "主题只改配色，不改布局与字号；偏好保存到本机，下次启动沿用。" => {
            "The theme changes colors only, never layout or type scale. Saved on this machine and reused next launch."
        }
        "只换界面文案，不动文件名、路径与扫描结果。" => {
            "Changes interface copy only; file names, paths and results stay as they are."
        }
        "偏好 / 索引 / 缩略图 / 删除记录" => {
            "preferences, index, thumbnails and the deletion log"
        }
        "结果只在本机，不上传。" => {
            "Results stay on this machine and are never uploaded."
        }
        "孤影 — 图片去重" => "SoliShadow — Duplicate finder",
        "移入回收站…" => "Recycle Bin…",
        "外观、语言与版本信息。这里不放扫描配置 —— 改这里不会让已有结果过期。" => {
            "Appearance, language and version. No scan settings here, so nothing you change expires the current results."
        }
        "偏好会保存到本机，下次启动沿用。" => {
            "Preferences are saved on this machine and reused next launch."
        }
        "语言" => "Language",
        "深色" => "Dark",
        "浅色" => "Light",
        "中文" => "中文",
        "＋ 添加文件夹" => "+ Add folder",
        "＋ 添加保护文件夹" => "+ Add protected folder",
        "可以加多个磁盘与移动硬盘；慢盘建议先用采样确认跑一轮" => {
            "Add internal disks and USB drives alike; start slow drives with sample mode."
        }
        "比如放证件、原片、归档的目录；组内命中保护区的文件不会被勾成待删" => {
            "e.g. IDs, originals, archives. Files under protection are never marked for deletion."
        }
        "最小文件" => "Min size",
        "确认级别" => "Confirmation level",
        "采样窗口" => "Sample window",
        "位置数" => "Locations",
        "开始扫描" => "Start scan",
        "全量确认只对前缀 64 KiB 撞上的文件再读一遍全文；采样确认对大于 64 KiB 的文件只看前缀。" => {
            "Full level re-reads the whole file only when the prefix window collides; sample level reads just that window."
        }
        "采样窗口只决定前缀读多少：8 KB 读盘最少，同尺寸大文件更容易在前缀上撞车；这些假候选会被全量确认逐份读掉。窗口越大判别力越强，但也读得越多。" => {
            "The sample window only sets how much of each file forms the prefix. 8 KB reads least, so same-size large files collide more often; full level reads those false candidates and drops them. Larger windows discriminate better but read more."
        }
        "扫描不改动文件；任何删除都进回收站。" => {
            "Scanning never modifies files. Every deletion goes to the Recycle Bin."
        }

        // ── 确认级别（core 里的中文标签在界面侧换成英文）──
        "采样确认" => "Sample",
        "全量确认" => "Full hash",
        "全量 + 逐字节" => "Full + byte compare",

        // ── 阶段 ──
        "阶段" => "Stages",
        "枚举文件" => "Enumerate",
        "前缀哈希" => "Prefix hash",
        "全量校验" => "Full hash",
        "逐字节复核" => "Byte compare",
        "进行中" => "Running",
        "完成" => "Done",
        "等待" => "Waiting",
        "未开始" => "Not started",
        "这一轮的数字" => "This run",
        "扫描文件" => "Files scanned",
        "候选（同尺寸≥2）" => "Candidates (same size ≥ 2)",
        "前缀相同" => "Prefix matches",
        "已读" => "Bytes read",
        "读取失败" => "Read errors",
        "读取中…" => "Reading…",
        "无法预览这张图" => "Can't preview this file",
        "复制哈希" => "Copy hash",
        "文件流水" => "File stream",
        // 流水页签：五个口径互不兼职，说明随页签换，数字与列表长度同源。
        "错误" => "Errors",
        "扫过的每个文件，滚动到底自动跟随最新一行" => {
            "Every file the scan touched; scroll to the bottom and it follows the newest line"
        }
        "可能重复：前缀或全量哈希撞上了别的文件" => {
            "Possible duplicate: its prefix or full hash matched another file"
        }
        "不重复：同尺寸里只有它一个，没有可比对象" => {
            "Not a duplicate: alone at its size, so there was nothing to compare"
        }
        "不在扫描范围内：后缀与最小体积把它筛掉了" => {
            "Out of scan scope: the extension or the minimum size filter left it out"
        }
        "读取失败的文件" => "Files that could not be read",
        "{} 条 · {}" => "{} rows · {}",
        "跟随最后一行" => "Following the last line",
        "已往上翻看 · 回到底部继续跟随" => "Scrolled up · go back to the bottom to follow again",
        "等待第一个候选文件…" => "Waiting for the first candidate…",
        "扫描完成，没有找到重复文件" => "Scan finished, no duplicates found",
        "停止并查看已有结果" => "Stop and view results",
        "正在停止…" => "Stopping…",

        // ── 结果页 ──
        "重复组" => "Duplicate groups",
        "排序" => "Sort",
        "排序在组列表上方" => "Sorting sits above the group list",
        "释放空间" => "Space freed",
        "副本数" => "Copies",
        "创建时间" => "Created",
        "按可释放空间" => "Sort: space freed",
        "按副本数" => "Sort: copies",
        "按时间" => "Sort: time",
        "判定" => "Decision",
        "保留原因" => "Why kept",
        "删除原因" => "Why removed",
        "手动保留" => "Manual keep",
        "手动移入回收站" => "Manual: recycle",
        "保护文件夹 · 永不删除" => "Protected folder, never removed",
        "规则{} {}" => "Rule {} {}",
        "同组有更优的一份：规则{} {}" => "A better copy exists: rule {} {}",
        "全部规则打平，留下先扫到的那份" => "All rules tie, the first copy scanned stays",
        "同组打平，留下的是先扫到的那份" => "The group ties, so the first copy scanned stays",
        "大小" => "Size",
        "分辨率" => "Resolution",
        "修改时间" => "Modified",
        "所在磁盘" => "Disk",
        "保留规则" => "Keep rules",
        "① 名字更短优先" => "① Shorter name first",
        "② 无副本标记优先" => "② No copy marker first",
        "③ 保护区不删" => "③ Never delete protected",
        "边扫边看结果" => "Results while scanning",
        "还没有结果" => "No results yet",
        "还没有开扫" => "Not started",
        "候选" => "Candidates",
        "文件名 + 路径" => "Name + path",
        "保留/删除" => "Keep / delete",
        "预览" => "Preview",
        "没有可预览的图片" => "No image to preview",
        "只保留这张" => "Keep only this",
        "整组按规则" => "Whole group by rules",
        "对比" => "Compare",
        "关闭" => "Close",
        // ── 自绘标题栏 ──
        "孤影" => "SoliShadow",
        "图片去重" => "Duplicate finder",
        "最小化" => "Minimize",
        "最大化" => "Maximize",
        "还原窗口" => "Restore",
        "文件名" => "Name",
        "哈希" => "Hash",
        "这张图多大、什么时候改的" => "Size and last modified",
        "参与比对" => "In compare",
        "列表与对比只读 320px 缩略图，原图最多同时驻留一张；缩略图可随时清空重建。" => {
            "Lists and compare only read 320px thumbnails, with at most one full image in memory; thumbnails can be cleared and rebuilt anytime."
        }

        // ── 执行条 ──
        "组" => "Groups",
        "待删" => "To delete",
        "保留" => "Kept",
        "可释放" => "Reclaimable",
        "最近一次改判" => "Last change",
        "尚无改判" => "No changes yet",
        "重判" => "Re-apply",
        "撤销" => "Undo",
        "重做" => "Redo",
        "全部保留" => "Keep all",
        "移入回收站" => "Recycle Bin",
        "执行前确认" => "Confirm before applying",
        "下面是这次要执行的结果，确认后才会动文件。" => {
            "This is the result about to be applied. Nothing changes until you confirm."
        }
        "取消" => "Cancel",
        "保护区不动" => "Protected",
        "删除是移入回收站，可以还原；不会永久删除。" => {
            "Deleting moves files to the Recycle Bin. Nothing is permanently removed."
        }

        // ── 缓存页 ──
        "索引缓存" => "Hash index",
        "索引文件" => "Index file",
        "索引条目" => "Entries",
        "命中率" => "Hit rate",
        "缓存命中" => "Cache hits",
        "本轮扫描" => "This run",
        "本轮命中" => "Hits this run",
        "缩略图" => "Thumbnails",
        "缩略图占用" => "Thumbnail size",
        "已生成缩略图" => "Thumbnails generated",
        "清空缩略图" => "Clear thumbnails",
        "清空索引" => "Clear index",
        "索引已清空" => "Index cleared",
        "去「扫描设置」选好位置后开扫；扫描过程中也能切回来看" => {
            "Pick locations in Scan settings and start; you can switch back here while it runs."
        }

        // ── 对比 ──
        "拖动分割" => "Slider",
        "并排" => "Side by side",

        // ── 保护区操作 ──
        "保护此文件夹" => "Protect this folder",
        "取消保护此文件夹" => "Unprotect this folder",
        "保护此位置" => "Protect this location",
        "取消保护此位置" => "Unprotect this location",
        "保护中" => "Protected",
        "未设置 · 在扫描位置行点锁形按钮" => {
            "Not set · use the lock on a scan location"
        }
        "已加入保护区" => "Added to protected",

        // ── 规则链 / 结果页工具条 ──
        "保留策略" => "Keep rules",
        "无副本标记" => "No copy marker",
        "文件名更短" => "Shorter name",
        "受保护文件夹" => "Protected folder",
        "创建更早" => "Older first",
        "＋ 保护文件夹" => "+ Protect folder",
        "保护文件夹" => "Protected folders",
        "全部按规则判定" => "All decided by rules",
        "恢复规则结果" => "Restore rule result",
        "筛选文件名或路径" => "Filter name or path",
        "重新扫描" => "Rescan",
        "重复图片" => "Image duplicates",
        "重复文件" => "File duplicates",
        "返回扫描详情" => "Back to scan",
        "还原配置" => "Restore config",
        "配置已改，下面是旧配置的结果" => {
            "Config changed; these results use the old config"
        }
        "继续扫描" => "Continue scan",
        "为什么是空的？" => "Why is it empty?",
        "导出已有结果" => "Export current results",
        "剩下的不是没有重复，而是还没轮到" => {
            "The rest is not duplicate-free; it just hasn't been reached"
        }
        "保护" => "Protected",
        "删除" => "Delete",
        "保留最短名" => "Keep shortest name",
        "其余全部移入回收站…" => "Recycle all others…",
        "查看全部" => "View all",
        "改为删除" => "Mark delete",
        "改为保留" => "Mark keep",
        "在资源管理器中显示" => "Show in Explorer",
        "复制" => "Copy",
        "复制文件路径" => "Copy file path",
        "没有匹配的组" => "No matching groups",
        "没有找到重复文件" => "No duplicate files found",
        "没有找到重复图片" => "No duplicate images found",
        "个文件读取失败" => "file(s) failed to read",
        "详见扫描进度的「异常」筛选" => "see the Errors filter on the scan progress page",
        "可以换个位置、放宽最小文件，或用「重新扫描」再跑一遍" => {
            "Try another location, a smaller min size, or run Rescan again"
        }
        "清掉搜索词，或换一个页签 / 排序口径" => {
            "Clear the filter, or switch tab / sort"
        }
        "这一类还没有结果" => "Nothing in this tab yet",
        "扫描仍在进行，已确认的组会立刻出现在这里" => {
            "Scan is running; confirmed groups show up here immediately"
        }
        "换个关键词，或检查「只比对图片 / 最小文件」是否设得太严" => {
            "Try another keyword, or relax 'images only' / min size"
        }
        "每组至少保留一份" => "Keep at least one per group",
        "保护区的文件不会被删除" => "Protected files are never deleted",
        "没有可撤销的改判" => "Nothing to undo",
        "没有可重做的改判" => "Nothing to redo",
        "已复制完整哈希" => "Full hash copied",
        "已复制路径" => "Path copied",
        "已在资源管理器中定位" => "Located in Explorer",

        // ── 扫描页 / 吞吐 / 事件 ──
        "总进度" => "Overall progress",
        "读取吞吐" => "Read throughput",
        "产出" => "Output",
        "事件" => "Events",
        "全部" => "All",
        "跳过" => "Excluded",
        "唯一" => "Unique",
        "异常" => "Errors",
        "暂停" => "Pause",
        "继续" => "Resume",
        "已暂停" => "Paused",
        "等待第一个文件…" => "Waiting for the first file…",
        "暂无异常" => "No errors so far",
        "每段独立计时，慢盘上不做「一根条走到底」" => {
            "Each stage is timed on its own; no single bar pretending to cover everything."
        }
        "最近处理的 100 个文件" => "The last 100 files",
        "只记异常与决策" => "Errors and decisions only",
        "扫描不影响文件，任何删除都只进回收站" => {
            "Scanning never touches a file; every delete goes to the Recycle Bin."
        }
        "暂无异常：只记异常与决策，正常运行不刷屏" => {
            "No errors; only errors and decisions are logged"
        }
        "四段合计 · 30 次采样" => "Four stages · 30 samples",
        "四段合计 · 全程平均" => "Four stages · average",
        // 键必须与调用点逐字一致：这里写「快盘」而页面写「NVMe」，
        // 英文界面就会整句回落成中文（自审里「队列」那条的邻居）。
        "慢盘队列压到 1 并单独排序，不让它抢 NVMe 的带宽" => {
            "Slow drives are queued one at a time so they never steal NVMe bandwidth."
        }
        "并发按 CPU 核数并行读；USB / HDD 通常只有 30–120 MB/s，比 NVMe 慢一个数量级" => {
            "Reads run in parallel across CPU cores; USB / HDD usually reach 30–120 MB/s, an order of magnitude below NVMe."
        }
        "进入比对的候选" => "Candidates compared",
        "已确认重复组" => "Confirmed groups",
        "预计可释放" => "Estimated reclaim",
        "索引命中（免哈希）" => "Index hits (no rehash)",
        "按设置排除" => "Excluded by settings",
        "暂停不丢已算的部分，可继续" => "Pause keeps finished work; resume anytime",
        "边界：只比字节，不看画质" => "Boundary: bytes only, not visual similarity",

        // ── 扫描进度：标题 / 计数 / 时间 / 阶段细节（带占位符的整句当键）──
        "正在扫描" => "Scanning",
        "还没有选择扫描位置" => "No scan locations yet",
        "{} 个文件 · {} 个位置" => "{} files · {} locations",
        "已出 {} 组" => "{} groups so far",
        "已用 {} · 剩余 {}" => "Elapsed {} · remaining {}",
        "确认级别：{}" => "Level: {}",
        "估算中" => "Estimating",
        "{} 秒" => "{}s",
        "{} 分 {} 秒" => "{}m {}s",
        "{} 小时 {} 分" => "{}h {}m",
        "{} / {} 个文件" => "{} / {} files",
        "{} 个文件" => "{} files",
        "前缀窗口" => "prefix window",
        "抽检" => "Byte check",
        "FSCTL_ENUM_USN_DATA · 直读文件表，不走目录遍历" => {
            "FSCTL_ENUM_USN_DATA · read the file table directly, no directory walk"
        }
        "待定" => "Pending",
        "先试 NTFS 直读，拿不到卷句柄就回退目录遍历" => {
            "Tries a direct NTFS read first; falls back to a directory walk without a volume handle"
        }
        "逐目录读元数据 · 拿不到卷句柄时的回退路径" => {
            "Walks each directory's metadata; the fallback when no volume handle is available"
        }
        "单次顺序读 · 读满窗口即止，不多读一个字节" => {
            "One sequential read; stop at the window, not a byte more"
        }
        "从文件头读到尾，按物理位置排序 · 命中索引则不读" => {
            "Head to tail in physical order; skip the read when the index hits"
        }
        "只对即将删除的文件逐字节复核（可选档）" => {
            "Byte-by-byte check on files about to be deleted (optional level)"
        }
        "队列 {}" => "Queue {}",
        "读取失败 · {}" => "Read error · {}",
        "候选 {} · 跳过 {} · 异常 {}" => "{} candidates · {} skipped · {} errors",
        "候选 {} · 异常 {}" => "{} candidates · {} errors",
        "未配对" => "Unpaired",
        "候选组（待校验）" => "Candidate groups (unverified)",
        "索引命中（免读盘）" => "Index hits (no read)",
        "瞬时" => "Instant",
        "平均" => "Average",
        "剩余" => "Remaining",
        "已用" => "Elapsed",
        "还没有开始读盘" => "No disk reads yet",
        "本次扫描没有读取失败" => "No read errors in this scan",
        "这一类暂时没有记录" => "Nothing in this filter yet",
        "进度已保存，可中断后续扫" => "Progress is saved; stop and resume anytime",
        "已索引" => "Indexed",
        "未索引" => "Not indexed",

        // ── 缓存页：清理确认与结果提示 ──
        "清理缓存…" => "Clear cache…",
        "已索引文件" => "Indexed files",
        "索引大小" => "Index size",
        "清理索引缓存？" => "Clear the hash index?",
        "这会删掉本机索引文件里的 {} 条记录；原文件与已有扫描结果都不受影响，下次扫描重新计算。" => {
            "This removes {} records from the local index file. Source files and existing results are untouched; the next scan recomputes them."
        }
        "确认清理" => "Clear index",
        "已清空 {} 条索引条目 · 原文件不受影响" => {
            "Cleared {} index entries · source files untouched"
        }

        // ── 结果页工具条（数字整句当键，供结果页换 tr / tf）──
        "用时 {} · 读取 {}" => "Took {} · read {}",
        "{} 组" => "{} groups",
        "显示 {} 组 · 继续滚动加载" => "Showing {} groups · scroll for more",
        "撤销：{}" => "Undo: {}",
        "重做：{}" => "Redo: {}",
        "保留最旧名" => "Keep oldest name",
        "{} 个副本 · {} · {}" => "{} copies · {} · {}",
        "手动改判 {} 处" => "{} manual overrides",
        "切换组 ·" => "Switch group ·",
        "标记删除" => "Mark delete",

        // ── 设置项 ──
        "只比对图片" => "Images only",
        "非图片文件不参与比对，扫描更快" => {
            "Non-image files are left out of the comparison, so the scan stays fast"
        }
        "使用索引列表" => "Use index",
        "使用已索引的文件列表" => "Use the indexed file list",
        "支持多个磁盘与移动硬盘；慢盘会自动降级，不卡界面" => {
            "Multiple disks and USB drives are supported; slow media degrade automatically without freezing the UI."
        }
        "路径与修改时间都没变的文件直接复用全量哈希，不重读" => {
            "Reuse full hashes when path and mtime are unchanged"
        }
        "NTFS 直读枚举" => "Direct NTFS enumeration",
        "直接读 MFT，百万文件更快；需要管理员权限，拿不到卷句柄会自动回退目录遍历。整盘扫描收益最大，只扫小目录时会先枚举整卷，可能比遍历更慢" => {
            "Read the MFT directly for speed at million-file scale; needs admin, falls back to directory walking when unavailable. Best for whole-volume scans; small subfolders still enumerate the whole volume and may be slower."
        }
        "目录遍历" => "Directory walk",
        "NTFS 直读" => "Direct NTFS",
        "上轮走了目录遍历：没拿到卷句柄（直读需要管理员权限）或不在 NTFS 上。" => {
            "Last run used directory walking: no volume handle (direct reads need admin) or the volume is not NTFS."
        }
        "介质未知" => "Unknown media",
        "网络盘" => "Network drive",
        "未知介质" => "Unknown media",
        "检测到慢盘（HDD / USB / 网络盘）：建议先用采样确认跑一轮；采样窗口默认 8 KiB，读盘已经最省。" => {
            "Slow media detected (HDD / USB / network): try a sample-level run first; the default 8 KiB window already reads the least."
        }
        "上一轮候选" => "Last-run candidates",
        "前缀读取" => "Prefix read",
        "全量读取" => "Full read",
        "NVMe 预计" => "NVMe estimate",
        "本机介质" => "This drive",
        "USB 2.0 耗时" => "USB 2.0",
        "USB 2.0 参考" => "USB 2.0 reference",
        "从前缀续算到文件尾，不重读。这块盘本身就是 USB 2.0，只报一遍。" => "Continues from the prefix to the end of the file, no re-read. This drive is USB 2.0 itself, so the estimate is reported once.",
        "USB 2.0 预计" => "USB 2.0 estimate",
        "采样档不读全量" => "Sample mode reads no full content",
        "扫描一次后，这里按上一轮的真实字节量给出两块盘的预计耗时。" => {
            "After one scan, estimates use the previous run's real byte counts."
        }
        "同一份数据在两块盘上差 20 倍，所以分开报；慢盘可先看采样结果再补全量。" => {
            "The same data can differ 20× across drives, so both are reported."
        }

        // ── 缓存 / 删除记录 ──
        "删除记录" => "Deletion log",
        "最近一次" => "Last deletion",
        "文件数" => "Files",
        "体积" => "Size",
        "从回收站还原这批" => "Restore these from the Recycle Bin",
        "记录落在本机 ops.log（JSON Lines）；还原按记录里的回收站条目取回。" => {
            "Recorded in local ops.log (JSON Lines); restore uses the recorded Recycle Bin entries."
        }
        "还没有删除过文件。任何删除都只进回收站，并在这里留一条可还原的记录。" => {
            "No deletions yet. Every deletion goes to the Recycle Bin and leaves a restorable record here."
        }
        "免读字节" => "Bytes saved",
        "实际读盘" => "Disk read",
        "跳过（非图片）" => "Excluded (non-image)",
        "重建索引" => "Rebuild index",
        "索引是加速手段，不是真相来源：怀疑结果时用「重建索引」冷扫一次。" => {
            "The index is a speed-up, not the truth: rebuild it for a cold scan when in doubt."
        }
        "按 (路径, 大小, mtime) 记账：文件没动过就直接复用全量 BLAKE3，删完再扫不必重读；改过一个字节就自动重算。" => {
            "Keyed by (path, size, mtime): unchanged files reuse their BLAKE3, so rescanning after a delete is cheap; one changed byte triggers a rehash."
        }

        // ── 规则链 ──
        "规则" => "Rule",
        "像素更高" => "Higher resolution",
        "IMG.jpg 留着，IMG (1).jpg 让位" => "Keep IMG.jpg; IMG (1).jpg steps aside",
        "名字更短的那份通常是原件" => "The shorter name is usually the original",
        "命中的目录永远不进入待删" => "Folders that match never enter the delete queue",
        "同一张图，留分辨率高的那份" => {
            "Keep the higher-resolution copy of the same picture"
        }
        "按修改时间，早的优先保留" => "Keep the earliest modification time",
        "先满足者胜：" => "First match wins: ",

        // ── 相似图（v1.1）──
        "相似图片" => "Similar images",
        "同时找相似图片" => "Also find similar images",
        "精确重复之后按 dHash 找视觉相近的图；只在结果页作参考，不进删除队列" => {
            "After exact duplicates, cluster visually close images by dHash. Reference only; never queued for deletion."
        }
        "相似图比对没有开启" => "Similar-image comparison is off",
        "在「扫描设置」里打开「同时找相似图片」，重新扫描后会自动比对。" => {
            "Turn on \"Also find similar images\" in Scan settings; the next scan will compare them automatically."
        }
        "还没有比对过相似图" => "No similar-image run yet",
        "上一轮没有收集图片清单：用「重新扫描」再跑一次，收尾时会自动比对。" => {
            "The last scan did not collect an image list. Run \"Rescan\"; images will be compared when it finishes."
        }
        "扫描完成后会自动比对；也可以直接比对上一轮收集到的图片。" => {
            "It runs automatically after a scan; you can also compare images collected in the last scan."
        }
        "没有找到相似的图片" => "No similar images found",
        "没有匹配的相似组" => "No matching similar groups",
        "清掉搜索词再试一次。" => "Clear the search term and try again.",
        "开始比对" => "Compare now",
        "重新比对" => "Compare again",
        "去扫描设置" => "Go to Scan settings",
        "相似图比对" => "Similar-image comparison",
        "正在比对" => "Comparing",
        "相似图只作参考：这些文件字节不同，不会进入删除队列；判断依据是 64 位 dHash 的汉明距离。" => {
            "For reference only: these files differ byte-wise and are never queued for deletion; grouping uses Hamming distance on a 64-bit dHash."
        }
        "领队" => "Lead",
        "领队（基准）" => "Lead (baseline)",
        "相似组" => "Similar group",
        "相似度" => "Similarity",
        "尺寸" => "Dimensions",
        "路径" => "Path",
        "张" => "images",
        "显示" => "Show",
        "尺寸未知" => "Size unknown",
        "领队是尺寸最大的一张；其余每张的百分比都是与领队的 dHash 相似度。" => {
            "The lead is the largest image; each percentage is its dHash similarity to the lead."
        }

        // ── 结果页：工具条 / 执行条 / 详情 / 空态与中止诊断 ──
        "准备中" => "Preparing",
        "结果仍在增长，列表持续更新" => "Results are still growing; the list keeps updating",
        "撤销删除" => "Undo deletion",
        "移入回收站 · {}" => "Recycle Bin · {}",
        "结果已过期：改配置后必须重新扫描" => {
            "Results are stale: rescan after changing settings"
        }
        "没有待删文件" => "No files to delete",
        "先 dry-run 确认，再移入回收站" => "Dry-run first, then move to the Recycle Bin",
        "{} 文件" => "{} file",
        "{} 个内容相同的文件 · 可释放 {} · {}" => {
            "{} identical files · {} reclaimable · {}"
        }
        "还有 {} 个副本（共 {}）" => "{} more copies ({} in total)",
        "校验方式：大小 → 前缀 {} KB → 全量 BLAKE3。同组文件内容完全一致，可安全删除任意副本。" => {
            "Check: size → {} KB prefix → full BLAKE3. Files in a group are byte-identical, so any copy can go."
        }
        "校验方式：仅前缀 {} KB（采样档）。同组只代表前缀一致，删除前建议切到全量确认重扫。" => {
            "Check: {} KB prefix only (sample level). A group only means the prefixes match; switch to full level and rescan before deleting."
        }
        "{}\n全组 {} 份共用此哈希" => "{}\nAll {} copies in this group share this hash",
        "改配置必须重扫：否则你看到的组和实际规则不是一回事。" => {
            "A config change needs a rescan, or the groups you see no longer match the rules."
        }
        "旧结果基于「{}」，当前配置「{}」" => "Old results used \"{}\"; current config is \"{}\"",
        "已中止 · 还没有结果" => "Stopped · no results yet",
        "已中止 · 只确认了 {} 组" => "Stopped · {} groups confirmed",
        "停下时阶段：{}" => "Stopped at stage: {}",
        "已读 {} / 总 {}" => "Read {} / {} total",
        "队列里还有 {} 组" => "{} groups still queued",
        "小于 {} 的文件" => "Files under {}",
        "已按设置跳过" => "skipped per settings",
        "非图片类型" => "Non-image files",
        "已按「仅图片」过滤" => "filtered out by images only",
        "未开启「仅图片」" => "images only is off",
        "同尺寸无对手" => "No same-size partner",
        "已排除（不可能重复）" => "excluded (cannot be duplicates)",
        "已记入事件" => "logged in events",
        "字节不同但视觉相同" => "Different bytes, same look",
        "只有相似图能发现（v1.1）" => "only similar-image search finds these (v1.1)",
        "扫描仍在进行，组会陆续出现；中止后可查看「为什么是空的」" => {
            "A scan is running; groups appear as they are confirmed. After stopping, check Why is it empty?"
        }
        "可以换个位置、放宽最小文件，或检查是否开启了「只比对图片」" => {
            "Try another location, a smaller min size, or check whether images only is on"
        }
        "换个关键词，或切换上方分类" => "Try another keyword, or switch the tab above",
        "{} · {} · 最小 {}" => "{} · {} · min {}",
        "仅图片" => "Images only",
        "全部文件" => "All files",
        "文件" => "File",
        "未知" => "Unknown",

        // ── 扫描设置页：位置行 / 选项卡 / 预计开销 ──
        "拖入文件夹，或点击选择" => "Drop a folder, or click to pick",
        "可同时加入多个磁盘与移动硬盘；加入后自动识别介质类型" => {
            "Add several disks and USB drives at once; media type is detected automatically"
        }
        "{} 个位置 · {} 个文件" => "{} locations · {} files",
        "{} 个位置" => "{} locations",
        "{} 个文件 · " => "{} files · ",
        "{} · 读取约 {}" => "{} · reads ~{}",
        "尚未扫描 · {} · 读取约 {}" => "Not scanned · {} · reads ~{}",
        "更多选项" => "More options",
        "直接读 NTFS 文件表，跳过目录遍历；非 NTFS 盘自动回退" => {
            "Read the NTFS file table instead of walking directories; other volumes fall back"
        }
        "慢盘自动降级并提示" => "Fall back on slow drives",
        "预计超过 30 分钟时改用采样确认，结果里标明置信级别" => {
            "Switch to sample level past 30 minutes and label the confidence in results"
        }
        "候选文件" => "Candidates",
        "约 {}" => "~{}",
        "—（跳过）" => "— (skipped)",
        "NVMe 耗时" => "NVMe time",
        "SATA SSD 耗时" => "SSD time",
        "HDD 耗时" => "HDD time",
        "网络盘耗时" => "Network",
        "介质耗时" => "Media time",
        "只读前缀，最快。结果里会标注“采样确认”，适合先看一眼再决定要不要补跑。" => {
            "Prefix only, fastest. Results are labeled Sample; a good first look before a full pass."
        }
        "从前缀续算到文件尾，不重读。同一份数据在两块盘上差 20 倍，所以分开报。" => {
            "Continues from the prefix to the end of the file, no re-read. The same data can differ 20× across drives, so both are reported."
        }
        "对“即将删除”的文件再逐字节比一次，零误删，代价是再读一遍盘。" => {
            "Byte-compares the files about to be deleted for zero false deletes, at the cost of one more read."
        }
        "{} 个位置 · 最小 {} · {}" => "{} locations · min {} · {}",

        // ── 缓存与索引页 ──
        "索引覆盖 {} 个文件 · 本轮命中 {} 个候选" => {
            "Index covers {} files · {} candidates hit this run"
        }
        "索引状态" => "Index status",
        "v3 · 健康" => "v3 · Healthy",
        "删除之后再扫一次" => "Rescan after a delete",
        "上一次清掉了 {} 个重复文件。这些条目在索引里被标记为已删除，剩下的文件大小 / 修改时间 / 文件 ID 都没变，所以：" => {
            "The last run removed {} duplicate files. Their entries are marked deleted in the index; the remaining files kept their size / mtime / file ID, so:"
        }
        "枚举 {} 个文件 → 命中 {} 个候选 → 读图 {} → 结论：{} 组重复" => {
            "Enumerated {} files → {} candidates hit → read {} → {} duplicate groups"
        }
        "只有新增、被改过、以及上次没算过全量哈希的文件需要重读：这三种情况索引都帮不上忙，只能老老实实读盘；没有缓存时这一轮要重读 {}。" => {
            "Only new files, changed files and files without a full hash from last time need a read; the index cannot help there. Without the cache this run would read {}."
        }
        "缓存可用 {}%" => "{}% cacheable",
        "缓存可用 —" => "Cacheable —",
        "需要重读" => "Needs a read",
        "占用" => "On disk",
        "命中与失效" => "Hits & misses",
        "这次扫描省了多少" => "Saved this run",
        "命中 {}%" => "{}% hits",
        "命中缓存" => "Cache hits",
        "冷扫" => "Cold scan",
        "带缓存" => "With cache",
        "缓存策略" => "Cache policy",
        "使用索引缓存" => "Use hash cache",
        "关掉就每次都重读全盘 —— 只在怀疑索引算错时用" => {
            "Off means every run re-reads everything; use only when the index looks wrong"
        }
        "直接读文件表枚举；拿不到卷句柄时自动回退目录遍历" => {
            "Enumerate from the file table; fall back to directory walking without a volume handle"
        }
        "慢盘自动降级" => "Slow-drive fallback",
        "预计超过 30 分钟改用采样确认" => "Use sample level past 30 minutes",
        "索引只存“这个文件当时的内容哈希”，不存文件内容、不上传、不联网。删掉索引文件等于回到冷扫，不影响任何原文件。" => {
            "The index only stores each file's hash at the time it was read, never file contents, and nothing leaves this machine. Deleting it just means a cold scan next time; source files are untouched."
        }
        "还没有删除过文件。任何删除都只进回收站，并在这里留一条可还原的记录：删完再扫，没动过的文件不会再读一遍。" => {
            "No deletions yet. Every deletion goes to the Recycle Bin and leaves a restorable record here: rescanning after a delete never re-reads untouched files."
        }
        "路径 / 大小 / 修改时间 / 哈希" => "Path / size / mtime / hash",
        "直接复用全量哈希" => "Reuse the full hash",
        "新增或内容变过" => "New or changed",
        "结果页有清单" => "Listed on Results",
        "只比对图片时不计" => "Not counted with images only",
        "第二次扫同一批文件，成本主要是枚举（文件表），不是读图。" => {
            "A second pass over the same files mostly costs enumeration (the file table), not reads."
        }
        "免读字节只记真没读的那部分：采样档 = 窗口长度 × 命中数，全量档 = 文件大小。第二次扫同一批文件，成本主要是枚举（文件表），不是读图。" => {
            "Bytes saved counts only bytes truly not read: in sample mode window length × hits, in full mode the file size. A second pass over the same files mostly costs enumeration (the file table), not reads."
        }
        "重建 = 删除全部条目后冷扫一次。清理只删条目，不动任何原文件。" => {
            "Rebuild deletes every entry, then runs a cold scan. Clear only drops entries and never touches source files."
        }

        // ── 相似图片页 ──
        "正在比对 {} / {} 张" => "Comparing {} / {}",
        "{} 组相似 · 比对了 {} 张 · 失败 {} 张" => {
            "{} similar groups · {} images compared · {} failed"
        }
        "{} / {} 张" => "{} / {}",
        "比对了 {} 张图片，解码失败 {} 张。" => "Compared {} images; {} failed to decode.",
        "{} 张 · 相似度 {}–{}%" => "{} images · similarity {}–{}%",
        "{} 相似度 {}%" => "{} similarity {}%",
        "{} {} · {} {}–{}% · {}：{}" => "{} {} · {} {}–{}% · {}: {}",
        "停止" => "Stop",

        // ── 状态条 / toast ──
        "规则「{}」已切换" => "Rule \"{}\" toggled",
        "{} · {} 处 · 可撤销" => "{} · {} changes · undoable",
        "已撤销上一步 · {} 处" => "Undid last step · {}",
        "已重做 · {} 处" => "Redid · {}",
        "已清 {} 张缩略图" => "Cleared {} thumbnails",
        "已还原 {} 个文件" => "Restored {} files",
        "删除后判定历史已冻结；回退请用「撤销删除」" => {
            "Decisions are frozen after deleting; use Undo deletion to revert"
        }
        "全部关：每组只按扫描顺序留第一份" => {
            "All off: the first file in scan order is kept per group"
        }
        "只保留最旧的一份" => "Keep the oldest copy",
        "配置已改，结果已过期；请先重新扫描" => {
            "Config changed and results are stale; rescan first"
        }
        "没有需要删除的文件" => "Nothing to delete",
        "已把 {} 个文件移入回收站" => "Moved {} files to the Recycle Bin",
        "已把 {} 个文件移入回收站，可释放 {} · 可撤销" => {
            "Moved {} files to the Recycle Bin, freeing {} · undoable"
        }
        "删除失败：{}" => "Delete failed: {}",
        "没有可撤销的删除" => "Nothing to undo",
        "已从回收站还原 {} 个文件；重新扫描可看到它们" => {
            "Restored {} files from the Recycle Bin; rescan to see them"
        }
        "没有可还原的删除记录" => "No deletion record to restore",
        "已导出 {} 行：{}" => "Exported {} rows: {}",
        "导出失败：{}" => "Export failed: {}",
        "清空缩略图失败：{}" => "Clear thumbnails failed: {}",
        "清空索引失败：{}" => "Clear index failed: {}",
        "先添加扫描位置，再重建索引" => "Add scan locations before rebuilding the index",
        "检测到慢盘：预计全量读取超过 30 分钟，本轮已改用采样确认。" => {
            "Slow media detected: a full read would pass 30 minutes, so this run uses sample level."
        }
        "相似图：找到 {} 组（比对了 {} 张图片）" => {
            "Similar images: {} groups ({} images compared)"
        }
        "{} 个" => "{}",
        "还有 {} 个文件…" => "…and {} more files",
        "确认移入回收站 · {}" => "Move to Recycle Bin · {}",
        "正在生成缩略图…" => "Generating thumbnails…",
        "删除记录序列化失败：{}" => "Could not serialize the deletion log: {}",
        "读取回收站失败：{}" => "Could not read the Recycle Bin: {}",
        "回收站里找不到这批文件（可能已被清空）" => {
            "These files are gone from the Recycle Bin (it may have been emptied)"
        }
        "还原失败：{}" => "Restore failed: {}",
        "Debug（本地）" => "Debug (local)",
        "已还原到产出结果时的配置" => "Config restored to the one that produced these results",
        "已开启相似图：下次扫描结束后自动比对" => {
            "Similar images on: compared automatically when the next scan ends"
        }
        "已关闭相似图比对" => "Similar-image comparison off",

        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::en;
    use crate::state::{FeedFilter, KeepRule};

    /// 动态拼进界面的中文键（`tr(filter.hint())`、`tr(rule.label())`）不会被
    /// 静态扫描那套用例抓到，键里少一个字就静默回落成中文 —— 这里逐个钉住。
    #[test]
    fn dynamic_labels_all_have_english() {
        for f in [
            FeedFilter::All,
            FeedFilter::Candidate,
            FeedFilter::Unique,
            FeedFilter::Skipped,
            FeedFilter::Error,
        ] {
            assert!(en(f.hint()).is_some(), "流水页签说明缺英文：{}", f.hint());
        }
        for r in KeepRule::ALL {
            assert!(en(r.label()).is_some(), "规则名缺英文：{}", r.label());
        }
    }
}