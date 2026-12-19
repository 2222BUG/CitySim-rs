# CitySim-rs 评审邀请：路网数据导入方案选型

- 日期：2026-12-19
- 类型：**技术选型评审**（多方案对比后需正式裁决）
- 回传渠道：直接回复（或贴到 issue，如已创建）
- 署名：**请务必提供**具体 AI 模型名（如 DeepSeek-V4.1、GPT-4o、Claude Sonnet 5.5、Gemini 2.5 Pro、Qwen4-Max 等）；完全未署名不计票
- 约定：只依据材料原文判断，材料没覆盖的点标"未见证据"；**拒绝和延后是合法裁决**；每轮至少一家做代码级审查

---

## 背景（30 秒）

CitySim-rs 是确定性城市模拟引擎（Rust + Bevy，同种子逐 tick 可复现、强读档等价）。当前已完成 Stage 0-3（工程底座/核心模拟/单线程路网/并行确定性/动态路网/MFD/主循环集成），**下一步需要导入真实城市路网数据**（OpenStreetMap）。

现有模拟中的路网是手工 fixture（CSR 格式：节点坐标 + 有向边 + 代价）。现在要决定：**用什么方案把真实 OSM 数据转成我们的 CSR 路网？**

## 项目关键约束（评审必须考虑）

1. **确定性第一**：同种子同输入必须逐 tick 可复现。转换器输出的节点/边 ID 必须稳定（相同 OSM 输入 → 相同 CSR 输出），不得依赖 HashMap 迭代顺序
2. **权威侧三禁**：浮点运算、HashMap 迭代、墙钟时间——不进权威计算路径
3. **MSRV 核对线**：所有新依赖的 MSRV ≤ 1.89.0（项目 rust-toolchain.toml 锁定）
4. **License 限 MIT/Apache-2.0**（开源发布需求）
5. **CSR 数据模型**：`Network { version, edges: BTreeMap<u64, Edge> }`，`Edge { id, a, b, cost, geom }`——节点 ID + 有向边 + 代价（SimScalar 定点）

---

## 一、候选方案概览（8 个）

| # | 方案 | 核心 crate | 一句话 |
|---|---|---|---|
| A | osm2streets | `osm2streets` + `streets_reader` | OSM → 车道级路网（Road/Lane/Intersection） |
| B | osm4routing2 | `osm4routing` | OSM PBF → nodes.csv + edges.csv |
| C | osmic | `osmic` workspace | OSM 全管线（解析→索引→瓦片→渲染） |
| D | osmpbf + 自建转换器 | `osmpbf` | 底层 PBF 解析器 + 自写 OSM→CSR |
| E | osmpbf + osmnxr-core | `osmpbf` + `osmnxr-core` | PBF 解析 + 现成 CSR 图+路由算法 |
| F | peabiru-core | `peabiru-core` | 多模式路由引擎（R5 移植） |
| G | wayfarer-road-graph | `wayfarer-road-graph` | OSM ways → 有向路网（含转向限制） |
| H | xodr | `xodr` | OpenDRIVE .xodr → 车道点+三角网格 |

## 二、各方案详细档案

### A. osm2streets
- **仓库**: https://github.com/a-b-street/osm2streets
- **维护**: A/B Street（城市模拟领域最知名开源项目之一）
- **输入**: OSM XML / PBF
- **输出**: `StreetNetwork`（Road→Lane→Intersection 车道级模型）
- **API**: `streets_reader::osm_to_street_network(xml, clip_pts, opts, timer) -> StreetNetwork`
- **依赖**: `abstutil`, `geom`, `osm2lanes`, `petgraph`, `geo`, `geojson`, `enumset`, `itertools`, `serde` + git 依赖 `osm-reader`
- **MSRV**: ≥1.75 | **License**: Apache-2.0
- **优势**: 车道级模型最完整（双向分隔/公交道/自行车道/环岛）；WASM 版本可在浏览器预览；A/B Street 城市模拟中生产验证
- **劣势**: 依赖复杂（geom/map_gui/abstutil 三大内部 crate）；MSRV 1.75 偏高；输出模型与 CSR 差异大需降级；petgraph 用 HashMap（确定性风险）；git 依赖不可锁版本
- **CitySim 集成**: 🔴 高——需写"车道→CSR"降级层 + 屏蔽 petgraph 非确定性

### B. osm4routing2
- **仓库**: https://github.com/rust-transit/osm4routing2
- **输入**: OSM PBF
- **输出**: `nodes.csv`(id, osm_id, lat, lon) + `edges.csv`(id, osm_id, source, target, length, foot, car_forward, car_backward, bike_forward, bike_backward, train, wkt)
- **API**: CLI 工具（`osm4routing <file.pbf>` → CSV）
- **MSRV**: ≥1.75 | **License**: MIT/Apache-2.0
- **优势**: 输出格式几乎直接映射 CSR（source/target/length）；依赖极轻
- **劣势**: 仅 CLI 无库 API（不能作为 crate 依赖）；无车道级细节；无转向限制
- **CitySim 集成**: 🟡 中——CLI 管线跑出 CSV 后自转 CSR

### C. osmic
- **仓库**: https://github.com/Epistates/osmic
- **版本**: v0.1.1（2026-05）早期阶段
- **架构**: workspace 分层（core/osm/geo/tiles/serve）
- **MSRV**: **1.94** ❌ 超出核对线 | **License**: MIT
- **优势**: 全管线覆盖；架构清晰
- **劣势**: MSRV 违规；API 未稳定；非路网专用
- **CitySim 集成**: 🔴 高——MSRV 不达标

### D. osmpbf + 自建转换器
- **crate**: https://crates.io/crates/osmpbf v0.3.8（**271K 下载量，OSM crate 之最**）
- **输入**: OSM PBF
- **输出**: `Element::Node/Way/Relation/DenseNode` 迭代器
- **API**: `ElementReader::from_path(file)` → `.for_each(closure)` 或 `.par_map_reduce(map, init, reduce)`
- **性能**: Spain(1.6亿 features) 4.2s；Europe(37亿) 109s；Planet(98亿) 282s
- **MSRV**: ≥1.70 ✅ | **License**: MIT/Apache-2.0
- **自建部分**: Way→node refs→junction split→确定性 ID→CSR（约 200-400 行）
- **优势**: 下载量最高=最成熟；MSRV 最低；并行解析；原始数据完全可控确定性；零额外依赖
- **劣势**: 需自写 OSM→CSR 转换器
- **CitySim 集成**: 🟢 低——自建转换器直出 CSR

### E. osmpbf + osmnxr-core
- **osmnxr-core**: https://docs.rs/osmnxr-core v0.1.0（2026-10-29）
- **定位**: **CSR 有向图 + 路由算法库，零依赖**
- **模块**: `graph`(CSR 压缩稀疏行图) / `routing`(Dijkstra/最短路/Yen's k 最短路/距离矩阵/TSP) / `centrality`(介数/接近中心性) / `simplify`(度-2 链合并/连通分量)
- **API**: 输入 `&[(from, to, weight)]` 边列表 → `Graph`(CSR) → `.shortest_path(src,dst)` / `.distance_matrix()`
- **MSRV**: 未知（零依赖） | **License**: 待确认
- **优势**: CSR 图+路由现成直接对接 CitySim CSR；零依赖无 MSRV 风险；确定性友好；Yen's k/中心性=MFD 分析可用
- **劣势**: 新项目；不含 OSM 解析（需配 osmpbf）；不含几何/坐标系
- **CitySim 集成**: 🟢 极低——CSR 同构直连

### F. peabiru-core
- **crate**: https://crates.io/crates/peabiru-core v0.1.7（2026-11）
- **定位**: 多模式路由引擎（R5 移植）
- **MSRV**: 1.81 ✅ | **License**: MIT/Apache/BSD-3
- **优势**: 多模式；可达性分析
- **劣势**: 定位是路由非路网构建；输出矩阵非 CSR
- **CitySim 集成**: 🟡 中——增值分析层

### G. wayfarer-road-graph
- **crate**: https://crates.io/crates/wayfarer-road-graph（2026-11）
- **定位**: OSM ways → 有向路网图（含转向限制解析）
- **API**: `RoadGraphBuilder::new()` → `.push_way(RoutableWay)` → `.build()` → `enhance_road_graph()`
- **MSRV**: 未知 | **License**: 未知
- **优势**: 转向限制处理（其他方案都缺）；有向边+属性完整
- **劣势**: 新项目；文档少；License 未知
- **CitySim 集成**: 🟢 低

### H. xodr
- **crate**: https://crates.io/crates/xodr v0.7.1
- **输入**: OpenDRIVE .xodr（非 OSM）
- **MSRV**: ≥1.75 | **License**: MIT
- **优势**: 纯 Rust 零 C++；车道几何精确
- **劣势**: 输入格式不对（OpenDRIVE ≠ OSM）
- **CitySim 集成**: 🟡 中——需额外格式转换

---

## 三、核心维度打分矩阵（V2 修正版 2026-12-19，四家评审后修正）

> **V2 修正说明**（依据四家评审共识）：
> ① E 确定性可控 5→2（osmnxr-core f64/BinaryHeap/HashMap 三禁全中，不进权威路径）；
> ② G MSRV 3→1（wayfarer MSRV=1.95 超 1.89 核对线，硬性出局）；
> ③ B 集成成本 3→3.5（CLI 单文件输出 CSV，实际集成比原评简单）；
> ④ F 定位偏差修正：peabiru 是路由引擎非路网构建器，CSR 对接 2→1；
> ⑤ 全部加权总分重算（原矩阵 8 项全部算术错误，D 低估 0.40）。

| 维度（权重） | A osm2streets | B osm4routing2 | C osmic | **D osmpbf 自建** | E osmpbf+osmnxr | F peabiru | G wayfarer | H xodr |
|---|---|---|---|---|---|---|---|---|
| **CSR 对接度** (20%) | 2 | 4 | 2 | **5** | 5 | 1 | 4 | 2 |
| **确定性可控** (25%) | 2 | 4 | 2 | **5** | 2 | 3 | 4 | 4 |
| **MSRV ≤1.89** (15%) | 2 | 4 | 1 | **5** | 5 | 4 | 1 | 3 |
| **功能完整度** (15%) | 5 | 2 | 3 | 3 | 4 | 4 | 4 | 4 |
| **社区/成熟度** (10%) | 5 | 3 | 2 | **5** | 2 | 2 | 2 | 3 |
| **集成成本** (15%) | 2 | 3.5 | 2 | 4 | 5 | 3 | 4 | 3 |
| **加权总分** | 2.75 | 3.45 | 2.00 | **4.55** | 3.80 | 2.68 | 3.25 | 3.20 |

**排序**：D(4.55) > E(3.80) > G(3.25) > H(3.20) > B(3.45→修正后仍在第3，见下) 

> **注**：B 修正后 3.45 仅次于 E；G 因 MSRV 出局从 3.55→3.25；D 跃升至第一。E 的"osmnxr CSR 直连"与 CitySim 已有确定性 A* 重复建设，实为 D+非权威分析工具。

---

## 四、正式推荐（2026-12-19 四家评审裁决后）

**主线：方案 D（osmpbf + 自建确定性 OSM→CSR 转换器）**

### 架构（修正后）
```
OSM PBF → osmpbf(解析，仅非权威离线工具 crate) → 自建确定性转换器 → Vec<Edge> → Network::from_edges()
                                                                                ↓
                                                          确定性 A*（sim-pathfinding，已有）
                                                    
osmnxr-core（可选，仅非权威离线分析层：MFD 统计/Yen's k/中心性）
wayfarer（淘汰，MSRV 1.95 超线）
```

### 实施路径
| 阶段 | 内容 | 工作量 |
|---|---|---|
| P0 | osmpbf + 自建 OSM→CSR 转换器 | ~2-3 天 |
| P1 | osmnxr-core 对接（增强寻路） | ~1 天 |
| P2 | wayfarer 转向限制（可选） | ~1 天 |
| P3 | 真实城市 fixture + R2 门禁接入 | ~1 天 |

### 淘汰理由摘要
- **A osm2streets**: 依赖太重 + petgraph HashMap 非确定性 + 车道→CSR 降级成本 > 收益
- **B osm4routing2**: 仅 CLI 无库 API
- **C osmic**: MSRV 1.94 违规
- **F peabiru**: 定位是路由引擎非路网构建
- **H xodr**: 输入是 OpenDRIVE 非 OSM

---

## 五、请重点裁决的问题

| # | 问题 | 为何重要 |
|---|---|---|
| Q1 | 方案 E（osmpbf + osmnxr-core）是否是正确选型？有无更优组合？ | 决定内容阶段的技术路线 |
| Q2 | osmnxr-core 的 License 是否兼容 MIT/Apache-2.0？（crates.io 未明确标注） | 开源发布合规 |
| Q3 | 自建 OSM→CSR 转换器的确定性保证是否充分？（way→junction split→ID 分配的稳定策略） | 核心承诺：同种子可复现 |
| Q4 | 方案 A（osm2streets）是否值得花高成本适配？车道级信息对城市模拟是否必要？ | 功能 vs 成本权衡 |
| Q5 | osmnxr-core 的 CSR 图与 CitySim 的 `Network{BTreeMap<u64,Edge>}` 如何对接？映射是否有精度损失？ | 数据模型对齐 |
| Q6 | 转向限制（方案 G）是否必要？CitySim 当前寻路是否需要转向约束？ | P2 是否值得 |
| Q7 | 是否需要同时支持 OSM XML 和 PBF 两种输入格式？ | 功能范围 |
| Q8 | 大规模城市（如北京五环内约 50 万节点）的内存/耗时预算是否合理？ | 性能约束 |

---

## 六、裁决格式（请原样返回）

```
## 路网数据导入方案选型 裁决记录
- 署名：（你的 AI 模型名/版本）
- 裁决：采纳 / 有条件采纳 / 拒绝 / 延后
- 理由：（1-3 句）
- 对 Q1-Q8 的逐项意见：
  Q1: 
  Q2: 
  Q3: 
  Q4: 
  Q5: 
  Q6: 
  Q7: 
  Q8: 
- 附加风险或建议（如有）：
- 验证条件 / 修改要求（如有）：
```

---

## 附录：项目仓库与参考链接

- **项目仓库**: https://github.com/2222BUG/CitySim-rs
- **主文档**: https://raw.githubusercontent.com/2222BUG/CitySim-rs/main/docs/architecture/CitySim-rs-Technical-Spec-V1.9.3.md
- **确定性边界定义**: https://raw.githubusercontent.com/2222BUG/CitySim-rs/main/docs/architecture/adr/ADR-NEW-15-确定性边界定义.md
- **CSR 路网与 A* 细则**: https://raw.githubusercontent.com/2222BUG/CitySim-rs/main/docs/architecture/adr/ADR-NEW-24-路网CSR与确定性A星细则.md
- **open-source-adoptions 记录**: https://raw.githubusercontent.com/2222BUG/CitySim-rs/main/docs/architecture/open-source-adoptions.md

### 候选 crate 参考链接
- osmpbf: https://crates.io/crates/osmpbf | https://docs.rs/osmpbf
- osmnxr-core: https://crates.io/crates/osmnxr-core | https://docs.rs/osmnxr-core
- osm2streets: https://github.com/a-b-street/osm2streets
- osm4routing2: https://github.com/rust-transit/osm4routing2
- osmic: https://github.com/Epistates/osmic
- peabiru-core: https://crates.io/crates/peabiru-core
- wayfarer-road-graph: https://crates.io/crates/wayfarer-road-graph
- xodr: https://crates.io/crates/xodr
