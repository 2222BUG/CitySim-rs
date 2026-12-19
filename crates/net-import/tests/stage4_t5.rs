//! Stage 4 T5：性能测试
//! 验收：导入耗时/内存/图规模指标（基准记录，非硬门限）

use net_import::{import_pbf, to_sim_edges};
use sim_network::{Edge, Network};
use sim_pathfinding::{find_once, FindOutcome};
use std::time::Instant;

/// T5-1 小网络性能（毫秒级）
#[test]
fn t5_small_network_perf() {
    let edges = small_edges(1000);
    let start = Instant::now();
    let net = Network::from_edges(edges);
    let build_time = start.elapsed();

    let coords: Vec<(i64, i64)> = (0..1000).map(|i| (i * 1000, 0)).collect();
    let start = Instant::now();
    let out = find_once(&net, &coords, 0, 999, 50_000);
    let astar_time = start.elapsed();

    eprintln!("T5-1 小网络(1000边): build={build_time:?} astar={astar_time:?}");
    assert!(matches!(out, FindOutcome::Complete { .. }), "路径必须可达");
}

/// T5-2 网格性能（万级边）
#[test]
fn t5_grid_perf() {
    let (net, coords) = grid_100x100();
    let start = Instant::now();
    let out = find_once(&net, &coords, 0, 9999, 500_000);
    let astar_time = start.elapsed();
    eprintln!("T5-2 网格(100x100, ~20000边): astar={astar_time:?}");
    assert!(matches!(out, FindOutcome::Complete { .. }), "路径必须可达");
}

/// T5-3 真实 PBF 导入性能（39MB）
#[test]
fn t5_real_pbf_perf() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在");
        return;
    }
    let pbf_data = std::fs::read(fixture).expect("读 PBF");
    let start = Instant::now();
    let (network_data, meta) = import_pbf(&pbf_data, 1290000000, 103800000000).expect("导入");
    let import_time = start.elapsed();

    let start = Instant::now();
    let sim_edges = to_sim_edges(&network_data);
    let n_edges = sim_edges.len();
    let net = Network::from_edges(sim_edges);
    let build_time = start.elapsed();

    let n_nodes = network_data.nodes.len();
    eprintln!("T5-3 真实 PBF: import={import_time:?} build={build_time:?} nodes={n_nodes} edges={n_edges}");

    // 内存估算
    let mem_estimate = n_nodes * 40 + n_edges * 100; // 粗估
    eprintln!("T5-3 内存估算: ~{:.1} MB", mem_estimate as f64 / 1e6);
}

/// T5-4 真实 PBF A* 性能
#[test]
fn t5_real_pbf_astar_perf() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在");
        return;
    }
    let pbf_data = std::fs::read(fixture).expect("读 PBF");
    let (network_data, _meta) = import_pbf(&pbf_data, 1290000000, 103800000000).expect("导入");
    let sim_edges = to_sim_edges(&network_data);
    let net = Network::from_edges(sim_edges);
    let coords: Vec<(i64, i64)> = network_data.nodes.iter().map(|n| (n.x_mm, n.y_mm)).collect();

    let start = Instant::now();
    let out = find_once(&net, &coords, 0, 10000, 500_000);
    let astar_time = start.elapsed();
    eprintln!("T5-4 真实 PBF A*: 0→10000 astar={astar_time:?}");
    if let FindOutcome::Complete { cost, .. } = &out {
        eprintln!("T5-4 cost={cost}");
    }
}

fn small_edges(n: u64) -> Vec<Edge> {
    (0..n).map(|i| Edge {
        id: i + 1,
        a: i,
        b: i + 1,
        cost: 1000,
        geom: vec![(i as i64 * 1000, 0), ((i + 1) as i64 * 1000, 0)],
    }).collect()
}

fn grid_100x100() -> (Network, Vec<(i64, i64)>) {
    let mut net = Network::new();
    let mut coords = Vec::new();
    for y in 0..100u64 {
        for x in 0..100u64 {
            coords.push((x as i64 * 1000, y as i64 * 1000));
        }
    }
    let mut eid = 1u64;
    for y in 0..100u64 {
        for x in 0..100u64 {
            let n = y * 100 + x;
            if x + 1 < 100 {
                net.publish(sim_network::Tx { id: eid * 100, ops: vec![sim_network::Op::AddEdge(Edge {
                    id: eid, a: n, b: n + 1, cost: 1000,
                    geom: vec![(x as i64 * 1000, y as i64 * 1000), ((x + 1) as i64 * 1000, y as i64 * 1000)],
                })]}).unwrap();
                eid += 1;
            }
            if y + 1 < 100 {
                net.publish(sim_network::Tx { id: eid * 100, ops: vec![sim_network::Op::AddEdge(Edge {
                    id: eid, a: n, b: n + 100, cost: 1000,
                    geom: vec![(x as i64 * 1000, y as i64 * 1000), (x as i64 * 1000, (y + 1) as i64 * 1000)],
                })]}).unwrap();
                eid += 1;
            }
        }
    }
    (net, coords)
}
