# 路网数据导入方案选型——四家 AI 评审裁决汇总

- 日期：2026-12-19
- 评审方式：多 AI 独立评审（评审常驻规矩：链接给全+署名要求+裁决格式）
- 归档：`docs/architecture/review/archive/路网导入选型-四家裁决-2026-12-19.md`、`路网导入选型-裁决-MiniMax-M3.1-Flash-2026-12-19.md`

---

## 票面

| # | 署名 | 裁决 | 核心立场 |
|---|---|---|---|
| 1 | DeepSeek-V3.2（推理模型） | 有条件采纳 | 方案 E 为主，osmnxr-core 可选增强；自建转换器确定性须补证据 |
| 2 | MiMo（Xiaomi MiMo） | 有条件采纳 | 方案 E，但要求核验 osmnxr-core License/MSRV；不通过则回退 D |
| 3 | 千问Go!（qwen4-max） | 有条件采纳 | 方案 D 核心，否决 osmnxr-core 进权威路径（f64/BinaryHeap/HashMap 三禁全中）；wayfarer MSRV 1.95 超线淘汰 |
| 4 | MiniMax-M3.1-Flash | 有条件采纳 | 方案 D 主线，否决 E 进权威路径（重复建设）；wayfarer MSRV 1.95 超线淘汰；打分矩阵不可复算 |

**票面：4:0 有条件采纳（无拒绝、无反对）**

---

## 共识（4/4 或 3/4 一致）

| # | 共识 | 票数 |
|---|---|---|
| C1 | **osmpbf + 自建 OSM→CSR 转换器**是所有方案的公共核心 | 4/4 |
| C2 | **方案 A（osm2streets）本轮不采纳**（依赖重/git 依赖不可锁/HashMap） | 4/4 |
| C3 | **仅支持 PBF**，XML 走外部工具预转 | 4/4 |
| C4 | **坐标系/代价单位/量化规则**是最高优先级阻塞项，须先补 ADR | 4/4 |
| C5 | **确定性转换器须以代码+测试证明**，文字描述不够 | 4/4 |
| C6 | **真实城市 fixture + 基准报告**须落仓 | 4/4 |
| C7 | **wayfarer 转向限制延后**（MSRV 1.95 超线或需求不足） | 4/4 |
| C8 | 转换器须禁 HashMap 迭代/par_map_reduce 归并/随机种子哈希 | 4/4 |

---

## 关键分歧及裁决

### D1：osmnxr-core 是否进入权威寻路路径？

| 意见 | 署名 |
|---|---|
| 可选增强（P1 评估） | DeepSeek-V3.2 |
| 有条件（核验通过后可用） | MiMo |
| **否决进权威路径**（f64/BinaryHeap/HashMap 三禁全中，与确定性 A* 重复） | qwen4-max |
| **否决进权威路径**（重复建设，f64 权重与 SimScalar 不兼容） | MiniMax |

**裁决：2:2 分歧，但 qwen4-max 和 MiniMax 给出了代码级证据（f64 权重/BinaryHeap 比较器/HashMap）。结合项目 ADR-NEW-24 明文否决 f64 进权威路径，采纳多数意见——osmnxr-core 仅限非权威离线分析层，不进权威寻路。**

### D2：打分矩阵是否可信？

| 意见 | 署名 |
|---|---|
| 未质疑 | DeepSeek-V3.2、MiMo |
| **不可复算**（D 低估 0.40，重算后 D=4.55 > E=4.45） | MiniMax |
| **E 确定性分应 ≤2**（与源码事实相反） | qwen4-max |

**裁决：2/4 指出问题且给出复算证据。打分矩阵须修正后方可引用。修正后 D（osmpbf 自建）反超 E。**

### D3：wayfarer MSRV

| 意见 | 署名 |
|---|---|
| 1.89（刚好卡线） | DeepSeek-V3.2 |
| 未知 | MiMo |
| **1.95 超线**（crates.io 实测全版本） | qwen4-max |
| **1.95 超线**（crates.io 实测） | MiniMax |

**裁决：2/4 实测 1.95 超 1.89 核对线。wayfarer 淘汰。**

---

## 修正后最终路线

```
OSM PBF → osmpbf "=0.3.8"(仅非权威离线工具 crate) → 自建确定性转换器 → Vec<Edge> → Network::from_edges()
                                                                       ↓
                                              确定性 A*（sim-pathfinding，已有）
```

- **主线**：方案 D（osmpbf + 自建 OSM→CSR 转换器）
- **osmnxr-core**：仅非权威离线分析（MFD 统计/Yen's k/中心性），另行决策
- **wayfarer**：淘汰（MSRV 1.95）
- **转向限制**：延后至"是否做微观车辆"决策后，届时用 osmpbf Relation 自建

---

## 事实项勘误（对评审文案 AI-REVIEW-BRIEF-NETIMPORT.md）

| 项目 | 简报原文 | 实况 | 来源 |
|---|---|---|---|
| osmpbf MSRV | ≥1.70 | **1.88**（距核对线仅 1 patch） | MiniMax/qwen4-max 实测 |
| osmpbf 下载量 | 271K | **483K** | qwen4-max 实测 |
| osmnxr-core 版本 | 0.1.0 | **0.1.1** | MiniMax 实测 |
| osmnxr-core MSRV | 未知 | **1.81** | MiniMax 实测 |
| osmnxr-core License | 待确认 | **MIT**（LICENSE-MIT 文件） | MiniMax/DeepSeek-V3.2 实测 |
| osmnxr-core 成熟度 | 2 分 | **1 分**（22 次下载/2 版本/7 周） | MiniMax |
| wayfarer MSRV | 未知 | **1.95 超线** | qwen4-max/MiniMax 实测 |
| wayfarer License | 未知 | **Apache-2.0** | MiniMax 实测 |
| osm2streets MSRV | ≥1.75 | **1.66**（主 crate），但 4 个 git 依赖 MSRV 未知 | MiniMax |
| rust-toolchain.toml | 锁定 1.89 | **channel="1.100.0"**，1.89 是 MSRV 核对线非工具链 | qwen4-max 实测 |
| 转换器工作量 | 200-400 行 | **800-1500 行** | MiniMax |
| petgraph HashMap | "petgraph 用 HashMap" | petgraph 默认 Vec 支撑；风险在 osm2streets 自身 17 处 pub HashMap | MiniMax |

---

## 验证条件（四家合并去重）

### 前置阻塞（未完成不得开工）

| # | 条件 | 来源 |
|---|---|---|
| **V1** | **导入口径 ADR**：坐标系/投影公式/原点/cost 单位/量化舍入/ID 映射/资产元数据（输入哈希+转换器版本+产物摘要） | 4/4 |
| **V2** | **修正打分矩阵**并公示 | MiniMax |

### 实现约束（主线 D）

| # | 条件 | 来源 |
|---|---|---|
| V3 | 仅 `osmpbf = "=0.3.8"`，仅落非权威离线工具 crate，不引入 git 依赖 | MiniMax/qwen4-max |
| V4 | 确定性红线：仅 `for_each`/禁 `par_map_reduce`/禁 HashMap 迭代/禁随机哈希/OSM ID 升序/投影单一入口 | 4/4 |
| V5 | 验收证据：同 PBF 两跑逐字节一致+多线程一致+摘要入 R2+真实城市 fixture | 4/4 |
| V6 | 离线资产化：产物不进权威依赖闭包；bbox 裁剪+复杂度过滤+分片 | MiniMax |
| V7 | osmnxr-core 如保留仅限非权威分析层 | qwen4-max/MiniMax |
| V8 | wayfarer 不采纳 | qwen4-max/MiniMax |
| V9 | osm2streets 本轮不采纳 | 4/4 |
| V10 | 仅 PBF；XML 走外部预转 | 4/4 |

### 验收测试

| # | 测试 | 来源 |
|---|---|---|
| T1 | 同一 PBF 不同线程数转换→输出逐字节相同 | DeepSeek-V3.2 C1 |
| T2 | PBF 元素/块顺序扰动后输出不变 | qwen4-max |
| T3 | 转换输出 canonical 摘要入 R2 黄金基准 | qwen4-max/MiniMax |
| T4 | 50 万节点级真实 PBF 基准报告（解析/转换/内存/digest） | DeepSeek-V3.2 C3 |
| T5 | 新依赖全闭包过 MSRV 1.89 check + cargo-deny | qwen4-max |
| T6 | 代价下限不变量（边代价 ≥ 几何长度，h 一致性前提） | qwen4-max |

---

## 正式裁决（2026-12-19）

- **裁决**：有条件采纳方案 D（osmpbf + 自建确定性 OSM→CSR 转换器）
- **票面**：4:0（DeepSeek-V3.2 / MiMo / qwen4-max / MiniMax-M3.1-Flash）
- **osmnxr-core**：仅限非权威离线分析层（2:2 裁决，取代码级证据方）
- **wayfarer**：淘汰（MSRV 1.95 超线）
- **前置阻塞**：V1 导入口径 ADR + V2 打分矩阵修正
- **条件绑定**：V3-V10 + T1-T6

---

*评审协调：lead (mimo-v2.6-pro) | 2026-12-19*
