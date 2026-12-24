//! 删除与还原：唯一碰回收站的地方。
//!
//! 调用方只提供"要删哪些路径"，回收站条目、可跨启动兑现的操作记录
//! 都在这里落盘（记录格式见 `crate::ops`）。

use std::path::PathBuf;

use crate::ops::OpRecord;

pub struct DeleteService;

impl DeleteService {
    /// 把一批文件全送进回收站，成功后才落一条操作记录。
    ///
    /// 记录失败不该反过来让删除"看起来失败"——文件已经在回收站里了，
    /// `crate::ops::append` 会自己把写盘错误打到 stderr。
    pub fn execute(paths: &[PathBuf], bytes: u64) -> Result<OpRecord, String> {
        trash::delete_all(paths).map_err(|e| e.to_string())?;
        Ok(crate::ops::append(paths, bytes))
    }

    /// 按记录从回收站还原，并清掉"最近一次"那条记录。
    ///
    /// 还原失败时记录必须留着：否则第二次点击就再也找不到这批文件了。
    pub fn restore(rec: &OpRecord) -> Result<usize, String> {
        let n = crate::ops::restore(rec)?;
        crate::ops::clear();
        Ok(n)
    }
}
