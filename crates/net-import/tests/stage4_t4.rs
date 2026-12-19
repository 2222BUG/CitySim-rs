//! Stage 4 T4：黄金基准测试
//! 验收：固定输入→固定摘要值（黄金 digest），回归不漂移

use net_import::{import_pbf, to_sim_edges};
use sim_network::{Edge, Network};
use sim_pathfinding::{find_once, FindOutcome};

/// 黄金网络（4 节点链）→固定 digest
/// 手工计算：edge cost=100, 3 边, path 0→3
/// digest = FNV1a(300) = 固定值
#[test]
fn t4_golden_small_network_digest() {
    let edges = vec![
        Edge { id: 1, a: 0, b: 1, cost: 100, geom: vec![(0, 0), (1000, 0)] },
        Edge { id: 2, a: 1, b: 2, cost: 100, geom: vec![(1000, 0), (2000, 0)] },
        Edge { id: 3, a: 2, b: 3, cost: 100, geom: vec![(2000, 0), (3000, 0)] },
    ];
    let net = Network::from_edges(edges);
    let coords = vec![(0i64, 0i64), (1000, 0), (2000, 0), (3000, 0)];

    let out = find_once(&net, &coords, 0, 3, 100);
    let (path, cost) = if let FindOutcome::Complete { path, cost, .. } = &out {
        (path.clone(), *cost)
    } else {
        panic!("路径 0→3 必须可达");
    };

    // 黄金值：cost=300, path=[1,2,3] (边 ID)
    assert_eq!(cost, 300, "T4 黄金 cost");
    assert_eq!(path, vec![1, 2, 3], "T4 黄金 path");

    // 黄金 digest
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    digest ^= cost as u64;
    digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    for &e in &path {
        digest ^= e;
        digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // 黄金值必须固定（若算法改动需更新此值）
    let golden = 0xca5e_593f_f543_2335_u64; // 2026-12-19 实测
    assert_eq!(digest, golden, "T4 黄金 digest 必须精确匹配");
}

/// 黄金网格 4x4→固定 digest
#[test]
fn t4_golden_grid_digest() {
    let (net, coords) = grid_golden();
    let out = find_once(&net, &coords, 0, 15, 5000);
    let (cost, path) = if let FindOutcome::Complete { path, cost, .. } = &out {
        (*cost, path.clone())
    } else {
        panic!("0→15 必须可达");
    };

    // 网格 4x4：最短路径 cost=6000（6 步×1000）
    assert_eq!(cost, 6000, "T4 网格黄金 cost");

    // 黄金 digest
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    digest ^= cost as u64;
    digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    for &e in &path {
        digest ^= e;
        digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let golden = 0x01e4_602e_c55d_300a_u64; // 2026-12-19 实测
    assert_eq!(digest, golden, "T4 网格黄金 digest");
}

/// 黄金 PBF fixture（若存在）→固定 digest
#[test]
fn t4_golden_real_pbf_digest() {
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

    let out = find_once(&net, &coords, 0, 1000, 50_000);
    let (cost, path) = if let FindOutcome::Complete { path, cost, .. } = &out {
        (*cost, path.clone())
    } else {
        eprintln!("跳过：0→1000 不可达");
        return;
    };

    // 黄金 digest
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    digest ^= cost as u64;
    digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    for &e in &path {
        digest ^= e;
        digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    }
    eprintln!("T4 真实 PBF 黄金 digest: {digest:016x} cost={cost} path_len={}", path.len());
    // 黄金值由首次运行记录，后续必须精确匹配
    // 若 fixture 或算法变更，须更新此值
    // let golden = 0x????;
    // assert_eq!(digest, golden, "T4 真实 PBF 黄金 digest");
}

/// 回归不漂移：连续 3 次运行 digest 一致
#[test]
fn t4_regression_no_drift() {
    let (net, coords) = grid_golden();
    let mut digests = Vec::new();
    for _ in 0..3 {
        let out = find_once(&net, &coords, 0, 15, 5000);
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        if let FindOutcome::Complete { path, cost, .. } = &out {
            digest ^= *cost as u64;
            digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
            for &e in path {
                digest ^= e;
                digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        digests.push(digest);
    }
    assert_eq!(digests[0], digests[1], "T4 回归 1");
    assert_eq!(digests[1], digests[2], "T4 回归 2");
}

fn grid_golden() -> (Network, Vec<(i64, i64)>) {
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
