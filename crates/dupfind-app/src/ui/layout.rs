//! 全应用唯一的几何来源。
//!
//! 之前每页各自算 `frame.0 - NAV_W - 列表宽 - 预览宽`，一处加个 padding 另一处就溢出；
//! 而且 flex 子项默认 `min-height/width: auto`（= 内容尺寸），定高定宽会被内容顶破。
//! 现在：**尺寸只在这里算一次**，页里只负责摆内容。

use super::{BAR_H, LIST_W, NAV_W, PAGE_HEAD, PREVIEW_W, RULE_BAR_H};

/// 一套完整的页面几何（单位：DIP）。
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub win_w: f32,
    pub win_h: f32,
    /// 导航右侧、页面可用的宽度
    pub content_w: f32,
    /// 页头 + 规则栏 + 执行条之外，正文可用高度
    pub body_h: f32,
    /// 结果页额外的排序行高度（横跨三栏，不塞在左列里）
    pub sort_h: f32,
    /// 结果页三栏的实际高度 = body_h - sort_h
    pub results_h: f32,
    /// 结果页左列（组列表）
    pub list_w: f32,
    /// 结果页右列（预览）；0 表示这个宽度下收起
    pub preview_w: f32,
    /// 结果页中列（组详情）
    pub detail_w: f32,
    /// 设置 / 缓存页右栏
    pub side_w: f32,
    /// 设置 / 缓存页左栏
    pub main_w: f32,
    /// 执行条里"最近一次改判"的槽位；窄窗口下为 0
    pub slot_w: f32,
}

impl Layout {
    pub fn new(win_w: f32, win_h: f32) -> Self {
        Self::with_nav(win_w, win_h, NAV_W)
    }

    /// 导航展开时会变宽，可用宽度必须按实际导航宽度算，否则三栏会溢出窗口。
    pub fn with_nav(win_w: f32, win_h: f32, nav_w: f32) -> Self {
        let content_w = (win_w - nav_w).max(320.);
        // 排序行横跨三栏；它的高度从正文里扣掉，否则三栏会把执行条顶出窗口。
        let sort_h = 36.;
        let body_h = (win_h - PAGE_HEAD - RULE_BAR_H - BAR_H).max(160.);
        let results_h = (body_h - sort_h).max(120.);

        // 三档：宽屏按原型 308/372；960 DIP 逻辑屏下收窄；再窄就彻底收起预览。
        let (list_w, preview_w) = if win_w >= 1180. {
            (LIST_W, PREVIEW_W)
        } else if win_w >= 860. {
            (248., 296.)
        } else {
            (212., 0.)
        };
        // 中列低于 260 就没法放"文件名 + 路径"了，这时先牺牲预览。
        let preview_w = if content_w - list_w - preview_w < 260. {
            0.
        } else {
            preview_w
        };
        let detail_w = (content_w - list_w - preview_w).max(180.);

        let side_w = if content_w < 720. { 260. } else { 320. };
        let main_w = (content_w - side_w - 48. /* px_6 两侧 */ - 16. /* 列间距 */).max(240.);

        let slot_w = if content_w < 980. { 0. } else { 150. };

        Self {
            win_w,
            win_h,
            content_w,
            body_h,
            sort_h,
            results_h,
            list_w,
            preview_w,
            detail_w,
            side_w,
            main_w,
            slot_w,
        }
    }
}
