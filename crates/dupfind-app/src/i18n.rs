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
        "偏好 / 索引 / 缩略图 / 删除记录" => "preferences, index, thumbnails and the deletion log",
        "结果只在本机，不上传。" => "Results stay on this machine and are never uploaded.",
        "重影 — 图片查重" => "Chongying — Duplicate finder",
        "移入回收站…" => "Recycle Bin…",
        "外观、语言与版本信息。这里不放扫描配置 —— 改这里不会让已有结果过期。" => {
            "Appearance, language and version. No scan settings here, so nothing you change expires the current results."
        }
        "偏好会保存到本机，下次启动沿用。" => "Preferences are saved on this machine and reused next launch.",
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
        "未设置 · 在扫描位置行点锁形按钮" => "Not set · use the lock on a scan location",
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
        "配置已改，下面是旧配置的结果" => "Config changed; these results use the old config",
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
        "没有找到重复文件" => "No duplicates found",
        "可以换个位置、放宽最小文件，或用「重新扫描」再跑一遍" => {
            "Try another location, a smaller min size, or run Rescan again"
        }
        "清掉搜索词，或换一个页签 / 排序口径" => "Clear the filter, or switch tab / sort",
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
        "跳过" => "Skipped",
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
        "最近处理的 200 个文件" => "The last 200 files",
        "只记异常与决策" => "Errors and decisions only",
        "扫描不影响文件，任何删除都只进回收站" => {
            "Scanning never touches a file; every delete goes to the Recycle Bin."
        }
        "暂无异常：只记异常与决策，正常运行不刷屏" => {
            "No errors; only errors and decisions are logged"
        }
        "四段合计 · 30 次采样" => "Four stages · 30 samples",
        "四段合计 · 全程平均" => "Four stages · average",
        "慢盘队列压到 1 并单独排序，不让它抢快盘的带宽" => {
            "Reads run in parallel across CPU cores; USB / HDD usually reach 30–120 MB/s, an order of magnitude below NVMe."
        }
        "并发按 CPU 核数并行读；USB / HDD 通常只有 30–120 MB/s，比 NVMe 慢一个数量级" => {
            "Reads run in parallel across CPU cores; USB / HDD usually reach 30–120 MB/s, an order of magnitude below NVMe."
        }
        "进入比对的候选" => "Candidates compared",
        "已确认重复组" => "Confirmed groups",
        "预计可释放" => "Estimated reclaim",
        "索引命中（免哈希）" => "Index hits (no rehash)",
        "跳过改动" => "Skipped",
        "暂停不丢已算的部分，可继续" => "Pause keeps finished work; resume anytime",
        "边界：只比字节，不看画质" => "Boundary: bytes only, not visual similarity",

        // ── 设置项 ──
        "只比对图片" => "Images only",
        "跳过视频、文档与压缩包，扫描更快" => "Skip videos, documents and archives for a faster scan",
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
        "检测到慢盘（HDD / USB / 网络盘）：建议先用采样确认跑一轮；前缀窗口会自动降到 32 KiB。" => {
            "Slow media detected (HDD / USB / network): try a sample-level run first; the prefix window drops to 32 KiB automatically."
        }
        "上一轮候选" => "Last-run candidates",
        "前缀读取" => "Prefix read",
        "全量读取" => "Full read",
        "NVMe 预计" => "NVMe estimate",
        "本机介质" => "This drive",
        "USB 2.0 耗时" => "USB 2.0 time",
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
        "免读字节" => "Bytes avoided",
        "实际读盘" => "Actually read",
        "跳过（非图片）" => "Skipped (non-image)",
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
        "IMG.jpg 留着，IMG (1).jpg 让位" => {
            "Keep IMG.jpg; IMG (1).jpg steps aside"
        }
        "名字更短的那份通常是原件" => "The shorter name is usually the original",
        "命中的目录永远不进入待删" => "Folders that match never enter the delete queue",
        "同一张图，留分辨率高的那份" => "Keep the higher-resolution copy of the same picture",
        "按修改时间，早的优先保留" => "Keep the earliest modification time",
        "先满足者胜：" => "First matching rule wins: ",

        // ── 相似图（v1.1）──        "相似图片" => "Similar images",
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
        "显示" => "Show",
        "尺寸未知" => "Size unknown",
        "领队是尺寸最大的一张；其余每张的百分比都是与领队的 dHash 相似度。" => {
            "The lead is the largest image; each percentage is its dHash similarity to the lead."
        }

        _ => return None,
    })
}
