//! 页面骨架：页头 + 若干通栏行 + 正文 + 可选底栏。
//!
//! 两种正文：
//! - `columns`：左主栏（flex_1）+ 右栏（默认 320px），设置/进度/缓存/扫描设置用的就是这套；
//! - `body`：整块正文，结果页与相似图页的三栏/空态直接塞进来。

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct PageShell {
    head: AnyElement,
    id: &'static str,
    rows: Vec<AnyElement>,
    main: Vec<AnyElement>,
    side: Vec<AnyElement>,
    body: Option<AnyElement>,
    footer: Option<AnyElement>,
    scroll: bool,
    padding: bool,
    page_bg: bool,
    side_w: f32,
}

impl PageShell {
    pub fn columns(head: impl IntoElement, id: &'static str) -> Self {
        Self {
            head: head.into_any_element(),
            id,
            rows: Vec::new(),
            main: Vec::new(),
            side: Vec::new(),
            body: None,
            footer: None,
            scroll: true,
            padding: true,
            page_bg: false,
            side_w: 320.,
        }
    }

    pub fn body(head: impl IntoElement, id: &'static str, body: impl IntoElement) -> Self {
        let mut shell = Self::columns(head, id);
        shell.body = Some(body.into_any_element());
        shell.scroll = false;
        shell.padding = false;
        shell
    }

    pub fn rows(mut self, els: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.rows.extend(els.into_iter().map(|el| el.into_any_element()));
        self
    }

    pub fn main(mut self, el: impl IntoElement) -> Self {
        self.main.push(el.into_any_element());
        self
    }

    pub fn side(mut self, el: impl IntoElement) -> Self {
        self.side.push(el.into_any_element());
        self
    }

    pub fn footer(mut self, el: impl IntoElement) -> Self {
        self.footer = Some(el.into_any_element());
        self
    }

    pub fn page_bg(mut self) -> Self {
        self.page_bg = true;
        self
    }
}

impl RenderOnce for PageShell {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let mut page = v_flex().size_full().min_h_0().min_w_0();
        if self.page_bg {
            page = page.bg(t.background).text_color(t.foreground);
        }
        page = page.child(self.head).children(self.rows);

        if let Some(body) = self.body {
            page = page.child(body);
        } else {
            let mut row = h_flex()
                .id(self.id)
                // 滚动容器本身也要进观测表：否则 `scroll id:setup-body` 查不到元素，
                // 「滚到底」这条只能靠肉眼截图判断。
                .test_support()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .items_start()
                .gap_6();
            if self.padding {
                row = row.px_6().pt_4().pb_6();
            }
            if self.scroll {
                row = row.overflow_y_scroll();
            }
            let main = v_flex().flex_1().min_w_0().gap_6();
            row = row.child(main.children(self.main));
            if !self.side.is_empty() {
                row = row.child(
                    v_flex()
                        .w(px(self.side_w))
                        .flex_shrink_0()
                        .gap_6()
                        .children(self.side),
                );
            }
            page = page.child(row);
        }

        if let Some(footer) = self.footer {
            page = page.child(footer);
        }
        page
    }
}
