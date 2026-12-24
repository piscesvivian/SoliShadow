//! 扫描的生命周期：一个枚举，代替 `scanning` / `confirm_open` 这类布尔组合。
//!
//! ```text
//! 空闲 ──start_scan──▶ 枚举 ──进入前缀 / 全量 / 校验──▶ 哈希 ──Done──▶ 完成
//!   ▲                    │                              │
//!   │                    └─────────── Stopped ──────────┴──▶ 已中止
//!   └──────────────────────── start_scan（重扫）
//!
//! 完成 / 已中止 ──打开执行前确认层──▶ 待确认 ──执行或取消──▶ 完成
//! ```
//!
//! 为什么还留着 `scanning` / `stage` / `ever_scanned` 这几个字段：页面还在直接读它们。
//! 它们是由 [`AppState::set_phase`] **单向同步的投影**，新逻辑一律判 `Phase`。

use solishadow_core::Stage;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// 空闲：没有在扫，也没有可执行的结果
    #[default]
    Idle,
    /// 枚举：目录遍历 + 按大小分桶
    Enumerating,
    /// 哈希：前缀 → 全量 → 校验。这三段对界面是同一件事，只差进度细节
    Hashing,
    /// 待确认：结果页开了执行前的 dry-run 确认层
    Confirming,
    /// 完成：结果可用
    Done,
    /// 已中止：用户中途停的，结果只是半成品
    Aborted,
}

impl Phase {
    /// 扫描线程是否还在跑（暂停也算在跑）。
    pub fn is_active(self) -> bool {
        matches!(self, Phase::Enumerating | Phase::Hashing)
    }
}

impl AppState {
    /// 唯一的阶段迁移入口：改状态，同时把旧的布尔投影同步过去。
    pub(crate) fn set_phase(&mut self, next: Phase) {
        // 待确认层是纯 UI 状态，这里只做镜像，不覆盖扫描阶段。
        if next == Phase::Confirming {
            self.confirm_execute = true;
            return;
        }
        self.phase = next;
        // ── 兼容投影（第二步删）：界面还在读下面这几个字段 ──
        self.scanning = next.is_active();
        self.stage = match next {
            Phase::Enumerating => Some(Stage::Enumerate),
            // 哈希段里 stage 是进度细节（前缀 / 全量 / 校验），别被这里抹回前缀。
            Phase::Hashing => Some(match self.stage {
                Some(s) if s != Stage::Enumerate => s,
                _ => Stage::Prefix,
            }),
            _ => None,
        };
        self.ever_scanned |= matches!(next, Phase::Done | Phase::Aborted);
    }
}
