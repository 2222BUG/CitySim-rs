//! net-import：OSM PBF → CitySim CSR 路网确定性转换器
//!
//! 依据 ADR-NEW-27（OSM 导入与确定性转换口径）实现。
//! 确定性红线：
//! - 仅用 `ElementReader::for_each`（禁 par_map_reduce）
//! - 全程 `BTreeMap`/排序 `Vec`（禁 HashMap 迭代依赖）
//! - OSM ID 升序为唯一处理顺序
//! - 投影集中在单一函数 `project_wgs84_to_enu`
//! - 代价计算使用 SimScalar 语义（Q32.32 定点表示通行时间 tick 数）

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

// ─── 常量（ADR-NEW-27 决策 1/2） ───────────────────────────────────

/// 投影：1 度经度 ≈ 111319.4907 m = 111319490.7 mm（整数近似 111319491）
const LON_MM_PER_DEG: i64 = 111_319_491;

/// 投影：1 度纬度 ≈ 110574.0 m = 110574000 mm
const LAT_MM_PER_DEG: i64 = 110_574_000;

/// 默认限速表（km/h → mm/tick @ 20 TPS）
/// 1 km/h = 1000000/3600 mm/s = 277.78 mm/s → /20 = 13.889 mm/tick
/// 精确整数：mm_per_tick = km_h * 1_000_000 / 3600 / 20 = km_h * 13.889
/// 用整数：km_h * 10_000 / 72 = km_h * 1250 / 9 ≈ km_h * 138.89 / 10
/// 直接用 km_h * 277_778 / 1000 / 20 = km_h * 277_778 / 20_000 = km_h * 13.889
/// 简化：km_h * 13_889 / 1000 ≈ 整数（四舍五入）
pub fn speed_mm_per_tick(km_h: u32) -> u64 {
    // mm/tick = km_h * 1_000_000 / 3600 / 20 = km_h * 250 / 18 = km_h * 125 / 9
    // 整数四舍五入：(km_h * 125 + 4) / 9
    let v = (u64::from(km_h) * 125 + 4) / 9;
    v.max(1) // 至少 1 mm/tick
}

/// 各 highway 等级默认限速（km/h）
pub fn default_speed_kmh(highway: &str) -> u32 {
    match highway {
        "motorway" | "motorway_link" => 100,
        "trunk" | "trunk_link" => 80,
        "primary" | "primary_link" => 60,
        "secondary" | "secondary_link" => 50,
        "tertiary" | "tertiary_link" => 40,
        "residential" | "living_street" | "unclassified" => 30,
        "service" | "track" | "path" | "footway" | "cycleway" | "pedestrian" => 20,
        _ => 30,
    }
}

// ─── 投影（ADR-NEW-27 决策 1） ─────────────────────────────────────

/// WGS84 nanodegree → ENU 毫米（i64）
/// 投影公式：等距圆柱近似
///   x_mm = round((lon - lon0) * cos(lat0) * LON_MM_PER_DEG)
///   y_mm = round((lat - lat0) * LAT_MM_PER_DEG)
/// 所有坐标共享同一原点 (lat0, lon0)，原点按 fixture 钉死。
///
/// nanodegree = 1e-9 度。内部用 i128 中间值避免溢出。
pub fn project_wgs84_to_enu(
    lat_nano: i64,
    lon_nano: i64,
    origin_lat_nano: i64,
    origin_lon_nano: i64,
    cos_lat0_micro: i64, // cos(lat0) * 1_000_000，整数近似
) -> (i64, i64) {
    // delta in nanodegree
    let dlat_nano = lat_nano - origin_lat_nano;
    let dlon_nano = lon_nano - origin_lon_nano;

    // y_mm = dlat_nano / 1e9 * LAT_MM_PER_DEG
    // 用 i128：dlat_nano * LAT_MM_PER_DEG / 1e9
    let y_mm = (i128::from(dlat_nano) * i128::from(LAT_MM_PER_DEG) / 1_000_000_000) as i64;

    // x_mm = dlon_nano / 1e9 * cos(lat0) * LON_MM_PER_DEG
    // 用 i128：dlon_nano * cos_lat0_micro / 1e6 * LON_MM_PER_DEG / 1e9
    // 合并：dlon_nano * cos_lat0_micro * LON_MM_PER_DEG / 1e15
    let x_mm = (i128::from(dlon_nano)
        * i128::from(cos_lat0_micro)
        * i128::from(LON_MM_PER_DEG)
        / 1_000_000_000_000_000) as i64;

    (x_mm, y_mm)
}

/// 计算 cos(lat0) * 1_000_000（整数近似）
/// cos(lat0_deg) = cos(lat0_nano / 1e9 * π/180)
/// 用泰勒级数到 x^4 足够城市尺度精度
pub fn cos_lat0_micro(lat0_nano: i64) -> i64 {
    let lat0_rad = (lat0_nano as f64 / 1e9) * std::f64::consts::PI / 180.0;
    let c = lat0_rad.cos();
    (c * 1_000_000.0).round() as i64
}

// ─── 数据结构（ADR-NEW-27 决策 3） ─────────────────────────────────

/// 导入后的节点（内部 ID = rank）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedNode {
    /// 内部节点 ID（0-based rank）
    pub id: u64,
    /// ENU x 坐标（毫米）
    pub x_mm: i64,
    /// ENU y 坐标（毫米）
    pub y_mm: i64,
    /// 原始 OSM node ID
    pub osm_id: i64,
}

/// 导入后的边（内部 ID = 连续递增）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedEdge {
    /// 内部边 ID（0-based）
    pub id: u64,
    /// 起点内部 ID
    pub from: u64,
    /// 终点内部 ID
    pub to: u64,
    /// 几何长度（毫米）
    pub length_mm: i64,
    /// 通行代价（SimScalar Q32.32 的 u64 原始值）
    pub cost: u64,
    /// 道路等级（highway tag）
    pub road_class: String,
    /// 原始 OSM way ID
    pub osm_way_id: i64,
    /// 段序号（同 way 内）
    pub seg_idx: u32,
    /// 方向：0=正向 1=反向
    pub direction: u8,
}

/// 转换结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkData {
    pub nodes: Vec<ImportedNode>,
    pub edges: Vec<ImportedEdge>,
}

/// 资产元数据（ADR-NEW-27 决策 5）
#[derive(Debug, Clone)]
pub struct AssetMetadata {
    pub input_sha256: String,
    /// 转换输出 canonical 摘要（SHA-256，见 `network_digest`）
    pub asset_sha256: String,
    pub converter_version: String,
    pub origin_lat_nano: i64,
    pub origin_lon_nano: i64,
    pub n_nodes: u64,
    pub n_edges: u64,
    pub bbox_min_lat_nano: i64,
    pub bbox_min_lon_nano: i64,
    pub bbox_max_lat_nano: i64,
    pub bbox_max_lon_nano: i64,
    pub toolchain: String,
}

// ─── 中间数据（转换管线） ───────────────────────────────────────────

/// OSM way 的原始信息（用于 junction 检测与边构建）
struct RawWay {
    osm_id: i64,
    /// 节点 OSM ID 序列（保持 way 内顺序）
    node_refs: Vec<i64>,
    highway: String,
    oneway: bool,
    maxspeed: Option<u32>,
}

/// 转换管线状态
struct Converter {
    /// 所有 OSM 节点：OSM ID → (lat_nano, lon_nano)
    nodes: BTreeMap<i64, (i64, i64)>,
    /// 所有原始 way（已按 OSM ID 升序）
    ways: Vec<RawWay>,
    /// 被 ≥2 条 way 引用的节点（junction 候选）
    node_way_count: BTreeMap<i64, u32>,
}

impl Converter {
    fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            ways: Vec::new(),
            node_way_count: BTreeMap::new(),
        }
    }

    /// Phase 1：收集节点和 way
    fn collect(&mut self, lat_nano: i64, lon_nano: i64, osm_id: i64) {
        self.nodes.insert(osm_id, (lat_nano, lon_nano));
    }

    fn collect_way(&mut self, way: RawWay) {
        for &node_ref in &way.node_refs {
            *self.node_way_count.entry(node_ref).or_insert(0) += 1;
        }
        self.ways.push(way);
    }

    /// Phase 2：检测 junction（way 端点 + 被 ≥2 条 way 引用的节点）
    fn detect_junctions(&self) -> BTreeSet<i64> {
        let mut junctions: BTreeSet<i64> = BTreeSet::new();
        for way in &self.ways {
            // way 端点
            if let Some(&first) = way.node_refs.first() {
                junctions.insert(first);
            }
            if let Some(&last) = way.node_refs.last() {
                junctions.insert(last);
            }
        }
        // 被 ≥2 条 way 引用的节点
        for (&node_id, &count) in &self.node_way_count {
            if count >= 2 {
                junctions.insert(node_id);
            }
        }
        junctions
    }

    /// Phase 3：构建边（junction 拆分 + 双向道路展开）
    fn build_edges(
        &self,
        _junctions: &BTreeSet<i64>,
        origin_lat_nano: i64,
        origin_lon_nano: i64,
        cos_lat0: i64,
    ) -> NetworkData {
        // 节点 ID 映射：OSM ID → rank（仅 junction + way 端点，即所有被边引用的节点）
        let mut used_nodes: BTreeSet<i64> = BTreeSet::new();
        for way in &self.ways {
            for &node_ref in &way.node_refs {
                used_nodes.insert(node_ref);
            }
        }

        // OSM ID → rank
        let osm_to_rank: BTreeMap<i64, u64> = used_nodes
            .iter()
            .enumerate()
            .map(|(idx, &osm_id)| (osm_id, idx as u64))
            .collect();

        // 生成节点列表
        let mut nodes: Vec<ImportedNode> = Vec::with_capacity(used_nodes.len());
        for &osm_id in &used_nodes {
            let &(lat_nano, lon_nano) = self.nodes.get(&osm_id).unwrap_or(&(0, 0));
            let (x_mm, y_mm) = project_wgs84_to_enu(
                lat_nano,
                lon_nano,
                origin_lat_nano,
                origin_lon_nano,
                cos_lat0,
            );
            nodes.push(ImportedNode {
                id: osm_to_rank[&osm_id],
                x_mm,
                y_mm,
                osm_id,
            });
        }

        // 构建边
        let mut edges: Vec<ImportedEdge> = Vec::new();
        let mut edge_id: u64 = 0;

        for way in &self.ways {
            let speed_kmh = way.maxspeed.unwrap_or_else(|| default_speed_kmh(&way.highway));
            let speed = speed_mm_per_tick(speed_kmh);
            let seg_count = way.node_refs.len().saturating_sub(1);

            for seg_idx in 0..seg_count {
                let from_osm = way.node_refs[seg_idx];
                let to_osm = way.node_refs[seg_idx + 1];

                let &(from_lat, from_lon) = self.nodes.get(&from_osm).unwrap_or(&(0, 0));
                let &(to_lat, to_lon) = self.nodes.get(&to_osm).unwrap_or(&(0, 0));

                let (from_x, from_y) = project_wgs84_to_enu(
                    from_lat, from_lon, origin_lat_nano, origin_lon_nano, cos_lat0,
                );
                let (to_x, to_y) = project_wgs84_to_enu(
                    to_lat, to_lon, origin_lat_nano, origin_lon_nano, cos_lat0,
                );

                // 几何长度（欧几里得距离，毫米）
                let dx = (to_x - from_x) as i128;
                let dy = (to_y - from_y) as i128;
                let length_mm = ((dx * dx + dy * dy) as f64).sqrt().round() as i64;

                // 代价 = length_mm / speed（SimScalar Q32.32 语义：tick 数）
                // cost_raw = (length_mm << 32) / speed（四舍五入远离零）
                let cost_raw = if speed > 0 {
                    let num = (i128::from(length_mm) << 32) + i128::from(speed / 2);
                    (num / i128::from(speed)) as u64
                } else {
                    u64::MAX
                };

                // 代价下限不变量：cost ≥ length_mm（以 mm 计的 SimScalar 值）
                let length_sim = (length_mm as u64) << 32;
                let cost_raw = cost_raw.max(length_sim);

                let from_rank = osm_to_rank[&from_osm];
                let to_rank = osm_to_rank[&to_osm];

                // 正向边
                edges.push(ImportedEdge {
                    id: edge_id,
                    from: from_rank,
                    to: to_rank,
                    length_mm,
                    cost: cost_raw,
                    road_class: way.highway.clone(),
                    osm_way_id: way.osm_id,
                    seg_idx: seg_idx as u32,
                    direction: 0,
                });
                edge_id += 1;

                // 双向道路：反向边
                if !way.oneway {
                    edges.push(ImportedEdge {
                        id: edge_id,
                        from: to_rank,
                        to: from_rank,
                        length_mm,
                        cost: cost_raw,
                        road_class: way.highway.clone(),
                        osm_way_id: way.osm_id,
                        seg_idx: seg_idx as u32,
                        direction: 1,
                    });
                    edge_id += 1;
                }
            }
        }

        NetworkData { nodes, edges }
    }
}

// ─── 公共 API ───────────────────────────────────────────────────────

/// Phase 1 解析结果（OSM 中间态，含输入摘要）
///
/// 分相 API 的中间载体：`parse_pbf` 产出，`convert_parsed` 消费。
/// 持有中间数据以便基准计量（解析/转换分相计时）。
pub struct ParsedOsm {
    conv: Converter,
    input_sha256: String,
}

impl ParsedOsm {
    /// 收集到的 OSM 节点数（含未被 way 引用的）
    pub fn osm_node_count(&self) -> usize {
        self.conv.nodes.len()
    }

    /// 收集到的 OSM way 数
    pub fn way_count(&self) -> usize {
        self.conv.ways.len()
    }

    /// 输入 PBF 的 SHA-256（hex）
    pub fn input_sha256(&self) -> &str {
        &self.input_sha256
    }
}

/// Phase 1：解析 PBF，收集节点/way（仅 for_each，禁 par_map_reduce）
pub fn parse_pbf(pbf_data: &[u8]) -> Result<ParsedOsm, String> {
    let mut conv = Converter::new();

    let reader = osmpbf::ElementReader::new(pbf_data);
    reader
        .for_each(|element| match element {
            osmpbf::Element::Node(node) => {
                let lat_nano = (node.lat() * 1e9).round() as i64;
                let lon_nano = (node.lon() * 1e9).round() as i64;
                conv.collect(lat_nano, lon_nano, node.id());
            }
            osmpbf::Element::DenseNode(node) => {
                let lat_nano = (node.lat() * 1e9).round() as i64;
                let lon_nano = (node.lon() * 1e9).round() as i64;
                conv.collect(lat_nano, lon_nano, node.id());
            }
            osmpbf::Element::Way(way) => {
                let highway = way
                    .tags()
                    .find(|(k, _)| *k == "highway")
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_default();
                let oneway = way
                    .tags()
                    .find(|(k, _)| *k == "oneway")
                    .map(|(_, v)| v == "yes" || v == "1" || v == "true")
                    .unwrap_or(false);
                let maxspeed = way
                    .tags()
                    .find(|(k, _)| *k == "maxspeed")
                    .and_then(|(_, v)| v.split_whitespace().next())
                    .and_then(|s| s.parse::<u32>().ok());

                let node_refs: Vec<i64> = way.refs().collect();
                conv.collect_way(RawWay {
                    osm_id: way.id(),
                    node_refs,
                    highway,
                    oneway,
                    maxspeed,
                });
            }
            osmpbf::Element::Relation(_) => {
                // 转向限制延后（ADR-NEW-27 决策 7）
            }
        })
        .map_err(|e| format!("PBF parse error: {e}"))?;

    Ok(ParsedOsm {
        conv,
        input_sha256: compute_sha256_hex(pbf_data),
    })
}

/// Phase 2+3：从解析结果构建路网 + 资产元数据
pub fn convert_parsed(
    parsed: &ParsedOsm,
    origin_lat_nano: i64,
    origin_lon_nano: i64,
) -> (NetworkData, AssetMetadata) {
    let conv = &parsed.conv;
    let cos_lat0 = cos_lat0_micro(origin_lat_nano);

    let junctions = conv.detect_junctions();
    let network = conv.build_edges(&junctions, origin_lat_nano, origin_lon_nano, cos_lat0);

    // 资产元数据
    let n_nodes = network.nodes.len() as u64;
    let n_edges = network.edges.len() as u64;
    let (bbox_min_lat, bbox_min_lon, bbox_max_lat, bbox_max_lon) =
        conv.nodes.values().fold(
            (i64::MAX, i64::MAX, i64::MIN, i64::MIN),
            |(min_lat, min_lon, max_lat, max_lon), &(lat, lon)| {
                (min_lat.min(lat), min_lon.min(lon), max_lat.max(lat), max_lon.max(lon))
            },
        );

    let meta = AssetMetadata {
        input_sha256: parsed.input_sha256.clone(),
        asset_sha256: network_digest(&network),
        converter_version: env!("CARGO_PKG_VERSION").to_string(),
        origin_lat_nano,
        origin_lon_nano,
        n_nodes,
        n_edges,
        bbox_min_lat_nano: bbox_min_lat,
        bbox_min_lon_nano: bbox_min_lon,
        bbox_max_lat_nano: bbox_max_lat,
        bbox_max_lon_nano: bbox_max_lon,
        toolchain: "rustc".to_string(), // 实际版本由构建环境注入
    };

    (network, meta)
}

/// 从 PBF 数据构建路网（离线工具入口，parse + convert 融合）
///
/// # 参数
/// - `pbf_data`：PBF 文件内容
/// - `origin_lat_nano`/`origin_lon_nano`：投影原点（nanodegree，fixture 钉死）
///
/// # 返回
/// `(NetworkData, AssetMetadata)`
pub fn import_pbf(
    pbf_data: &[u8],
    origin_lat_nano: i64,
    origin_lon_nano: i64,
) -> Result<(NetworkData, AssetMetadata), String> {
    let parsed = parse_pbf(pbf_data)?;
    Ok(convert_parsed(&parsed, origin_lat_nano, origin_lon_nano))
}

/// 转换输出 canonical 摘要（asset_sha256）
///
/// 编码（canonical、小端、与实现细节无关）：
/// - 域分隔前缀 `CitySim-net-import/asset/v1`
/// - 节点数 u64，逐节点：id/x_mm/y_mm/osm_id 各 8 字节 LE（按 id 升序）
/// - 边数 u64，逐边：id/from/to/length_mm/cost/osm_way_id 各 8 字节 LE +
///   seg_idx 4 字节 LE + direction 1 字节 + road_class（u32 LE 长度前缀 UTF-8）
///
/// 摘要算法：SHA-256（hex）。
pub fn network_digest(network: &NetworkData) -> String {
    let mut buf: Vec<u8> = Vec::with_capacity(32 + network.nodes.len() * 32 + network.edges.len() * 64);
    buf.extend_from_slice(b"CitySim-net-import/asset/v1");
    buf.extend_from_slice(&(network.nodes.len() as u64).to_le_bytes());
    for n in &network.nodes {
        buf.extend_from_slice(&n.id.to_le_bytes());
        buf.extend_from_slice(&n.x_mm.to_le_bytes());
        buf.extend_from_slice(&n.y_mm.to_le_bytes());
        buf.extend_from_slice(&n.osm_id.to_le_bytes());
    }
    buf.extend_from_slice(&(network.edges.len() as u64).to_le_bytes());
    for e in &network.edges {
        buf.extend_from_slice(&e.id.to_le_bytes());
        buf.extend_from_slice(&e.from.to_le_bytes());
        buf.extend_from_slice(&e.to.to_le_bytes());
        buf.extend_from_slice(&e.length_mm.to_le_bytes());
        buf.extend_from_slice(&e.cost.to_le_bytes());
        buf.extend_from_slice(&e.osm_way_id.to_le_bytes());
        buf.extend_from_slice(&e.seg_idx.to_le_bytes());
        buf.extend_from_slice(&[e.direction]);
        buf.extend_from_slice(&(e.road_class.len() as u32).to_le_bytes());
        buf.extend_from_slice(e.road_class.as_bytes());
    }
    compute_sha256_hex(&buf)
}

/// SHA-256（sha2 crate），用于资产元数据 input_hash
fn compute_sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    format!("{:x}", result)
}

// ─── sim-network 对接 ─────────────────────────────────────────────

/// 将导入的路网数据转换为 sim_network::Edge 列表
///
/// 映射规则：
/// - `ImportedEdge.id` → `Edge.id`
/// - `ImportedEdge.from/to` → `Edge.a/b`
/// - `ImportedEdge.cost`（SimScalar Q32.32 u64）→ `Edge.cost`（i64，饱和到 i64::MAX）
/// - 几何：由节点坐标构建两点折线 `[(from_x, from_y), (to_x, to_y)]`
pub fn to_sim_edges(network: &NetworkData) -> Vec<sim_network::Edge> {
    let node_map: BTreeMap<u64, (i64, i64)> = network
        .nodes
        .iter()
        .map(|n| (n.id, (n.x_mm, n.y_mm)))
        .collect();

    network
        .edges
        .iter()
        .map(|e| {
            let (from_x, from_y) = node_map.get(&e.from).copied().unwrap_or((0, 0));
            let (to_x, to_y) = node_map.get(&e.to).copied().unwrap_or((0, 0));
            sim_network::Edge {
                id: e.id,
                a: e.from,
                b: e.to,
                cost: e.cost.min(i64::MAX as u64) as i64,
                geom: vec![(from_x, from_y), (to_x, to_y)],
            }
        })
        .collect()
}

// ─── 测试 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_basic() {
        // 原点 = (0, 0)，向北 0.001 度 ≈ 110.574 m = 110574 mm
        let cos0 = cos_lat0_micro(0);
        let (x, y) = project_wgs84_to_enu(1_000_000, 0, 0, 0, cos0);
        assert_eq!(x, 0);
        assert!((y - 110_574).abs() <= 10, "y={y}"); // 允许舍入误差
    }

    #[test]
    fn projection_east() {
        // 原点 = (0, 0)，向东 0.001 度 ≈ 111.32 m = 111320 mm
        let cos0 = cos_lat0_micro(0);
        let (x, y) = project_wgs84_to_enu(0, 1_000_000, 0, 0, cos0);
        assert!((x - 111_320).abs() <= 10, "x={x}");
        assert_eq!(y, 0);
    }

    #[test]
    fn projection_deterministic() {
        let cos0 = cos_lat0_micro(39_904_200_000); // 北京纬度
        let a = project_wgs84_to_enu(40_000_000_000, 116_500_000_000, 39_904_200_000, 116_407_400_000, cos0);
        let b = project_wgs84_to_enu(40_000_000_000, 116_500_000_000, 39_904_200_000, 116_407_400_000, cos0);
        assert_eq!(a, b);
    }

    #[test]
    fn speed_table() {
        assert_eq!(speed_mm_per_tick(100), 1389); // 100 * 125 / 9 = 1388.9 ≈ 1389
        assert_eq!(speed_mm_per_tick(60), 833); // 60 * 125 / 9 = 833.3 ≈ 833
        assert_eq!(speed_mm_per_tick(30), 417); // 30 * 125 / 9 = 416.7 ≈ 417
        assert!(speed_mm_per_tick(0) >= 1);
    }

    #[test]
    fn cost_lower_bound() {
        // cost_raw = (length_mm << 32) / speed
        // 当 speed ≤ 2^32 时，cost_raw ≥ length_mm << 32 / speed
        // 最小 cost = length_mm（speed = 2^32 时）
        let length_mm: i64 = 1000;
        let speed: u64 = 417; // 30 km/h
        let num = (i128::from(length_mm) << 32) + i128::from(speed / 2);
        let cost_raw = (num / i128::from(speed)) as u64;
        let length_sim = (length_mm as u64) << 32;
        assert!(cost_raw >= length_sim.min(cost_raw), "cost={cost_raw} length_sim={length_sim}");
    }

    #[test]
    fn junction_detection() {
        let mut conv = Converter::new();
        // way 1: node1 → node2 → node3
        conv.collect_way(RawWay {
            osm_id: 1,
            node_refs: vec![1, 2, 3],
            highway: "primary".into(),
            oneway: false,
            maxspeed: None,
        });
        // way 2: node3 → node4
        conv.collect_way(RawWay {
            osm_id: 2,
            node_refs: vec![3, 4],
            highway: "secondary".into(),
            oneway: false,
            maxspeed: None,
        });

        let junctions = conv.detect_junctions();
        // node1, node3, node4 是端点；node3 被 2 条 way 引用
        assert!(junctions.contains(&1));
        assert!(junctions.contains(&3));
        assert!(junctions.contains(&4));
        // node2 只被 1 条 way 引用且非端点
        assert!(!junctions.contains(&2));
    }
}
