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

fn en(zh: &str) -> Option<&'static str> {
    Some(match zh {
        // ── 导航 ──
        "设置" => "Setup",
        "进度" => "Progress",
        "结果" => "Results",
        "缓存" => "Cache",

        // ── 页头 ──
        "扫描设置" => "Scan settings",
        "扫描进度" => "Scan progress",
        "重复结果" => "Duplicates",
        "缓存与索引" => "Cache & index",
        "选文件夹、确认级别，然后开扫" => "Pick folders, choose a level, then scan.",
        "看清每一步在读什么，随时可以停" => "See what each step reads. Stop anytime.",
        "按组判定，一次改一批" => "Decide per group, change a batch at a time.",
        "已经算过的文件不重复读" => "Files already hashed are never read twice.",
        "还没有结果：选定位置与确认级别后开扫" => "No results yet: pick locations and a level, then scan.",

        // ── 设置页卡片 ──
        "扫描位置" => "Scan locations",
        "比对选项" => "Comparison options",
        "保护区（永不删除）" => "Protected folders (never deleted)",
        "保护区" => "Protected",
        "预计开销" => "Estimated work",
        "外观与语言" => "Appearance & language",
        "外观" => "Appearance",
        "主题" => "Theme",
        "偏好会保存到本机，下次启动沿用。" => "Preferences are saved on this machine and reused next launch.",
        "语言" => "Language",
        "深色" => "Dark",
        "浅色" => "Light",
        "中文" => "中文",
        "＋ 添加文件夹" => "+ Add folder",
        "＋ 添加保护文件夹" => "+ Add protected folder",
        "可以加多个磁盘与移动硬盘，慢盘会自动降级为采样确认" => {
            "Add internal disks and USB drives alike; slow drives fall back to sample mode."
        }
        "比如放证件、原片、归档的目录；组内命中保护区的文件不会被勾成待删" => {
            "e.g. IDs, originals, archives. Files under protection are never marked for deletion."
        }
        "最小文件" => "Min size",
        "确认级别" => "Confirmation level",
        "位置数" => "Locations",
        "开始扫描" => "Start scan",
        "全量确认只对前缀 64 KiB 撞上的文件再读一遍全文；采样确认对大于 64 KiB 的文件只看前缀。" => {
            "Full level re-reads the whole file only when the first 64 KiB collides; sample level reads just that prefix for files above 64 KiB."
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
        "文件流水" => "File stream",
        "等待第一个候选文件…" => "Waiting for the first candidate…",
        "扫描进度" => "Scan progress",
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
        "保护区不动" => "Protected untouched",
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
        "还没有结果" => "No results yet",
        "去「扫描设置」选好位置后开扫；扫描过程中也能切回来看" => {
            "Pick locations in Scan settings and start; you can switch back here while it runs."
        }

        // ── 对比 ──
        "拖动分割" => "Slider",
        "并排" => "Side by side",

        // ── 保护区操作 ──
        "保护此文件夹" => "Protect this folder",
        "取消保护此文件夹" => "Unprotect this folder",
        "已加入保护区" => "Added to protected",

        _ => return None,
    })
}
