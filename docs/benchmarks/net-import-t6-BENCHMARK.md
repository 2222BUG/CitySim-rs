# net-import T6 基准报告（ADR-NEW-27 T6：50 万节点级）

- **日期**：2026-12-20
- **判据**：ADR-NEW-27「验证方法」T6 —— 50 万节点级基准：**解析/转换/内存/digest** 四项计量，报告入 docs/benchmarks/
- **规模判据**：净节点 2,868,151 ≥ 500,000 ✅（新加坡全城 fixture，规模远超判据）
- **输入 fixture**：`docs/benchmarks/fixtures/singapore-latest.osm.pbf`（39,115,146 B）
  - input_sha256 = `f786a63899e8a2edc3159c8bd452e688d490e92c2c7dae4781e2d291437d8cd5`
- **测试载体**：`crates/net-import/tests/stage4_t6.rs::t6_scale_benchmark_500k`（fixture 缺失时跳过并打印原因）
- **工具链**：rustc 1.100.0 / cargo 1.100.0，`--release`，单线程
- **复现命令**：`cargo test -p net-import --release --test stage4_t6 -- --nocapture`

## 四项计量（release 实测）

| 项 | 口径 | 计量结果 |
|---|---|---|
| **解析** | `parse_pbf`：PBF 解码 + 节点/way 收集 + input_sha256 计量 | osm_nodes=**2,919,686**；osm_ways=**501,586**；**1.483 s** |
| **转换** | `convert_parsed` 合计：junction 检测 + ENU 投影 + 双向边展开 + asset_sha256 计量 | net_nodes=**2,868,151**；net_edges=**6,510,331**；**4.122 s**（其中 digest 0.644 s，**净转换 ≈ 3.478 s**） |
| **内存** | 保留态精确 + 中间态估算（结构口径，见下） | 保留态 **625,934,045 B**（nodes 91,780,832 + edges 534,153,213 含 road_class 堆）；中间态估算 **206,313,128 B**；合计 **≈ 832 MB** |
| **digest** | `network_digest`：canonical 编码 + SHA-256，单独计量 | **0.644 s**；asset_sha256 = `52b7cc56e1a00a9416832e50b3302bafe63523bf9688ee07944effd658f9228d` |

补充计量：

- io_read（39 MB PBF 读盘）= **14.97 ms**；整链 ≈ **5.62 s**（io + parse + convert_total）
- **OS 口径**进程峰值工作集（测试进程整体，含 allocator 碎片/PBF 输入缓冲/代码段）= **1,496,854,528 B ≈ 1.40 GiB**——为结构性口径的上界参考，**非转换器净占用**（复现：运行 t6_scale_benchmark_500k 期间轮询 `Get-Process ... PeakWorkingSet64`）

## 内存口径公式（与 stage4_t6.rs 注释一致）

- **保留态精确**（size_of 口径）：`nodes.len() × size_of::<ImportedNode>()`（32 B/节点）+ `edges.len() × size_of::<ImportedEdge>()` + `Σ road_class.len()`（UTF-8 堆字节）
- **中间态估算**（公式口径，非分配器计量）：`osm_node_count × 48 B`（节点 BTreeMap 条目+坐标）+ `way_count × 80 B`（RawWay 头）+ `edges/2 × 8 B`（way 节点引用数组按折半展开边估算）
  - 验算：2,919,686×48 + 501,586×80 + 3,255,165×8 = 206,313,128 ✅

## canonical 摘要回归锚点（t6_asset_digest_golden 钉扎）

- 小网络（3 节点 2 边）asset_sha256 = `e03d86857cbeb83dd74c5ec5082f69a05f680106caac26865fb6767d044bea8d`
- 编码口径：域分隔前缀 `CitySim-net-import/asset/v1` + 节点计数/逐节点（id/x_mm/y_mm/osm_id 各 8B LE，id 升序）+ 边计数/逐边（id/from/to/length_mm/cost/osm_way_id 8B LE + seg_idx 4B LE + direction 1B + road_class u32 LE 长度前缀 UTF-8），SHA-256（hex）
- 敏感性（t6_asset_digest_deterministic）：坐标/cost/road_class 任一微变 → digest 必变

## 与旧记录的口径差异

- 旧 `net-import-singapore-BENCHMARK.md` 的「3.69 秒（release）/import < 2s（debug）」为整链单次墙钟（不同机器、未按四项拆解），且其「T6：确定性验证」小节实为 T1/T3 确定性口径，**非 ADR T6 四项计量**。本报告为 ADR T6 权威口径记录。
- debug profile 下同 fixture 全套测试（T2–T6）≈ 11 min（单次导入 ≈ 60–120 s）；CI 接入需设时长预算（见 decision-log 2026-12-20 条目）。

## 结论

**ADR-NEW-27 T6 判据达成**：解析/转换/内存/digest 四项计量齐备并入仓；规模 287 万节点（≥ 50 万判据）；asset_sha256 已钉黄金值可防回归漂移。配套测试 `stage4_t6.rs` 4/4 全绿（黄金 digest + 确定性/敏感性 + 分相等价 + 本基准）。
