//! 合成数据集：按"相机 JPEG"的量级造 **共享头 + 随机体** 的文件。
//!
//! 为什么要造而不是直接拿真图：命题是"前缀窗口取多大才够"，答案取决于
//! **不同文件在头部共享多少字节**。真图库的共享头长度不受控，没法逐格扫描；
//! 这里把它变成一个显式参数，结论才能被质疑、被复现、被反驳。
//!
//! 生成规则（每组的共享头长度在 0 / 2 KiB / 8 KiB / 32 KiB 之间轮转，
//! 覆盖"完全无关的二进制"到"同机型连续拍摄"的整段谱）：
//!
//! ```text
//! 组 g 的基底文件 = 共享头(H 字节) + 随机体
//!   base   ：基底本身
//!   copy   ：与 base 逐字节相同          → 前缀一定能定案（真重复）
//!   near   ：共享头相同、随机体不同      → 窗口 < H 时会变成假候选
//!   独苗 xN：自己的共享头（与任何文件都不同）+ 随机体
//! ```
//!
//! 落盘同时写一份 `manifest.json`：每个文件的类、所属组、大小。
//! 基准的"命中率"就是拿它当标准答案算出来的。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 共享头长度的轮转表。前两个是"几乎不共享"，后两个是"同机型/同编辑器导出"。
pub const HEADER_CYCLE: [u64; 4] = [0, 2 * 1024, 8 * 1024, 32 * 1024];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// 与同组 base 逐字节相同
    Copy,
    /// 共享头相同、内容不同
    Near,
    /// 独苗：同尺寸无对手
    Unique,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::Copy => "copy",
            Class::Near => "near",
            Class::Unique => "unique",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rec {
    /// 相对数据集根目录的路径（用 `/` 分隔，跨平台可读）
    pub rel: String,
    pub size: u64,
    pub class: Class,
    /// 重复组编号；独苗为 None
    pub group: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    pub seed: u64,
    pub files: Vec<Rec>,
}

impl Manifest {
    pub fn full(&self, root: &Path, r: &Rec) -> PathBuf {
        root.join(r.rel.replace('/', std::path::MAIN_SEPARATOR_STR))
    }
}

/// xorshift64*：只为可复现，不做密码学。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn fill(&mut self, buf: &mut [u8]) {
        let mut i = 0;
        while i < buf.len() {
            let v = self.next().to_le_bytes();
            let n = v.len().min(buf.len() - i);
            buf[i..i + n].copy_from_slice(&v[..n]);
            i += n;
        }
    }

    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        lo + self.next() % (hi - lo + 1)
    }
}

/// "文件头"：以 JPEG SOI 开头，后面是确定性填充，组内所有文件完全一致。
fn header(len: u64, group: u32) -> Vec<u8> {
    let mut v = vec![0u8; len as usize];
    if len >= 4 {
        v[0] = 0xFF;
        v[1] = 0xD8;
        v[2] = 0xFF;
        v[3] = 0xE0;
    }
    // 头部内容由组号决定：同组一致，跨组不同。
    let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ (group as u64 + 1).wrapping_mul(0x1000_0001B3));
    let start = len.min(4) as usize;
    r.fill(&mut v[start..]);
    v
}

pub struct GenSpec {
    pub dir: PathBuf,
    pub groups: u32,
    pub unique: u32,
    /// 每组基底文件的目标大小（会上下浮动 ±25%，制造多个尺寸桶）
    pub size: u64,
    pub seed: u64,
}

pub fn generate(spec: &GenSpec) -> std::io::Result<Manifest> {
    let mut rng = Rng(spec.seed | 1);
    let mut files = Vec::new();
    let dir = &spec.dir;
    fs::create_dir_all(dir)?;

    for g in 0..spec.groups {
        let hdr_len = HEADER_CYCLE[(g as usize) % HEADER_CYCLE.len()];
        // 头不能超过文件本身，否则"共享头"覆盖了整份文件。
        let size = rng
            .range(spec.size * 3 / 4, spec.size * 5 / 4)
            .max(hdr_len + 4096);
        let hdr = header(hdr_len, g);
        let mut base = vec![0u8; size as usize];
        base[..hdr.len()].copy_from_slice(&hdr);
        rng.fill(&mut base[hdr.len()..]);

        let sub = format!("g{:05}", g);
        fs::create_dir_all(dir.join(&sub))?;

        let write = |bytes: &[u8], class: Class, rel: String| -> std::io::Result<Rec> {
            let mut f = fs::File::create(dir.join(&rel))?;
            f.write_all(bytes)?;
            Ok(Rec {
                rel,
                size: bytes.len() as u64,
                class,
                group: Some(g),
            })
        };

        files.push(write(&base, Class::Copy, format!("{sub}/base.jpg"))?);

        // 逐字节副本（真重复）
        files.push(write(&base, Class::Copy, format!("{sub}/copy.jpg"))?);

        // 近重复：共享头相同，体不同
        let mut near = base.clone();
        rng.fill(&mut near[hdr.len()..]);
        files.push(write(&near, Class::Near, format!("{sub}/near.jpg"))?);
    }

    for u in 0..spec.unique {
        let size = rng.range(spec.size * 3 / 4, spec.size * 5 / 4);
        let hdr_len = HEADER_CYCLE[(u as usize) % HEADER_CYCLE.len()];
        let hdr = header(hdr_len, spec.groups + u);
        let mut bytes = vec![0u8; size as usize];
        let take = hdr.len().min(bytes.len());
        bytes[..take].copy_from_slice(&hdr[..take]);
        rng.fill(&mut bytes[take..]);
        let rel = format!("u{:05}/only.jpg", u);
        fs::create_dir_all(dir.join(format!("u{:05}", u)))?;
        let mut f = fs::File::create(dir.join(&rel))?;
        f.write_all(&bytes)?;
        files.push(Rec {
            rel,
            size: bytes.len() as u64,
            class: Class::Unique,
            group: None,
        });
    }

    Ok(Manifest {
        seed: spec.seed,
        files,
    })
}
