## 路网数据导入方案选型 裁决记录

- **署名：MiniMax-M3.1-Flash（minimax Code）**
- **裁决：有条件采纳** —— 采纳 **方案 D（osmpbf + 自建 OSM→CSR 转换器）为主线**；**否决**把方案 E（osmnxr-core）列为首选与 P1 必选项，仅保留为**可选的非权威离线分析层**；**否决**方案 G（wayfarer，MSRV 1.95 超核对线硬性出局）；**不采纳**方案 A 的本轮适配，**淘汰** B/C/F/H，**延后**转向限制与 XML 输入。
- **理由**：CitySim 侧已有 CSR + 稳定邻接序 + 构建期批量入口 + 确定性 A*（`crates/sim-network/src/lib.rs:421-455`、`crates/sim-pathfinding/src/lib.rs`），E 的两项核心卖点（"CSR 直连"、"路由现成"）在本网即**重复建设**，且引入 f64 权重与无预算/让步语义，无法进入权威路径；而简报的打分矩阵**逐项不可复算**（8 项全部对不上，D 低估 0.40），"E 领先 D 0.30"是算术产物，重算后 **E 与 D 同为 4.55**，按 osmnxr-core 实际成熟度（crates.io 总下载 22 次、2 个版本）计分则 **E 4.45 < D 4.55**。真正的选型风险不在库，而在**坐标系/代价单位/量化规则在仓库与 ADR 中零定义**——这一前置口径不补，任何方案的产物都无法验收。

### 对 Q1-Q8 的逐项意见

**Q1（E 是否正确选型／有无更优组合）：否，应选 D。**
E 的定位"CSR 有向图 + 路由算法库，零依赖"经源码核实为真（`osmnxr-core` `[dependencies]` 为空，HashMap/HashSet 出现 0 次），但对本网是**冗余**：
- CitySim 已有 CSR 且邻接序已钉死——`Network { edges: BTreeMap<u64,Edge>, offsets: Vec<u32>, adj_edge_ids: Vec<u64> }`，注释明写"CSR 静态拓扑：邻接条目按 (node_id, edge_id) 升序"（`sim-network/src/lib.rs:5-7`、`:421-437`、`:492` `rebuild_csr`）；
- 已有构建期批量入口 `Network::from_edges(edges: Vec<Edge>)`，注释明写"批量构造（构建期入口，非事务路径；一次 CSR 重建）"（`:449-455`）→ 导入器只需产出 `Vec<Edge>`，这正是 D 方案"集成成本 🟢 低"的**代码级依据**；
- 已有确定性 A\* 与预算让步模型（`sim-pathfinding`：`PathFinder::request_with_budget`、`BudgetPolicy`、`find_once`，ADR-NEW-24）→ osmnxr-core 的 Dijkstra/Yen/中心性/TSP 无法替换它，且其 `Vec<f64>` 结果与 SimScalar 定点不兼容。
- 成熟度实况：`osmnxr-core` 创建于 2026-10-30、仅 2 个版本、**crates.io 总下载 22 次**（最新 0.1.1，简报写的 0.1.0 已过期）→ 该维度应记 1 分而非简报的 2 分。
- **保留建议**：若后续确需 Yen's k 最短路 / 介数中心性 / 距离矩阵等**离线分析**能力，可把 osmnxr-core 放在非权威分析层（零依赖、MIT、无 HashMap 三项均实测成立），但**不得**用它替换 `sim-pathfinding` 的确定性 A\*。

**Q2（osmnxr-core License 是否兼容）：兼容 ✓（已核实）。**
`osmnxr-core` 0.1.0 与 0.1.1 的 `Cargo.toml` 均为 `license = "MIT"`，包内含 `LICENSE-MIT`（0.1.1 另有 `NOTICE`）→ MIT 与本项目 MIT/Apache-2.0 双许可发布**兼容**。附带核实：`rust-version = "1.81"`（简报记"未知"）≤ 1.89 ✓，edition 2021 ✓。

**Q3（自建转换器的确定性保证是否充分）：当前不存在，尚未充分；但可充分，且配方如下。**
必须满足（缺一即不成立）：
1. **只用 `ElementReader::for_each`**（`osmpbf-0.3.8/src/reader.rs:67`），**禁用 `par_map_reduce`**（`:119`）——osmpbf 依赖 rayon，其归约顺序不确定；并行只能做"分片离线并行 + 确定性归并"，不得进归约。
2. **两遍法**：way→node refs 累积于 `BTreeMap<way_id, …>`（禁 `HashMap`），way 按 id 升序处理；节点按 osm node id 升序；边按 `(from_rank, to_rank, way_id, seq)` 排序后再分配 ID。
3. **禁随机种子哈希**：不得使用 `std::collections::hash_map::DefaultHasher`/`RandomState`（每次进程不同）；若用内容派生哈希必须固定算法与种子并处理碰撞。
4. **投影与量化只做一次、集中在单一函数**（f64 lat/lon → 整数米制），舍入规则钉死（就近舍入）并写入 ADR；浮点仅存在于**离线导入进程**，不进权威路径。
5. **输入钉扎**：OSM 抽取本身会更新，"同输入同输出"的前提是输入不变 → 必须把 PBF 的 SHA-256、转换器版本、产物摘要三者绑定进资产元数据，否则"可复现"只是同一天的事故。
6. **离线资产化**：转换是构建期步骤，产物为版本化资产文件（不进 workspace 权威依赖闭包），运行时只读资产并按既有 digest 体系校验。

**Q4（方案 A 是否值得高成本适配／车道级是否必要）：本轮不必要，不采纳。**
实测风险比简报所列更重：
- **构建不可复现**：`osm2streets` 工作区有 **4 个无 rev/tag 固定的 git 依赖**——`geom = { git = "https://github.com/a-b-street/geom" }`（根 Cargo.toml:19）、`abstutil`（abstreet）、`osm-reader`、`muv-osm = { git = "https://gitlab.com/LeLuxNet/Muv" }`（含 GitLab 源）→ 同一 commit 的构建产物可能不同，直接违反"同输入同输出"的底层前提。
- **权威抽取路径存在 std HashMap**：`streets_reader/src/extract.rs:1,16,23,25,32,36,38` 以 `pub osm_node_ids: HashMap<HashablePt2D, NodeID>`、`pub traffic_signals: HashMap<…>`、`pub crossings: HashMap<…>` 作为**公开字段**（全工作区 HashMap 出现 17 处）→ 任何下游遍历即引入迭代序依赖。
- **简报表述需更正**："petgraph 用 HashMap（确定性风险）"不准确——petgraph 默认 `Graph` 为 Vec 支撑；真正的风险在 osm2streets 自身代码里的 `std::collections::HashMap`（HashMap 本身即禁入项，无论哈希函数是否确定）。
- 车道级信息（公交道/自行车道/环岛/双向分隔）的价值应作为**独立议题**（"是否做微观车辆与转向"）立项，而不是绑进本轮"导入真实路网"；License 方面 A 确为 Apache-2.0（仓库根 `LICENSE` 为 Apache License 2.0）✓，但许可不是此处瓶颈。

**Q5（osmnxr-core 的 CSR 与 CitySim `Network{BTreeMap<u64,Edge>}` 如何对接／有无精度损失）：可对接，但简报问错了问题——真正缺的是口径而非精度。**
- 对接面很小：CitySim 节点 ID 为**稠密 u64**（`sim-network/src/lib.rs:426` 注释"节点 ID 为稠密 u64（0..=max）"）→ 与 osmnxr-core 的 `usize` 稠密索引可一一映射（64 位下无损）；`Edge { id, a, b, cost: i64, geom: Vec<(i64,i64)> }`（`:74-79`）与 osmnxr-core 的 `(from: usize, to: usize, weight: f64)` 的差异集中在**权重与几何**。
- 精度损失可量化：weight f64→SimScalar 原始值（`simscalar`：Q32.32，`FRAC_BITS = 32`，`SimScalar(i64)`）相对误差 ~2^-32，可忽略；lat/lon→米制整数坐标的量化误差 < 0.5 米/节点（若用米制整数）。**但**投影公式（等距圆柱/局部 ENU）、原点选取、cost 单位（米/秒/tick）、量化舍入规则**在仓库与 ADR 中零定义**（对 `坐标系/CRS/WGS84/米/毫米`、`turn_restriction/转向限制` 的全仓 grep 全部零命中）→ 不补口径，导入产物无法验收，精度问题也就无从谈起。
- **结论**：不需要为对齐精度引入 osmnxr-core；需要的是一份**导入口径 ADR**（坐标系+原点+单位+舍入+ID 映射+输入哈希）。

**Q6（转向限制是否必要／P2 是否值得）：现阶段必要度不足，建议延后。**
- CitySim 现有寻路**无转向限制概念**（全仓 grep `turn_restriction / restriction / 转向限制` **零命中**）；`sim-pathfinding` 的模型是节点对寻路 + 预算让步 + 过期重算（ADR-NEW-24 确定性 A\* 细则），转向限制需引入"边→边"状态空间，与现有确定性/预算模型不兼容。
- 当前交通侧是**宏观 MFD 拟合**（sim-traffic 三角基本图/有理饱和/p-norm），不做微观车辆转向 → 转向限制对当前模拟目标无实证价值。
- 硬约束：**G（wayfarer-road-graph 0.8.0）`rust-version = "1.95"`**（简报记"未知"）→ **超 1.89 核对线**，且依赖 geo 0.33 + petgraph 0.8 + rayon 1.10 + rustc-hash，引入成本与不确定性风险都高于自建。
- 建议：转向限制延后到"是否做微观车辆"决策之后；届时用 osmpbf 已提供的 `Element::Relation` 自建解析（约 100–200 行），**不引入 wayfarer**。

**Q7（是否同时支持 XML 与 PBF）：只支持 PBF。**
确定性主线只需一条解析路径；XML 由外部工具（osmium/osmconvert）离线预转为 PBF，并在导入文档中固化该前置步骤与工具版本。理由：引入第二解析器=引入第二套确定性口径与维护面，收益为零。

**Q8（50 万节点城市的内存/耗时预算是否合理）：需先定义再预算；附估算（未实测，属未见证据）。**
- 数量级估算（按 50 万节点 / 约 100 万条有向边）：`Edge` 本体约 56 B + `geom` 每点 16 B + 堆分配与 BTreeMap 节点开销，合计约 **150–250 B/边 → 150–250 MB**；CSR `offsets: Vec<u32>`(50 万×4B≈2 MB) + `adj_edge_ids: Vec<u64>`(100 万×8 B≈8 MB) → 约 10 MB；合计 **约 0.2–0.4 GB** 量级（估算，未实测）。构建为单线程 BTreeMap 插入 + `rebuild_csr` 排序，秒级到十几秒量级（估算）。
- 结论：**性能不是本次选型的约束**（离线一次性资产化即可）；真正的约束是**资产的可复现与可归档**（输入哈希 + 转换器版本 + 资产摘要绑定）。建议同时定案：bbox 裁剪 + highway 复杂度过滤 + 资产分片/按需加载，避免把整城路网塞进每次运行的内存。

### 附加风险或建议（如有）

1. **打分矩阵不可复算（本轮新增的硬发现）**：以简报自给权重与单元格复算，**8 个方案的加权总分全部对不上**——A 2.750 vs 简报 2.85、B 3.450 vs 3.20、C 2.000 vs 2.15、**D 4.550 vs 4.15（低估 0.40）**、**E 4.550 vs 4.45**、F 3.000 vs 2.85、G 3.650 vs 3.55、H 3.200 vs 3.15；权重和 = 1.00 ✓ 权重本身无误。**重算后 E 与 D 同为 4.55（并列第一）**；若把 osmnxr-core 成熟度按实况（22 次下载 / 2 版本 / 7 周龄）记 1 分，则 **E 4.45 < D 4.55，D 反超**。→ 简报"首选 E"缺乏算术支撑，须先修正矩阵再引用。
2. **简报中的事实项过期/失准，建议逐项更正**：osmnxr-core 最新为 **0.1.1**（简报 0.1.0），其 MSRV 实为 **1.81**（简报"未知"）；wayfarer MSRV 实为 **1.95**（简报"未知"，属**超线**而非未知）；osmpbf 0.3.8 的 `rust-version` 实为 **1.88**（简报"≥1.70"）→ 距 1.89 核对线仅 1 个 patch 版本；osm2streets 主 crate 声明 `rust-version = "1.66"`（简报"≥1.75"），但其 4 个 git 依赖的实际 MSRV 未知。另 `streets_reader` 并非 crates.io 包（仅 GitHub 工作区成员），简报把它并列为 crate 易误导。
3. **"CSR 路网"命名不一致**：简报约束 5 把 `Network { edges: BTreeMap<u64,Edge> }` 称为"CSR 数据模型"，而代码中 CSR 只是**附加索引**（`offsets` + `adj_edge_ids`），权威边集合是 BTreeMap → 文档口径应统一，避免"CSR 直连"这类误判。
4. **输入可变性风险（新）**：OSM 抽取持续更新，"相同 OSM 输入 → 相同 CSR"的前提是输入不变 → 资产元数据必须绑定 PBF SHA-256。
5. **并行 API 的诱惑**：osmpbf 提供 `par_map_reduce`（rayon），性能需求应通过"分片离线并行 + 确定性归并"满足，而非在归约里并行；建议在导入器 crate 文档中显式禁用并说明理由。
6. **依赖落位**：osmpbf 只能进**非权威离线导入工具 crate**（不得进入权威 crate 依赖闭包，以免 flate2/protobuf/rayon 扩散），与本项目既有权威/非权威分层及 dep 规则一致；osmpbf 须以精确版本（=0.3.8）固定并登记 MSRV 1.88 的结论。
7. **工作量估算修正**：D 的"自建约 200–400 行"低估。含 highway 过滤、one-way 处理、junction split、几何与代价换算、ID 映射、错误处理与单测，建议按 **800–1500 行**估算，并单列"真实城市 fixture + R2 门禁接入"的验收工时；建议在决策记录中同时写入**工作量上限与止损点**（超限即回到选型复议）。
8. **本轮不涉及、但需挂账的风险**：`sim-core` 侧 MFD→降级通道冻结护栏的代码级证据仍未随材料提供（延续上一轮未决项）。

### 验证条件 / 修改要求（如有）

**前置（阻塞项，未完成不得开工）**

- **V1 口径补全（新增 ADR：OSM→CSR 导入口径）**：坐标系与投影公式、原点选取与固定方式（按 fixture 钉死，**不得运行时推导**）、cost 单位与含义、坐标/代价量化舍入规则、节点 ID 与边 ID 映射规则、资产元数据字段（输入哈希/转换器版本/资产摘要）。仓库与 ADR 现为零定义，**必须先补**。
- **V2 修正打分矩阵**：按简报自给权重与单元格重算并公示；若维持"E 首选"，须给出能复现 4.45 > 4.55 的单元格依据，并解释 D 的 0.40 差额来源。

**实现约束（主线路 D）**

- **V3 依赖与许可**：仅 `osmpbf = "=0.3.8"`（MIT OR Apache-2.0 ✓，rust-version 1.88 ≤ 1.89 ✓ 但仅 1 patch 余量 → 登记结论并固定精确版本）；仅落在**非权威离线导入工具 crate**；不引入任何 git 依赖、不引入第二个 OSM 解析器。
- **V4 确定性红线**：只用 `ElementReader::for_each`；禁 `par_map_reduce`；禁 `HashMap`/`HashSet` 迭代依赖；禁随机种子哈希；way/node/edge 处理顺序全部以 OSM ID 升序为唯一依据；投影与量化单一入口函数；转换器自身版本号写入资产元数据。
- **V5 验收证据（须随实现提交）**：①同一 PBF 两次转换产出**逐字节相同**的资产与相同摘要；②不同线程数/机器重复构建一致；③资产摘要接入既有 `sim-digest`/`sim-codec` 体系，并入 R2 确定性门禁（当前 R2 job 仍为 `if: false`，须一并启用）；④至少一个真实城市 fixture（建议北京小 bbox）落仓并附输入 SHA-256。
- **V6 离线资产化**：产物不进 workspace 权威依赖闭包；超大路网走 bbox 裁剪 + 复杂度过滤 + 分片按需加载。

**方案相关**

- **V7 方案 E**：若采纳，仅限非权威离线分析层；**不得**替换 `sim-pathfinding` 的确定性 A\*；f64 权重与 SimScalar 定点之间的换算口径须另行登记。
- **V8 方案 G**：**不采纳**（MSRV 1.95 超线）；转向限制需求延后，届时自建（osmpbf `Element::Relation`）。
- **V9 方案 A**：不采纳本轮适配；如未来因微观车辆需求重启，须先解决 4 个未固定 git 依赖的版本钉扎问题与 `streets_reader` 的 `std HashMap` 公开字段问题，并重新评审构建可复现性。
- **V10 输入格式**：仅 PBF；XML 走外部预转，文档固化工具与版本。

**复审触发**：V1/V2 完成后（即坐标-代价-ID-输入哈希口径定案 + 打分矩阵修正）可对本裁决做一次短复核；V3–V6 随实现提交的材料一并验收。

---

### 附：本轮代码级审查证据（署名同前；全部为一手材料复核）

**A. 候选 crate 源码级（crates.io 源码包直接下载核验）**

| crate | 版本 | License | rust-version | 依赖 | HashMap/HashSet | f64 | 关键事实 |
|---|---|---|---|---|---|---|---|
| osmpbf | 0.3.8 | MIT OR Apache-2.0 ✓ | **1.88**（简报称 ≥1.70） | byteorder, flate2, memmap2, protobuf, rayon | **0** | 20 | `build.rs` 用 `protobuf_codegen::Codegen::new().pure()`（纯 Rust 代码生成，**无需外部 protoc** ✓）；`reader.rs:67 for_each`、`:119 par_map_reduce`（rayon）、`:161 from_path` |
| osmnxr-core | 0.1.0 / **0.1.1** | **MIT** ✓（附 LICENSE-MIT） | **1.81** ✓ | **零依赖** ✓ | **0** ✓ | 198 | `graph.rs:23 from_edges(from:&[usize],to:&[usize],weight:&[f64],n_nodes)`；`:52 neighbors()->(usize,f64)`；`routing.rs:36 dijkstra->Vec<f64>`、`:244 distance_matrix`、`:512 csr_edge_order`、`:580 pareto_paths`、`:437 tsp_tour`；crates.io **总下载 22 次**、2 版本、创建 2026-10-30 |
| wayfarer-road-graph | **0.8.0** | Apache-2.0 ✓ | **1.95** ❌ 超 1.89 | geo 0.33, petgraph 0.8, rayon 1.10, rustc-hash 2, serde, blake3(opt), wayfarer-package | 0（自用 rustc-hash = FxHashMap，非 std RandomState） | 174 | 含 `restriction_resolution.rs`（转向限制，**其独有价值**）；但 MSRV 硬性超线 |
| osm2streets | GitHub main | Apache-2.0 ✓ | 1.66（主 crate 声明） | **4 个未固定 git 依赖** | **17 处 `std::collections::HashMap`**（`streets_reader/src/extract.rs:1,16,23,25,32,36,38` 为 **pub 字段**） | — | git 依赖：`geom`（根 Cargo.toml:19）、`abstutil`(abstreet)、`osm-reader`、`muv-osm`(GitLab) |
| peabiru-core | 0.1.10 | MIT/Apache/BSD-3（简报） | 1.81（简报） | — | 源码包下载超时 → **未见证据** | — | crates.io 145 次下载、9 版本、创建 2026-11-11 |

**B. 城市侧对接面（本仓库源码）**

- `crates/sim-network/src/lib.rs:421-437`：`Network { version, edges: BTreeMap<u64, Edge>, offsets: Vec<u32>, adj_edge_ids: Vec<u64>, n_nodes, tx_log }`；注释"CSR 静态拓扑：邻接条目按 (node_id, edge_id) 升序"（`:5-7`）、"节点 ID 为稠密 u64（0..=max）；边 ID 任意 u64"（`:426`）。
- `crates/sim-network/src/lib.rs:74-79`：`Edge { id: u64, a: u64, b: u64, cost: i64, geom: Vec<(i64,i64)> }` → **代价与几何均为整数定点**。
- `crates/sim-network/src/lib.rs:449-455`：`Network::from_edges(edges: Vec<Edge>)`——"批量构造（构建期入口，非事务路径；一次 CSR 重建）" → **导入器的天然入口**；`:492 rebuild_csr`。
- `crates/sim-pathfinding/src/lib.rs`：`PathFinder::request` / `request_with_budget`、`BudgetPolicy`、`TickBudget`、`find_once` → **确定性 A\* 与预算让步已具备**（ADR-NEW-24）。
- `crates/simscalar/src/lib.rs:18-22`：`FRAC_BITS = 32`、`SimScalar(i64)` → Q32.32 定点。
- 全仓 grep `turn_restriction|restriction|转向限制` → **0 命中**；grep `坐标系|CRS|WGS84|米|毫米`（sim-network + ADR-NEW-24）→ **0 命中** → **坐标系/代价单位/转向限制三项口径均未定义**（本轮最高优先级的补齐项）。

**C. 打分矩阵复算（Python，权重和 = 1.00）**

```
A: 重算 2.750 vs 简报 2.85 (−0.10)      E: 重算 4.550 vs 简报 4.45 (+0.10)
B: 重算 3.450 vs 简报 3.20 (+0.25)      F: 重算 3.000 vs 简报 2.85 (+0.15)
C: 重算 2.000 vs 简报 2.15 (−0.15)      G: 重算 3.650 vs 简报 3.55 (+0.10)
D: 重算 4.550 vs 简报 4.15 (+0.40)      H: 重算 3.200 vs 简报 3.15 (+0.05)
→ 重算后 E 与 D 并列 4.55；E 成熟度按实况记 1 分则 E = 4.45 < D = 4.55
```

---

**署名：MiniMax-M3.1-Flash（minimax Code）**
（审查方式：候选 crate 源码包一手下载核验 + 本仓库源码行级比对 + 打分矩阵 Python 复算；沙箱无 Rust 工具链，凡运行期/性能相关数字均标注为估算或未见证据）