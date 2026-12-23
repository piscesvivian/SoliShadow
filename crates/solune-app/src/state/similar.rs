//! 相似图（感知重复）：与精确重复分开的结果集，也不参与删除判定。
use gpui_kit::*;

use super::*;
use crate::i18n::t as tr;
use crate::services::scan::ScanJob;

impl AppState {
    pub fn set_similar(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.similar == on {
            return;
        }
        self.similar = on;
        if !on {
            self.sim.groups.clear();
            self.sim.images.clear();
            self.sim.ever_run = false;
        }
        self.last_action = Some(
            if on {
                tr("已开启相似图：下次扫描结束后自动比对")
            } else {
                tr("已关闭相似图比对")
            }
            .to_string(),
        );
        cx.notify();
    }

    /// 对上一轮收集到的图片重新跑一遍相似图（不必重扫）。
    pub fn start_similar(&mut self, cx: &mut Context<Self>) {
        if self.phase.is_active() || self.sim.running || self.sim.images.is_empty() {
            return;
        }
        let images = self.sim.images.clone();
        self.sim.running = true;
        self.sim.pending = true;
        self.sim.done_n = 0;
        self.sim.total = images.len() as u64;
        self.sim.failed = 0;
        self.sim.ever_run = false;
        // 相似图走一条新通道，但同样由 ScanJob 持有：暂停 / 停止的语义与扫描一致。
        self.job = Some(ScanJob::similar(images));
        cx.notify();
    }
}
