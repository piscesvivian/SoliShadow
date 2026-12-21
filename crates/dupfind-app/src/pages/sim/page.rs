//! 相似图片页：感知重复的展示（设计文档 §8.8）。
//!
//! 与「重复图片」页刻意分开：相似图字节不同，不做"每组留一份"，也不进删除队列。
//! 这里只回答"哪些图看起来是同一张、像到什么程度"，处置交给用户自己去原目录处理。
//! 三栏结构与重复结果保持一致（列表 / 详情 / 预览位），只是没有判定语义。

use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(crate) fn render_similar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let mut rows: Vec<AnyElement> = vec![self.render_toolbar(window, cx)];
        if self.sim.running {
            rows.push(self.render_sim_progress(cx));
        }

        let body = if !self.similar && !self.sim.ever_run {
            self.sim_empty(
                cx,
                "相似图比对没有开启",
                "在「扫描设置」里打开「同时找相似图片」，重新扫描后会自动比对。",
                None,
            )
        } else if !self.sim.ever_run {
            // 开关是扫描开始后才生效的：上一轮没收集图片清单就只能重扫。
            if self.sim.images.is_empty() {
                self.sim_empty(
                    cx,
                    "还没有比对过相似图",
                    "上一轮没有收集图片清单：用「重新扫描」再跑一次，收尾时会自动比对。",
                    None,
                )
            } else {
                self.sim_empty(
                    cx,
                    "还没有比对过相似图",
                    "扫描完成后会自动比对；也可以直接比对上一轮收集到的图片。",
                    Some("开始比对"),
                )
            }
        } else if self.sim.groups.is_empty() {
            let failed = self.sim.failed;
            let scanned = self.sim.scanned;
            self.sim_empty(
                cx,
                "没有找到相似的图片",
                &format!("比对了 {scanned} 张图片，解码失败 {failed} 张。"),
                Some("重新比对"),
            )
        } else if self.sim_visible().is_empty() {
            self.sim_empty(
                cx,
                "没有匹配的相似组",
                "清掉搜索词再试一次。",
                None,
            )
        } else {
            self.sim_columns(cx)
        };

        PageShell::body(self.page_head(cx, self.sim_chip()), "sim-body", body)
            .rows(rows)
            .footer(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr(
                                "相似图只作参考：这些文件字节不同，不会进入删除队列；判断依据是 64 位 dHash 的汉明距离。",
                            )),
                    ),
            )
            .page_bg()
            .into_any_element()
    }

    fn sim_chip(&self) -> Option<String> {
        if self.sim.running {
            return Some(format!(
                "正在比对 {} / {} 张",
                self.sim.done_n,
                self.sim.total.max(1)
            ));
        }
        if !self.sim.ever_run {
            return None;
        }
        Some(format!(
            "{} 组相似 · 比对了 {} 张 · 失败 {} 张",
            self.sim.groups.len(),
            self.sim.scanned,
            self.sim.failed
        ))
    }

    pub(super) fn render_sim_progress(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let pct = if self.sim.total > 0 {
            (self.sim.done_n as f32 / self.sim.total as f32).clamp(0., 1.)
        } else {
            0.
        };
        h_flex()
            .id("sim-dock")
            .test_support()
            .w_full()
            .h(px(38.))
            .flex_shrink_0()
            .px_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .bg(t.muted)
            .child(div().text_xs().child(tr("相似图比对")))
            .child(
                ProgressBar::new(pct)
                    .width(160.)
                    .height(4.)
                    .track(t.background)
                    .fill(t.primary),
            )
            .child(
                div()
                    .text_xs()
                    .child(format!("{:.0}%", pct * 100.)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("{} / {} 张", self.sim.done_n, self.sim.total)),
            )
            .child(div().flex_1())
            .child(
                Button::new("sim-pause")
                    .label(if self.paused { tr("继续") } else { tr("暂停") })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx))),
            )
            .child(
                Button::new("sim-stop")
                    .label(tr("停止"))
                    .on_click(cx.listener(|this, _, _, cx| this.stop_scan(cx))),
            )
            .into_any_element()
    }

}
