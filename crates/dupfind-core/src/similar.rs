//! 感知重复（相似图）：64-bit dHash + 汉明距离 + BK-tree 检索。
//!
//! 内核只回答"两张图有多像"，不负责解码：解码依赖（`image`）留在命令行与
//! 桌面端，内核保持纯算法。调用方把图缩成 9×8 灰度后在 [`dhash`] 里换成 64 位
//! 指纹，再用 [`cluster`] 把指纹接近的聚成一簇。
//!
//! 为什么是 dHash 而不是 pHash：dHash 只比相邻像素的强弱关系，对曝光、白平衡、
//! 重新压缩都不敏感，也不需要 DCT；64 位的汉明距离阈值 8 是公开数据上"看起来
//! 一样"的常用线（设计文档 §8.8）。

/// dHash 位数。
pub const BIT_BITS: u32 = 64;

/// 相似判定的汉明距离上限（设计文档 §8.8：≤ 8）。
pub const MAX_DISTANCE: u32 = 8;

/// 9×8 灰度 → 64 位 dHash。
///
/// 输入必须是行优先的 72 字节：每行 9 个像素，相邻两个比大小得到 8 位，
/// 8 行共 64 位。宽高不对直接返回 0，让调用方按"指纹无效"处理。
pub fn dhash(grid: &[u8]) -> u64 {
    if grid.len() != 9 * 8 {
        return 0;
    }
    let mut out = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            let left = grid[y * 9 + x];
            let right = grid[y * 9 + x + 1];
            // 左亮于右记 1：纯色图两两相等，指纹全 0，本来就是"没有信息"。
            if left > right {
                out |= 1 << (y * 8 + x);
            }
        }
    }
    out
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// 汉明距离换成百分比（100 = 完全一致，阈值 8 时约 88%）。
pub fn similarity(dist: u32) -> u32 {
    let d = dist.min(BIT_BITS);
    ((BIT_BITS - d) * 100 + BIT_BITS / 2) / BIT_BITS
}

struct Node {
    hash: u64,
    /// 调用方给这条指纹的编号（这里是"第几张图"）。
    value: usize,
    /// 边权 = 与父节点的汉明距离。BK-tree 的检索剪枝靠它。
    children: Vec<(u32, usize)>,
}

/// BK-tree：把"汉明距离"当作度量空间的距离，查询最近邻时只走可能命中的分支。
///
/// 图片数量到万级时逐个两两比较是 O(n²)；BK-tree 在阈值 8 下平均只碰
/// 一小部分节点。聚类时每张图只查一次"有没有已经当领队的图"。
#[derive(Default)]
pub struct BkTree {
    nodes: Vec<Node>,
}

impl BkTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 同一指纹重复插入时只保留第一个：精确重复由字节哈希那一路负责，
    /// 这里再收一份只会让相似组里混进"完全一样"的图。
    pub fn insert(&mut self, hash: u64, value: usize) {
        if self.nodes.is_empty() {
            self.nodes.push(Node {
                hash,
                value,
                children: Vec::new(),
            });
            return;
        }
        let mut ix = 0usize;
        loop {
            let d = hamming(hash, self.nodes[ix].hash);
            if d == 0 {
                return;
            }
            let child = self.nodes[ix]
                .children
                .iter()
                .find(|(edge, _)| *edge == d)
                .map(|(_, child)| *child);
            match child {
                Some(next) => ix = next,
                None => {
                    let new = self.nodes.len();
                    self.nodes.push(Node {
                        hash,
                        value,
                        children: Vec::new(),
                    });
                    self.nodes[ix].children.push((d, new));
                    return;
                }
            }
        }
    }

    /// 返回所有与 `hash` 距离 ≤ `max` 的节点 `(编号, 距离)`。
    pub fn search(&self, hash: u64, max: u32) -> Vec<(usize, u32)> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![0usize];
        while let Some(ix) = stack.pop() {
            let node = &self.nodes[ix];
            let d = hamming(hash, node.hash);
            if d <= max {
                out.push((node.value, d));
            }
            // 三角不等式：子节点与查询的距离落在 [d-max, d+max] 之外时不可能命中。
            let (lo, hi) = (d.saturating_sub(max), d.saturating_add(max));
            for &(edge, child) in &node.children {
                if edge >= lo && edge <= hi {
                    stack.push(child);
                }
            }
        }
        out
    }
}

/// 一簇相似图：领队（第一张）加成员，成员带与领队的距离。
pub struct SimCluster {
    pub leader: usize,
    /// `(下标, 与领队的汉明距离)`，按下标升序。
    pub members: Vec<(usize, u32)>,
}

/// 领队聚类：按输入顺序逐张找"最近的领队"，距离 ≤ `max_dist` 就挂进去，
/// 否则自己当领队。只有 ≥ 2 张的簇会被返回。
///
/// 输入顺序由调用方决定（桌面端按文件大小从大到小，让高分辨率那份当领队）。
/// 距离 0 的（字节完全相同）不挂进相似簇：它们该出现在"重复文件"里。
pub fn cluster(hashes: &[u64], max_dist: u32) -> Vec<SimCluster> {
    let mut tree = BkTree::new();
    let mut leaders: Vec<usize> = Vec::new();
    let mut assigned: Vec<Option<(usize, u32)>> = vec![None; hashes.len()];

    for (ix, &h) in hashes.iter().enumerate() {
        let found = tree.search(h, max_dist);
        if found.iter().any(|&(_, d)| d == 0) {
            // 已经有一模一样的图当领队：交给精确重复那条线，不在这里重复计数。
            continue;
        }
        match found.into_iter().min_by_key(|&(_, d)| d) {
            Some((leader, dist)) => assigned[ix] = Some((leader, dist)),
            None => {
                tree.insert(h, ix);
                leaders.push(ix);
            }
        }
    }

    let mut by_leader: Vec<SimCluster> = leaders
        .into_iter()
        .map(|leader| SimCluster {
            leader,
            members: Vec::new(),
        })
        .collect();
    // 领队编号就是它在 leaders 里的位置（插入顺序），直接建索引表。
    let mut slot: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (ix, c) in by_leader.iter().enumerate() {
        slot.insert(c.leader, ix);
    }
    for (ix, hit) in assigned.iter().enumerate() {
        if let Some((leader, dist)) = hit {
            if let Some(&s) = slot.get(leader) {
                by_leader[s].members.push((ix, *dist));
            }
        }
    }
    by_leader.retain(|c| !c.members.is_empty());
    for c in &mut by_leader {
        c.members.sort_by_key(|(ix, _)| *ix);
    }
    by_leader
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成一张 9×8 的横向渐变：亮度从左到右递增。
    fn gradient() -> Vec<u8> {
        let mut g = vec![0u8; 72];
        for y in 0..8 {
            for x in 0..9 {
                g[y * 9 + x] = (x * 20) as u8;
            }
        }
        g
    }

    #[test]
    fn identical_grids_hash_equal() {
        let g = gradient();
        assert_eq!(dhash(&g), dhash(&g));
        assert_eq!(hamming(dhash(&g), dhash(&g)), 0);
        assert_eq!(similarity(0), 100);
        assert_eq!(similarity(MAX_DISTANCE), 88);
    }

    #[test]
    fn flipped_gradient_has_far_hash() {
        let g = gradient();
        let mut flipped = g.clone();
        for y in 0..8 {
            for x in 0..9 {
                flipped[y * 9 + x] = 255 - g[y * 9 + x];
            }
        }
        // 每行由递增变递减，比较符号完全翻转 ⇒ 64 位全不同。
        assert_eq!(hamming(dhash(&g), dhash(&flipped)), 64);
    }

    #[test]
    fn one_pixel_flip_touches_one_bit() {
        let g = gradient();
        let mut tweaked = g.clone();
        // 把第 0 行第 4/5 两个像素的关系翻过来：只该变 1 位。
        tweaked[4] = 200;
        tweaked[5] = 0;
        let d = hamming(dhash(&g), dhash(&tweaked));
        assert_eq!(d, 1, "只翻转一对相邻像素的关系，距离应为 1");
    }

    #[test]
    fn bk_tree_finds_neighbours_only() {
        let mut t = BkTree::new();
        t.insert(0b0000, 7);
        t.insert(0b1111_0000, 8);
        let near = t.search(0b0001, 2);
        assert_eq!(near, vec![(7, 1)]);
        assert!(t.search(0b1111_1111, 2).is_empty());
    }

    #[test]
    fn cluster_groups_near_and_skips_identical() {
        // 0 是领队，1/2 只差 1 位；3 与谁都差得多；4 与 0 完全相同（精确重复）。
        let hashes = [0u64, 1, 3, 0xFFFF_FFFF_FFFF_FFFF, 0];
        let groups = cluster(&hashes, MAX_DISTANCE);
        assert_eq!(groups.len(), 1, "只应有一簇相似图");
        let g = &groups[0];
        assert_eq!(g.leader, 0);
        assert_eq!(g.members, vec![(1, 1), (2, 2)]);
        // 下标 4 与领队距离 0，不进入相似簇。
        assert!(!g.members.iter().any(|(ix, _)| *ix == 4));
    }

    #[test]
    fn cluster_keeps_far_images_apart() {
        let hashes = [0u64, 0x00FF_00FF_00FF_00FFu64];
        assert!(cluster(&hashes, MAX_DISTANCE).is_empty());
    }
}
