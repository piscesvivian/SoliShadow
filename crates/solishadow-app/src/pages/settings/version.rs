//! 版本信息卡：6 行键值 + 数据目录说明。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(super) fn version_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut rows = v_flex().w_full().gap_4();
        for (ix, (key, value)) in [
            ("版本", env!("CARGO_PKG_VERSION").to_string()),
            ("功能里程碑", "v1.1".to_string()),
            ("内核", format!("solishadow-core {}", env!("CARGO_PKG_VERSION"))),
            ("界面框架", "GPUI · gpui-kit 1.0".to_string()),
            (
                "构建",
                if cfg!(debug_assertions) {
                    tr("Debug（本地）")
                } else {
                    tr("Release")
                }
                .to_string(),
            ),
            ("许可", "MIT".to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            rows = rows.child(KvRow::measured(
                match ix {
                    0 => "kv-ver-version",
                    1 => "kv-ver-milestone",
                    2 => "kv-ver-core",
                    3 => "kv-ver-ui",
                    4 => "kv-ver-build",
                    _ => "kv-ver-license",
                },
                key,
                value,
            ));
        }
        Card::with_id("head-version", "版本信息")
            .right(
                StatusTag::new(env!("CARGO_PKG_VERSION"))
                    .font(11.)
                    .pad(7., 0.)
                    .radius(3.)
                    .height(20.),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(rows)
                    .child(
                        div()
                            .id("version-note")
                            .test_support()
                            .mt_1()
                            .pt_3()
                            .border_t_1()
                            .border_color(t.border)
                            .text_size(px(12.))
                            .line_height(relative(1.6))
                            .text_color(t.muted_foreground)
                            .child(format!(
                                "{}：{}（{}）。{}",
                                tr("数据目录"),
                                data_dir_label(),
                                tr("偏好 / 索引 / 缩略图 / 删除记录"),
                                tr("结果只在本机，不上传。")
                            )),
                    ),
            )
            .into_any_element()
    }
}

/// 数据目录按原型写成 `%LOCALAPPDATA%\solishadow`；不在其下时退回真实路径。
fn data_dir_label() -> String {
    let dir = crate::prefs::base_dir();
    if let Some(base) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) {
        if let Ok(tail) = dir.strip_prefix(&base) {
            return format!("%LOCALAPPDATA%{}", tail.display());
        }
    }
    dir.display().to_string()
}
