//! Stage 4 T6：50 万节点级基准（ADR-NEW-27 验证方法 T6）
//! 验收：解析/转换/内存/digest 四项计量，报告入 docs/benchmarks/
//!
//! 本文件同时钉扎 network_digest 的 canonical 编码黄金值（回归锚点）。
//! 真实 fixture（singapore-latest.osm.pbf）不存在时，fixture 相关测试跳过（CI 安全）。

#![forbid(unsafe_code)]

mod common;

use net_import::{
    convert_parsed, import_pbf, network_digest, parse_pbf, ImportedEdge, ImportedNode,
    NetworkData,
};
use std::time::Instant;

/// 投影原点（fixture 钉死）：新加坡市中心 (1.29°N, 103.8°E)
const ORIGIN_LAT: i64 = 1_290_000_000;
const ORIGIN_LON: i64 = 103_800_000_000;

/// 手工小网络（3 节点 2 边），用于 digest 黄金锚点
fn golden_network() -> NetworkData {
    NetworkData {
        nodes: vec![
            ImportedNode { id: 0, x_mm: 0, y_mm: 0, osm_id: 100 },
            ImportedNode { id: 1, x_mm: 1_000, y_mm: 0, osm_id: 200 },
            ImportedNode { id: 2, x_mm: 2_000, y_mm: 1_000, osm_id: 300 },
        ],
        edges: vec![
            ImportedEdge {
                id: 0,
                from: 0,
                to: 1,
                length_mm: 1_000,
                cost: 1_000u64 << 32,
                road_class: "primary".into(),
                osm_way_id: 1,
                seg_idx: 0,
                direction: 0,
            },
            ImportedEdge {
                id: 1,
                from: 1,
                to: 2,
                length_mm: 1_414,
                cost: 1_414u64 << 32,
                road_class: "residential".into(),
                osm_way_id: 1,
                seg_idx: 1,
                direction: 1,
            },
        ],
    }
}

/// T6-1 network_digest canonical 编码黄金值（回归不漂移）
///
/// 黄金值由 2026-12-20 首次实测钉扎；编码或算法变更须更新并记录。
#[test]
fn t6_asset_digest_golden() {
    let digest = network_digest(&golden_network());
    let golden = "e03d86857cbeb83dd74c5ec5082f69a05f680106caac26865fb6767d044bea8d";
    assert_eq!(digest, golden, "T6-1 asset digest 黄金值必须精确匹配");
}

/// T6-2 network_digest 确定性 + 敏感性
#[test]
fn t6_asset_digest_deterministic() {
    let a = network_digest(&golden_network());
    let b = network_digest(&golden_network());
    assert_eq!(a, b, "T6-2 同输入两次 digest 必须一致");

    // 输入微变 → digest 必须变化（敏感性）
    let mut net = golden_network();
    net.edges[0].cost ^= 1;
    let c = network_digest(&net);
    assert_ne!(a, c, "T6-2 cost 微变必须改变 digest");

    let mut net = golden_network();
    net.nodes[1].x_mm += 1;
    let d = network_digest(&net);
    assert_ne!(a, d, "T6-2 坐标微变必须改变 digest");

    let mut net = golden_network();
    net.edges[1].road_class = "secondary".into();
    let e = network_digest(&net);
    assert_ne!(a, e, "T6-2 road_class 变化必须改变 digest");
}

/// T6-3 分相 API 与融合 API 等价（fixture 存在时）
#[test]
fn t6_phased_matches_fused() {
    let Some(pbf_data) = common::load_fixture_pbf() else {
        eprintln!("跳过：fixture 不存在");
        return;
    };

    let fused = import_pbf(&pbf_data, ORIGIN_LAT, ORIGIN_LON).expect("融合导入");
    let parsed = parse_pbf(&pbf_data).expect("解析");
    let phased = convert_parsed(&parsed, ORIGIN_LAT, ORIGIN_LON);

    assert_eq!(fused.0, phased.0, "T6-3 分相与融合 NetworkData 必须逐字段一致");
    assert_eq!(fused.1.input_sha256, phased.1.input_sha256);
    assert_eq!(fused.1.asset_sha256, phased.1.asset_sha256);
    assert_eq!(fused.1.n_nodes, phased.1.n_nodes);
    assert_eq!(fused.1.n_edges, phased.1.n_edges);
}

/// T6-4 50 万节点级基准：解析/转换/内存/digest 计量（fixture 存在时）
///
/// 计量口径（报告同步记录）：
/// - 解析 = parse_pbf（PBF 解析 + 元素收集 + input_sha256 计量）
/// - 转换 = convert_parsed 合计（junction 检测 + 边构建 + 元数据 + 输出 digest）
/// - digest = network_digest 单独计量；净转换 = 转换合计 − digest
/// - 内存 = 保留态结构精确字节（size_of 口径）+ 中间态估算（公式见报告）
#[test]
fn t6_scale_benchmark_500k() {
    let Some(fixture) = common::fixture_pbf_path() else {
        eprintln!("跳过：fixture 不存在");
        return;
    };

    let t_io = Instant::now();
    let pbf_data = std::fs::read(&fixture).expect("读 PBF");
    let io_time = t_io.elapsed();

    let t_parse = Instant::now();
    let parsed = parse_pbf(&pbf_data).expect("解析");
    let parse_time = t_parse.elapsed();

    let t_convert = Instant::now();
    let (network, meta) = convert_parsed(&parsed, ORIGIN_LAT, ORIGIN_LON);
    let convert_total_time = t_convert.elapsed();

    let t_digest = Instant::now();
    let digest = network_digest(&network);
    let digest_time = t_digest.elapsed();

    assert_eq!(digest, meta.asset_sha256, "T6-4 convert 内 digest 必须一致");
    assert!(meta.n_nodes >= 500_000, "T6-4 节点数必须 ≥ 50 万：{}", meta.n_nodes);

    // 保留态结构精确字节（size_of 口径 + road_class 堆字节）
    let retained_nodes_bytes = network.nodes.len() * std::mem::size_of::<ImportedNode>();
    let retained_edges_bytes = network.edges.len() * std::mem::size_of::<ImportedEdge>()
        + network.edges.iter().map(|e| e.road_class.len()).sum::<usize>();
    let retained_bytes = retained_nodes_bytes + retained_edges_bytes;

    // 中间态估算（BTreeMap 结点 ~48 B/entry、RawWay 头 ~80 B + node_refs 8 B/ref）
    let intermediate_estimate = parsed.osm_node_count() * 48
        + parsed.way_count() * 80
        + network.edges.len() / 2 * 8; // node_refs 总量 ≈ 段数 + way 数（近似）

    eprintln!("T6-4 === 50 万节点级基准 ===");
    eprintln!("T6-4 input_sha256={}", meta.input_sha256);
    eprintln!("T6-4 asset_sha256={}", meta.asset_sha256);
    eprintln!("T6-4 osm_nodes={} osm_ways={}", parsed.osm_node_count(), parsed.way_count());
    eprintln!("T6-4 net_nodes={} net_edges={}", meta.n_nodes, meta.n_edges);
    eprintln!("T6-4 io_read={io_time:?}");
    eprintln!("T6-4 parse={parse_time:?}");
    eprintln!("T6-4 convert_total={convert_total_time:?}");
    eprintln!("T6-4 digest={digest_time:?}");
    eprintln!("T6-4 retained_bytes={} (nodes={} edges={})", retained_bytes, retained_nodes_bytes, retained_edges_bytes);
    eprintln!("T6-4 intermediate_estimate_bytes={}", intermediate_estimate);
}
