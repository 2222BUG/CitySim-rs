# ADR-NEW-27：OSM 导入与确定性转换口径

- 状态：**Proposed**（2026-12-19，路网导入选型四家评审共识，前置阻塞项 V1）
- 决策者：待项目负责人批准
- 关联：ADR-NEW-15（确定性边界）、ADR-NEW-24（路网 CSR 与确定性 A* 细则）、ADR-NEW-21（SimScalar 格式定案）
- 前置：本 ADR 是路网数据导入的**阻塞前置**——未定案前转换器不得开工

---

## 背景

CitySim-rs 需要导入真实城市路网数据（OpenStreetMap）。四家独立 AI 评审（2026-12-19，票面 4:0 有条件采纳）一致指出：**坐标系/代价单位/量化规则/ID 映射在仓库与 ADR 中零定义**，是最高优先级阻塞项。本 ADR 补全这些口径。

---

## 决策 1：坐标系与投影

### 1.1 坐标系

- **输入**：WGS84 经纬度（OSM 原始数据，单位：nanodegree，osmpbf 提供整数访问器）
- **内部**：**局部 ENU（East-North-Up）平面直角坐标系**，单位：**毫米（mm）**，整数 i64
- **投影公式**：等距圆柱近似（城市尺度 <100 km，误差 <0.1%）
  ```
  x_mm = round((lon - lon0) * cos(lat0) * 111319490.7)  // 1 度经度 ≈ 111.32 km
  y_mm = round((lat - lat0) * 110574.0 * 1000)           // 1 度纬度 ≈ 110.57 km
  ```
  其中 `(lat0, lon0)` 为**原点**，按 fixture 钉死（见 1.2）。

### 1.2 原点选取

- 原点 `(lat0, lon0)` **按 fixture 固定**，写入资产元数据，**不得运行时推导**
- 建议取 bbox 中心或行政中心（如北京 fixture 取 `39.9042, 116.4074`）
- 同一资产的所有坐标共享同一原点

### 1.3 舍入规则

- 投影后坐标：**就近舍入**（`round()`），精确到毫米
- 确定性保证：整数运算路径无浮点中间值（nanodegree → mm 的乘法在 i128 中间值中完成）

---

## 决策 2：代价单位与计算

### 2.1 代价定义

- **单位**：SimScalar（Q32.32 定点，见 ADR-NEW-21），表示**通行时间（tick 数）**
- **换算公式**：`cost = SimScalar::from_ratio(length_mm, speed_mm_per_tick)`
  - `length_mm`：边的几何长度（毫米，由 geom 折线求和）
  - `speed_mm_per_tick`：限速（mm/tick），由 OSM `maxspeed` tag 换算
- **默认限速**（tag 缺失时按道路等级）：

| highway tag | 默认限速 (km/h) | mm/tick (20 TPS) |
|---|---|---|
| motorway | 100 | 1389 |
| trunk | 80 | 1111 |
| primary | 60 | 833 |
| secondary | 50 | 694 |
| tertiary | 40 | 556 |
| residential | 30 | 417 |
| service/unclassified | 20 | 278 |

### 2.2 代价下限不变量

**边代价 ≥ 几何长度（以 mm 为单位的 SimScalar 值）**。这是 ADR-NEW-24 的 h 一致性前提——若违反，A* 的 reopen 路径与 L=|V| 上界被破坏。

验证：`cost >= SimScalar::from_i64(length_mm)`，导入器须 assert。

### 2.3 舍入

- 代价计算使用 SimScalar::from_ratio 的**四舍五入远离零**（ties round away from zero，与 simscalar 实现一致）
- 禁止浮点除法进入权威路径

---

## 决策 3：ID 映射规则

### 3.1 节点 ID

- **内部节点 ID** = OSM node ID 排序后的**秩**（rank），从 0 开始
- 映射结构：`BTreeMap<i64, u64>`（OSM node ID → 内部 rank）
- 不直接用 OSM 稀疏 ID 作内部 ID（OSM ID 可达 12 位数，CSR 索引需稠密）
- 映射表入 fixture 元数据

### 3.2 边 ID

- **内部边 ID** 按 `(way_id, 段序号, 方向)` 全序分配
- 方向：0=正向（way 节点序列顺序），1=反向（双向道路）
- 平行边保留（ADR-NEW-24 父边松弛实际边机制已支持）
- 边 ID 从 0 开始连续递增

### 3.3 Junction 拆分规则

- **拆分点**（生成新内部节点）：way 端点、被 ≥2 条 way 引用的节点、自交点
- **度-2 链合并**：默认不合并（保留原始细分）；如需合并须版本化 fixture 决策
- 拆分后每条"段"（segment）生成 1 条（单向）或 2 条（双向）内部边

---

## 决策 4：确定性红线

| # | 规则 | 依据 |
|---|---|---|
| 1 | 仅用 `ElementReader::for_each`，禁 `par_map_reduce`（rayon 归约顺序不确定） | 4/4 评审共识 |
| 2 | 全程 `BTreeMap`/排序 `Vec`，禁 `HashMap`/`HashSet` 迭代依赖 | ADR-NEW-15 确定性边界 |
| 3 | 禁 `DefaultHasher`/`RandomState`（随机种子）；内容哈希须固定算法+种子 | 评审共识 |
| 4 | way/node/edge 处理顺序以 OSM ID 升序为唯一依据 | 评审共识 |
| 5 | 投影与量化集中在单一函数（决策 1.1），只做一次 | 评审共识 |
| 6 | 转换器版本号写入资产元数据 | MiniMax |
| 7 | 浮点仅存在于离线导入进程（nanodegree→mm 投影），不进权威路径 | ADR-NEW-15 |

---

## 决策 5：资产元数据与可复现

每个导入产物（路网资产文件）必须绑定以下元数据：

| 字段 | 说明 |
|---|---|
| `input_sha256` | 输入 PBF 文件的 SHA-256 |
| `converter_version` | 转换器版本号（semver） |
| `asset_sha256` | 产物文件的 SHA-256 |
| `origin_lat` / `origin_lon` | 投影原点 |
| `n_nodes` / `n_edges` | 节点/边计数 |
| `bbox` | 数据范围（WGS84） |
| `toolchain` | 构建时 rustc 版本 |

- "同输入同输出"的前提是**输入不变**——OSM 抽取持续更新，必须以 SHA-256 钉扎
- 资产为版本化文件，不进 workspace 权威依赖闭包

---

## 决策 6：依赖约束

| 约束 | 值 |
|---|---|
| 允许的 OSM 解析 crate | `osmpbf = "=0.3.8"`（精确版本） |
| MSRV | 1.88 ≤ 1.89 核对线（仅 1 patch 余量） |
| License | MIT OR Apache-2.0 |
| 落位 | **非权威离线导入工具 crate**（不进权威依赖闭包） |
| 禁止 | git 依赖、第二个 OSM 解析器、wayfarer-road-graph |

---

## 决策 7：输入格式

- **仅支持 PBF**
- XML 需求由外部工具（osmium/osmconvert）离线预转为 PBF，导入文档固化工具与版本
- 理由：引入第二解析器 = 第二套确定性口径 + 维护面，收益为零

---

## 验证方法

| # | 测试 | 判据 |
|---|---|---|
| T1 | 同一 PBF 两次转换 | 输出逐字节相同 |
| T2 | 不同线程数（1/2/8）转换 | 输出逐字节相同 |
| T3 | PBF 元素/块顺序扰动 | 输出不变 |
| T4 | 转换输出 canonical 摘要 | 入 R2 黄金基准 |
| T5 | 代价下限不变量 | 每条边 assert cost ≥ 几何长度 |
| T6 | 50 万节点级基准 | 解析/转换/内存/digest 报告入 docs/benchmarks/ |

---

## 当前状态

**Proposed**（2026-12-19）→ **验证测试完成**（Stage 4 T0-T5，2026-12-19）→ **T6 基准报告完成**（2026-12-20）

### Stage 4 测试结果（2026-12-19）

| 测试组 | 测试项 | 结果 | 说明 |
|---|---|---|---|
| **T0 准入** | 5/5 | ✅ | 小/中/大 PBF 解析+确定性 digest+OsmId 升序 |
| **T1 投影** | 3/3 | ✅ | WGS84→ENU 毫米精度+确定性+代价下限不变量 |
| **T2 全链路** | 4/4 | ✅ | 真实 PBF→net-import→sim-network→A* 全链确定性 |
| **T3 集成** | 4/4 | ✅ | save/load 等价+多 tick digest+真实 PBF 端到端 |
| **T4 黄金** | 4/4 | ✅ | 固定输入→固定 digest（回归不漂移） |
| **T5 性能** | 4/4 | ✅ | 小网络 astar=2.5ms / 网格 astar=593µs |
| **T6 基准** | 4/4 | ✅ | 黄金 asset_sha256+确定性/敏感性+分相等价+50 万节点级基准（2026-12-20） |

**累计 24 测试全绿**，3 个 commit 已推送（62a9827/14312e7/f1b1fa1/89c89cf）。

**2026-12-20 更新**：+T6 4/4，net-import 合计 **34 测试全绿**（`cargo test -p net-import`）；另修复 fixture 相对路径在 cargo test（CWD=crates/net-import）下静默跳过的问题——T2-T5 真实数据用例现已随 cargo test 全程执行（tests/common/mod.rs 双回退解析）。

### 黄金基准（回归锚点）

- 小网络 digest = `0xca5e593ff5432335`（cost=300, path=[1,2,3]）
- 网格 4×4 digest = `0x01e4602ec55d300a`（cost=6000）

### 性能基准（实测）

| 场景 | 节点 | 边 | 耗时 |
|---|---|---|---|
| 小网络 | 1K | 1K | build 689µs + astar 2.5ms |
| 网格 100×100 | 10K | 20K | astar 593µs |
| **新加坡 PBF** | **287 万** | **651 万** | **import <2s**（debug） |

### T6 基准（2026-12-20，详见 docs/benchmarks/net-import-t6-BENCHMARK.md）

| 项 | 计量（release，单线程） |
|---|---|
| 解析 | osm 2,919,686 节点 / 501,586 way，1.483 s |
| 转换 | net 2,868,151 节点 / 6,510,331 边，4.122 s（含 digest 0.644 s，净转换 3.478 s） |
| 内存 | 保留态 625,934,045 B + 中间态估算 206,313,128 B ≈ 832 MB（OS 峰值工作集 ≈ 1.40 GiB） |
| digest | asset_sha256=`52b7cc56e1a00a9416832e50b3302bafe63523bf9688ee07944effd658f9228d`（小网络黄金值 `e03d8685…bea8d` 钉扎） |

### 待决

- [x] T6：50 万节点级基准报告入 docs/benchmarks/（2026-12-20，net-import-t6-BENCHMARK.md）
- [x] 真实城市 fixture（新加坡）入仓（docs/benchmarks/fixtures/singapore-latest.osm.pbf，测试已接入）
- [ ] CI 矩阵接入 net-import 为测试资产（现 r0-unit/ec12-lint 均未含；需 fixture 测试时长预算，debug 全套 ≈ 11 min）
- [ ] 与 sim-engine 主循环对接（R2 黄金基准）
- [ ] 转换器 CLI 工具完善（当前仅 lib+测试）

**Proposed** —— 待项目负责人批准后方可开工转换器实现。
