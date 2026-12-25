//! 页面、页签、排序口径与规则开关：结果的"看法"层，不含数据本身。
//!
//! 这些枚举只决定"怎么看"，改它们不会动判定结果。
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Setup,
    Progress,
    Results,
    Cache,
    /// 旁挂设置页：从左下角齿轮进入，不在步骤导航里。
    Settings,
}

/// 结果页的排序口径。原型只有这三个：省空间最多、副本最多、时间最早。
///
/// 排序只改**显示顺序**，不动判定结果；切换后 selected 回到 0，
/// 免得选中态停在一个已经换了位置的组上。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Wasted,
    Copies,
    Created,
}

impl SortKey {
    pub const ALL: [SortKey; 3] = [SortKey::Wasted, SortKey::Copies, SortKey::Created];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Wasted => "释放空间",
            SortKey::Copies => "副本数",
            SortKey::Created => "创建时间",
        }
    }

    /// 组列表表头上那颗下拉按钮的文案（原型 `按可释放空间 ▾`）。
    pub fn button_label(self) -> &'static str {
        match self {
            SortKey::Wasted => "按可释放空间",
            SortKey::Copies => "按副本数",
            SortKey::Created => "按时间",
        }
    }
}

/// 结果页的三个页签：重复图片 / 重复文件 / 相似图片（感知重复）。
///
/// 「相似图片」不是字节重复，判定与删除都走不到它，所以 `matches` 恒为 false：
/// 它的数据来自 `sim_groups`，不参与"每组留一份"的规则链。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultTab {
    Images,
    Files,
    Similar,
}

impl ResultTab {
    pub const ALL: [ResultTab; 3] = [ResultTab::Images, ResultTab::Files, ResultTab::Similar];

    pub fn label(self) -> &'static str {
        match self {
            ResultTab::Images => "重复图片",
            ResultTab::Files => "重复文件",
            ResultTab::Similar => "相似图片",
        }
    }

    pub fn matches(self, g: &GroupRow) -> bool {
        let image = g.files.iter().any(|f| f.is_image());
        match self {
            ResultTab::Images => image,
            ResultTab::Files => !image,
            ResultTab::Similar => false,
        }
    }
}

/// 保留规则链的五个开关。顺序固定，先满足者胜（设计文档 D2/D3 / §4）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepRule {
    /// 无副本标记：`IMG_1.jpg` 让位给 `IMG.jpg`
    Marker,
    /// 文件名更短
    Shorter,
    /// 受保护文件夹优先
    Protected,
    /// 像素更高（只看图片；非图片两边都是未知，交给下一条）
    Pixels,
    /// 创建（修改）时间更早
    Older,
}

impl KeepRule {
    pub const ALL: [KeepRule; 5] = [
        KeepRule::Marker,
        KeepRule::Shorter,
        KeepRule::Protected,
        KeepRule::Pixels,
        KeepRule::Older,
    ];

    pub fn ord(self) -> usize {
        match self {
            KeepRule::Marker => 1,
            KeepRule::Shorter => 2,
            KeepRule::Protected => 3,
            KeepRule::Pixels => 4,
            KeepRule::Older => 5,
        }
    }

    /// 规则栏里的圈号。预览解释「保留/删除原因」时点这个名字，
    /// 用户就能和顶部「② 文件名更短」对上号，不必记顺序。
    pub fn mark(self) -> &'static str {
        match self {
            KeepRule::Marker => "①",
            KeepRule::Shorter => "②",
            KeepRule::Protected => "③",
            KeepRule::Pixels => "④",
            KeepRule::Older => "⑤",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            KeepRule::Marker => "无副本标记",
            KeepRule::Shorter => "文件名更短",
            KeepRule::Protected => "受保护文件夹",
            KeepRule::Pixels => "像素更高",
            KeepRule::Older => "创建更早",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            KeepRule::Marker => "IMG.jpg 留着，IMG (1).jpg 让位",
            KeepRule::Shorter => "名字更短的那份通常是原件",
            KeepRule::Protected => "命中的目录永远不进入待删",
            KeepRule::Pixels => "同一张图，留分辨率高的那份",
            KeepRule::Older => "按修改时间，早的优先保留",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RuleState {
    pub marker: bool,
    pub short: bool,
    pub protect: bool,
    pub pixels: bool,
    pub older: bool,
}

impl Default for RuleState {
    fn default() -> Self {
        // 与已验收原型一致：前三条默认开；像素/时间类的规则默认关。
        Self {
            marker: true,
            short: true,
            protect: true,
            pixels: false,
            older: false,
        }
    }
}

impl RuleState {
    pub fn on(&self, rule: KeepRule) -> bool {
        match rule {
            KeepRule::Marker => self.marker,
            KeepRule::Shorter => self.short,
            KeepRule::Protected => self.protect,
            KeepRule::Pixels => self.pixels,
            KeepRule::Older => self.older,
        }
    }

    pub fn toggle(&mut self, rule: KeepRule) {
        match rule {
            KeepRule::Marker => self.marker = !self.marker,
            KeepRule::Shorter => self.short = !self.short,
            KeepRule::Protected => self.protect = !self.protect,
            KeepRule::Pixels => self.pixels = !self.pixels,
            KeepRule::Older => self.older = !self.older,
        }
    }

    /// 规则栏右侧的一句人话，用来解释"为什么这张被保留"。
    pub fn summary(&self) -> String {
        let on: Vec<String> = KeepRule::ALL
            .iter()
            .filter(|r| self.on(**r))
            .map(|r| crate::i18n::t(r.label()).to_string())
            .collect();
        if on.is_empty() {
            crate::i18n::t("全部关：每组只按扫描顺序留第一份").to_string()
        } else {
            format!("{}{}", crate::i18n::t("先满足者胜："), on.join(" → "))
        }
    }
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Setup, Page::Progress, Page::Results, Page::Cache];

    pub fn title(self) -> &'static str {
        match self {
            Page::Setup => "扫描设置",
            Page::Progress => "扫描进度",
            Page::Results => "重复结果",
            Page::Cache => "缓存与索引",
            Page::Settings => "设置",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Page::Setup => "选文件夹、确认级别，然后开扫",
            Page::Progress => "看清每一步在读什么，随时可以停",
            Page::Results => "按组判定，一次改一批",
            Page::Cache => "已经算过的文件不重复读",
            Page::Settings => {
                "外观、语言与版本信息。这里不放扫描配置 —— 改这里不会让已有结果过期。"
            }
        }
    }
}
