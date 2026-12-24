//! 原型 `design/prototype.html` 的排版 token 快照。
//!
//! 以前各块直接写 `text_xs` / `text_sm` / 目测 px，组件库的 `xs` 是 12 px，
//! 原型 `--fs-xs` 是 11 px，于是整页普遍偏大两三档。这里把原型的字号档位、
//! 圆角、间距、行高集中成常量，页面只引用名字，不再各写各的数值。
//!
//! 对应原型 CSS：
//! ```css
//! --fs-xs:11px; --fs-sm:12px; --fs-md:13px; --fs-lg:15px; --fs-xl:18px; --fs-2xl:22px;
//! --r-sm:4px; --r-md:6px; --r-lg:10px; --r-xl:14px;
//! --sp-1:2px; --sp-2:4px; --sp-3:8px; --sp-4:12px; --sp-5:16px; --sp-6:24px; --sp-7:32px;
//! ```

#![allow(dead_code)] // token 表按原型整体搬运，部分档位留给后续区块

/// 字号档位（px）。
pub(crate) mod fs {
    pub(crate) const XS: f32 = 11.;
    pub(crate) const SM: f32 = 12.;
    pub(crate) const MD: f32 = 13.;
    pub(crate) const LG: f32 = 15.;
    pub(crate) const XL: f32 = 18.;
    pub(crate) const XXL: f32 = 22.;
}

/// 圆角档位（px）。
pub(crate) mod radius {
    pub(crate) const SM: f32 = 4.;
    pub(crate) const MD: f32 = 6.;
    pub(crate) const LG: f32 = 10.;
    pub(crate) const XL: f32 = 14.;
}

/// 间距档位（px）。
pub(crate) mod space {
    pub(crate) const S1: f32 = 2.;
    pub(crate) const S2: f32 = 4.;
    pub(crate) const S3: f32 = 8.;
    pub(crate) const S4: f32 = 12.;
    pub(crate) const S5: f32 = 16.;
    pub(crate) const S6: f32 = 24.;
    pub(crate) const S7: f32 = 32.;
}

/// 结果页专属的排版/控件常量：原型的实际 class 值，不从组件库默认值猜。
pub(crate) mod control {
    /// `.tab` 页签文字（原型用的是 --fs-md=13，不是 11）
    pub(crate) const TAB_FS: f32 = 13.;
    /// `.tab .n` 页签里的组数
    pub(crate) const TAB_COUNT_FS: f32 = 11.;
    /// `.tab` 行高：26 px 药丸 + 轨道上下各 2 px
    pub(crate) const TAB_H: f32 = 26.;
    pub(crate) const TAB_TRACK_PAD: f32 = 2.;
    /// `.gname`
    pub(crate) const GROUP_NAME_FS: f32 = 13.;
    /// `.gmeta`
    pub(crate) const GROUP_META_FS: f32 = 11.;
    /// `.gsize`
    pub(crate) const GROUP_SIZE_FS: f32 = 12.;
    /// `.pv-row .k`
    pub(crate) const KV_LABEL_FS: f32 = 11.;
    /// `.pv-row` 值
    pub(crate) const KV_VALUE_FS: f32 = 12.;
    /// `.pv-row` 行高
    pub(crate) const KV_ROW_H: f32 = 19.;
    /// 底部统计条
    pub(crate) const STATUS_FS: f32 = 11.;
    /// `.tile-toggle`：原型 20，用户要求 22–24；取 22（再把 `.tile-sub` 的
    /// margin-top 2 px 收进行内 gap，卡片总高仍与原型一致）
    pub(crate) const TILE_TOGGLE_H: f32 = 22.;
    /// `.chip`：26 高、左右 8 px、6 px 间距、4 px 圆角
    pub(crate) const CHIP_H: f32 = 26.;
    pub(crate) const CHIP_PAD: f32 = 8.;
    pub(crate) const CHIP_GAP: f32 = 6.;
    /// `.chip .ord`：15 px 方块、10 号数字
    pub(crate) const CHIP_ORD: f32 = 15.;
    pub(crate) const CHIP_ORD_FS: f32 = 10.;
    /// `.chip .dot-on` 的绿点直径
    pub(crate) const CHIP_DOT: f32 = 5.;
    /// `.badge`：缩略图角标 20 高 / 11 号字 / 左右 7 px
    pub(crate) const BADGE_H: f32 = 20.;
    pub(crate) const BADGE_PAD: f32 = 7.;
    /// `.pv-stage img` 的最大高度：舞台 12 px 内边距 + 260 + 12 = 284
    pub(crate) const PREVIEW_IMG_H: f32 = 260.;
    /// `.kbd` 键帽
    pub(crate) const KBD_H: f32 = 18.;
    pub(crate) const KBD_FS: f32 = 10.;
    /// `.tile-body` 内边距
    pub(crate) const TILE_PAD: f32 = 8.;
    /// 卡片圆角：原型 r-md=6，用户要求 8–10
    pub(crate) const TILE_RADIUS: f32 = 10.;
    /// 缩略图圆角
    pub(crate) const THUMB_RADIUS: f32 = 6.;
    /// 预览图圆角
    pub(crate) const PREVIEW_RADIUS: f32 = 8.;
    /// `.grow` 行高
    pub(crate) const GROUP_ROW_H: f32 = 56.;
    /// `.grow` 圆角：原型 r-md（6 px）
    pub(crate) const GROUP_RADIUS: f32 = 6.;
    /// 组列表缩略图（原型 44，用户要求放大）
    pub(crate) const GROUP_THUMB: f32 = 52.;
}
