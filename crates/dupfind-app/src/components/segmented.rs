//! 分段选择：灰色轨道 + 选中项浮起一块浅色药丸。
//!
//! 内部用组件库的 `ToggleGroup`（单选语义、焦点环、键盘都归组件），
//! 外观按原型覆盖：26px 高、12px 字、2px 内距、选中项 `group_box` 底色 + 600 字重。
//! 每一项的 `Toggle` 自带 `test_support`，所以 `id` 仍能被 driver 找到。

use std::rc::Rc;

use gpui_kit::component::button::{Toggle, ToggleGroup};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct Segmented {
    id: &'static str,
    items: Vec<(ElementId, SharedString)>,
    selected: usize,
    fill: bool,
    height: Option<f32>,
    pad_x: f32,
    pad_y: f32,
    gap: f32,
    on_select: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
}

impl Segmented {
    pub fn new(id: &'static str, items: Vec<(ElementId, SharedString)>, selected: usize) -> Self {
        Self {
            id,
            items,
            selected,
            fill: false,
            height: None,
            pad_x: 8.,
            pad_y: 6.,
            gap: 2.,
            on_select: None,
        }
    }

    /// 通栏模式：轨道与每个选项均分可用宽度（确认级别那一组）。
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// 定高（扫描设置里的分段是 26px；设置页靠上下内距撑高，保持原样）。
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let selected = self.selected;
        let fill = self.fill;
        let height = self.height;
        let pad_x = self.pad_x;
        let pad_y = self.pad_y;
        let on_select = self.on_select.clone();

        let group = ToggleGroup::new(self.id)
            .single()
            .p_0p5()
            .gap(px(self.gap))
            .rounded(px(6.))
            .bg(t.muted)
            .when(fill, |el| el.flex_1().min_w_0().w_full())
            .children(
                self.items
                    .into_iter()
                    .enumerate()
                    .map(move |(ix, (item_id, label))| {
                        let active = ix == selected;
                        let mut toggle = Toggle::new(item_id)
                            .checked(active)
                            .min_w_0()
                            .px_0()
                            .py_0()
                            .rounded(px(4.))
                            // 无障碍名沿用组件库的 tooltip 通道：不影响可见文案，读屏仍能念出选项。
                            .tooltip(label.clone());
                        if fill {
                            toggle = toggle.flex_1();
                        }
                        if let Some(height) = height {
                            toggle = toggle.h(px(height));
                        }
                        let mut pill = div()
                            .px(px(pad_x))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .text_size(px(12.))
                            .when(active, |el| {
                                el.bg(t.group_box)
                                    .text_color(t.foreground)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!active, |el| el.text_color(t.muted_foreground))
                            .child(label);
                        if fill {
                            pill = pill.w_full();
                        }
                        if height.is_some() {
                            pill = pill.h_full();
                        } else {
                            pill = pill.py(px(pad_y));
                        }
                        toggle.child(pill)
                    }),
            )
            .on_click(move |checks: &Vec<bool>, window, cx| {
                // 单选组再点当前项会全 false；保持原选中，不把选择清空。
                let Some(ix) = checks.iter().position(|&checked| checked) else {
                    return;
                };
                if let Some(handler) = on_select.as_ref() {
                    handler(ix, window, cx);
                }
            });

        if fill {
            div()
                .flex_1()
                .min_w_0()
                .child(group)
                .into_any_element()
        } else {
            group.into_any_element()
        }
    }
}
