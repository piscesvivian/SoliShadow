//! 对比页私有状态：当前打开的那一对图（A/B 下标、分割线、看法）。

use crate::state::Compare;

#[derive(Default)]
pub struct CompareState {
    /// 打开中的对比视图；None 表示在正常的结果页
    pub current: Option<Compare>,
}
