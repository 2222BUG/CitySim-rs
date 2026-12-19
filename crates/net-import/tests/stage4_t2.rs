//! Stage 4 T2：真实路网对接测试
//! net-import → sim-network → sim-pathfinding 全链路
//! 验收：同种子两跑摘要一致；路径结果可复现

use net_import::{import_pbf, to_sim_edges};
use sim_network::{Edge, Network};
use sim_pathfinding::find_once;

/// 从文件读 PBF（测试用小 fixture 或新加坡）
fn load_pbf(path: &str) -> (Vec<u8>, i64, i64) {
    let data = std::fs::read(path).expect("PBF 文件读取");
    (data, 1290000000, 103800000000)
}

/// T2-1 小规模确定性：3 节点手工图全链（net-import→sim-network→A*）
#[test]
fn t2_small_network_deterministic() {
    // 构造 3 节点手工 Edge 列表（模拟 net-import 输出）
    let edges = vec![
        Edge { id: 1, a: 0, b: 1, cost: 100, geom: vec![(0, 0), (1000, 0)] },
        Edge { id: 2, a: 1, b: 2, cost: 200, geom: vec![(1000, 0), (2000, 0)] },
        Edge { id: 3, a: 0, b: 2, cost: 500, geom: vec![(0, 0), (2000, 0)] },
    ];
    let net = Network::from_edges(edges);
    let coords = vec![(0i64, 0i64), (1000, 0), (2000, 0)];

    // 两次运行必须逐边一致
    let a = find_once(&net, &coords, 0, 2, 1000);
    let b = find_once(&net, &coords, 0, 2, 1000);
    assert_eq!(a, b, "T2-1 两次运行必须逐边一致");
}

/// T2-2 真实 PBF 全链（若 fixture 存在）
#[test]
fn t2_real_pbf_full_chain() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在（{}）", fixture);
        return;
    }
    let (pbf_data, origin_lat, origin_lon) = load_pbf(fixture);
    let (network_data, meta) = import_pbf(&pbf_data, origin_lat, origin_lon).expect("导入");

    // 元数据验证
    assert_eq!(meta.converter_version, "0.1.0");
    assert!(meta.n_nodes > 1_000_000, "新加坡节点数 > 100 万");
    assert!(meta.n_edges > 2_000_000, "新加坡边数 > 200 万");

    // 转 sim-network
    let sim_edges = to_sim_edges(&network_data);
    assert_eq!(sim_edges.len() as u64, meta.n_edges, "边数一致");

    // 构建 Network
    let net = Network::from_edges(sim_edges);
    assert_eq!(net.node_count(), meta.n_nodes, "节点数一致");

    // 从真实节点取两个（开头和结尾）做 A*
    let coords: Vec<(i64, i64)> = network_data.nodes.iter().map(|n| (n.x_mm, n.y_mm)).collect();
    let start = 0u64;
    let goal = network_data.nodes.len() as u64 - 1;

    // 两次运行逐边一致
    let a = find_once(&net, &coords, start, goal, 100_000);
    let b = find_once(&net, &coords, start, goal, 100_000);
    assert_eq!(a, b, "T2-2 真实路网两次运行必须逐边一致");
}

/// T2-3 代价下限不变量在真实数据上成立
#[test]
fn t2_cost_lower_bound_on_real_data() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在");
        return;
    }
    let (pbf_data, origin_lat, origin_lon) = load_pbf(fixture);
    let (network_data, _meta) = import_pbf(&pbf_data, origin_lat, origin_lon).expect("导入");

    // 采样 1000 条边验证 cost ≥ 几何长度
    for (i, e) in network_data.edges.iter().step_by(6511).take(1000).enumerate() {
        let from = &network_data.nodes[e.from as usize];
        let to = &network_data.nodes[e.to as usize];
        let dx = to.x_mm - from.x_mm;
        let dy = to.y_mm - from.y_mm;
        let geom_len = ((dx * dx + dy * dy) as f64).sqrt() as i64;
        let cost_as_i64 = e.cost.min(i64::MAX as u64) as i64;
        assert!(cost_as_i64 >= geom_len, "边 {} 代价 {} < 几何长度 {}", i, cost_as_i64, geom_len);
    }
}

/// T2-4 真实路网确定性摘要（A* 结果 hash 稳定）
#[test]
fn t2_real_pbf_astar_digest_stable() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在");
        return;
    }
    let (pbf_data, origin_lat, origin_lon) = load_pbf(fixture);
    let (network_data, _meta) = import_pbf(&pbf_data, origin_lat, origin_lon).expect("导入");
    let sim_edges = to_sim_edges(&network_data);
    let net = Network::from_edges(sim_edges);
    let coords: Vec<(i64, i64)> = network_data.nodes.iter().map(|n| (n.x_mm, n.y_mm)).collect();

    // 取 5 对节点做 A*，汇总路径 ID 做 FNV hash
    let pairs = [(0u64, 100u64), (1000, 5000), (10000, 50000), (100000, 200000), (500000, 1000000)];
    let mut hash1 = 0xcbf2_9ce4_8422_2325u64;
    let mut hash2 = 0xcbf2_9ce4_8422_2325u64;
    for &(s, g) in &pairs {
        if g >= net.node_count() { continue; }
        let out = find_once(&net, &coords, s, g, 50_000);
        if let sim_pathfinding::FindOutcome::Complete { path, cost, .. } = &out {
            for &eid in path {
                hash1 ^= eid;
                hash1 = hash1.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash1 ^= *cost as u64;
            hash1 = hash1.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    // 第二轮
    for &(s, g) in &pairs {
        if g >= net.node_count() { continue; }
        let out = find_once(&net, &coords, s, g, 50_000);
        if let sim_pathfinding::FindOutcome::Complete { path, cost, .. } = &out {
            for &eid in path {
                hash2 ^= eid;
                hash2 = hash2.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash2 ^= *cost as u64;
            hash2 = hash2.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(hash1, hash2, "T2-4 两轮 A* 摘要必须一致");
    eprintln!("A* 摘要: {hash1:016x}");
}
