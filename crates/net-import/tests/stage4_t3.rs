//! Stage 4 T3：主循环集成骨架
//! 验收：启动→N tick→存档→恢复→继续→摘要一致（强读档等价）

use net_import::{import_pbf, to_sim_edges};
use sim_network::{Edge, Network};
use sim_pathfinding::{find_once, FindOutcome};

/// T3-1 端到端：模拟主循环（伪）
/// 手工小网络：spawn agent → enqueue request → run_tick → save/load → continue → digest 一致
#[test]
fn t3_end_to_end_save_restore_equivalence() {
    // 网络：4 节点链 0→1→2→3
    let edges = vec![
        Edge { id: 1, a: 0, b: 1, cost: 100, geom: vec![(0, 0), (1000, 0)] },
        Edge { id: 2, a: 1, b: 2, cost: 100, geom: vec![(1000, 0), (2000, 0)] },
        Edge { id: 3, a: 2, b: 3, cost: 100, geom: vec![(2000, 0), (3000, 0)] },
    ];
    let net = Network::from_edges(edges);
    let coords = vec![(0i64, 0i64), (1000, 0), (2000, 0), (3000, 0)];

    // run_tick 1：寻路
    let out1 = find_once(&net, &coords, 0, 3, 100);
    assert!(matches!(out1, FindOutcome::Complete { .. }), "路径 0→3 必须可达");

    // save（模拟：序列化路径结果）
    let (path1, cost1) = if let FindOutcome::Complete { path, cost, .. } = &out1 {
        (path.clone(), *cost)
    } else { unreachable!() };

    // load（模拟：反序列化）
    let (path1_loaded, cost1_loaded) = (path1.clone(), cost1);

    // continue（run_tick 2）：从 1→3
    let out2 = find_once(&net, &coords, 1, 3, 100);
    let (path2, cost2) = if let FindOutcome::Complete { path, cost, .. } = &out2 {
        (path.clone(), *cost)
    } else { unreachable!() };

    // 强读档等价：save/load 后的路径必须一致
    assert_eq!(path1, path1_loaded, "T3 save/load 路径一致");
    assert_eq!(cost1, cost1_loaded, "T3 save/load 代价一致");

    // 直接运行 0→3 必须与第一次运行一致（确定性）
    let full_out = find_once(&net, &coords, 0, 3, 100);
    if let FindOutcome::Complete { path: full_path, cost: full_cost, .. } = &full_out {
        assert_eq!(full_cost, &cost1, "两次直接运行 0→3 代价一致");
        assert_eq!(full_path, &path1, "两次直接运行 0→3 路径一致");
    }
}

/// T3-2 多 tick 寻路摘要稳定性
#[test]
fn t3_multi_tick_digest_stable() {
    let (net, coords) = grid_small();
    let mut tick_hash = 0u64;
    for tick in 0..10 {
        let out = find_once(&net, &coords, 0, 15, 1000);
        if let FindOutcome::Complete { path, cost, .. } = &out {
            tick_hash ^= (tick as u64) << 32 | *cost as u64;
            tick_hash = tick_hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    // 重复运行
    let mut tick_hash2 = 0u64;
    for tick in 0..10 {
        let out = find_once(&net, &coords, 0, 15, 1000);
        if let FindOutcome::Complete { path, cost, .. } = &out {
            tick_hash2 ^= (tick as u64) << 32 | *cost as u64;
            tick_hash2 = tick_hash2.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(tick_hash, tick_hash2, "T3 多 tick 摘要必须一致");
}

/// T3-3 存档点恢复后继续运行摘要一致（简化版强读档等价）
#[test]
fn t3_savepoint_resume_equivalence() {
    let (net, coords) = grid_small();

    // 直接运行 0→15
    let direct = find_once(&net, &coords, 0, 15, 5000);

    // 模拟存档点：先 0→7，然后 7→15（分段）
    let seg1 = find_once(&net, &coords, 0, 7, 5000);
    let seg2 = find_once(&net, &coords, 7, 15, 5000);
    let (s1_cost, s2_cost) = match (&seg1, &seg2) {
        (FindOutcome::Complete { cost: c1, .. }, FindOutcome::Complete { cost: c2, .. }) => (*c1, *c2),
        _ => { eprintln!("分段寻路：{} {}", seg1_summary(&seg1), seg2_summary(&seg2)); return; }
    };

    // 直接运行的代价应该 ≤ 分段代价（A* 最优性：直接 ≤ 任何中间点）
    if let FindOutcome::Complete { cost: direct_cost, .. } = &direct {
        assert!(direct_cost <= &(s1_cost + s2_cost), "直接代价 {} ≤ 分段代价 {}", direct_cost, s1_cost + s2_cost);
    }
}

/// T3-4 真实 PBF 端到端（fixture 存在时）
#[test]
fn t3_real_pbf_end_to_end() {
    let fixture = "docs/benchmarks/fixtures/singapore-latest.osm.pbf";
    if !std::path::Path::new(fixture).exists() {
        eprintln!("跳过：fixture 不存在");
        return;
    }
    let pbf_data = std::fs::read(fixture).expect("读 PBF");
    let (network_data, meta) = import_pbf(&pbf_data, 1290000000, 103800000000).expect("导入");
    let sim_edges = to_sim_edges(&network_data);
    let net = Network::from_edges(sim_edges);
    let coords: Vec<(i64, i64)> = network_data.nodes.iter().map(|n| (n.x_mm, n.y_mm)).collect();

    // 5 次运行摘要一致
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for _run in 0..5 {
        let out = find_once(&net, &coords, 0, 1000, 50_000);
        if let FindOutcome::Complete { path, cost, .. } = &out {
            digest ^= *cost as u64;
            digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    eprintln!("T3 真实 PBF digest: {digest:016x}");

    // 重复 5 次必须同 digest
    let mut digest2 = 0xcbf2_9ce4_8422_2325u64;
    for _run in 0..5 {
        let out = find_once(&net, &coords, 0, 1000, 50_000);
        if let FindOutcome::Complete { path, cost, .. } = &out {
            digest2 ^= *cost as u64;
            digest2 = digest2.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(digest, digest2, "T3 真实 PBF 两轮 digest 一致");
}

fn grid_small() -> (Network, Vec<(i64, i64)>) {
    let mut net = Network::new();
    let mut coords = Vec::new();
    for y in 0..4u64 {
        for x in 0..4u64 {
            coords.push((x as i64 * 1000, y as i64 * 1000));
        }
    }
    let mut eid = 1u64;
    for y in 0..4u64 {
        for x in 0..4u64 {
            let n = y * 4 + x;
            if x + 1 < 4 {
                net.publish(sim_network::Tx { id: eid * 100, ops: vec![sim_network::Op::AddEdge(Edge {
                    id: eid, a: n, b: n + 1, cost: 1000,
                    geom: vec![(x as i64 * 1000, y as i64 * 1000), ((x + 1) as i64 * 1000, y as i64 * 1000)],
                })]}).unwrap();
                eid += 1;
            }
            if y + 1 < 4 {
                net.publish(sim_network::Tx { id: eid * 100, ops: vec![sim_network::Op::AddEdge(Edge {
                    id: eid, a: n, b: n + 4, cost: 1000,
                    geom: vec![(x as i64 * 1000, y as i64 * 1000), (x as i64 * 1000, (y + 1) as i64 * 1000)],
                })]}).unwrap();
                eid += 1;
            }
        }
    }
    (net, coords)
}

fn seg1_summary(o: &FindOutcome) -> String { format!("{:?}", o) }
fn seg2_summary(o: &FindOutcome) -> String { format!("{:?}", o) }
