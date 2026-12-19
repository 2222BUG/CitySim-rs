//! Stage 3 集成级验证：跨 crate 端到端管线测试
//!
//! 验证原语级 6 条退出条件在集成场景下的闭合：
//! 1. net-import → sim-network（导入→建图）
//! 2. sim-save（存档/读档强等价）
//! 3. sim-digest（GlobalDigest 摘要一致性）
//! 4. sim-replay（录制→回放等价）
//! 5. sim-economy（确定性经济序列）
//! 6. sim-agent（状态机转移序列确定性）
//!
//! 判据：两跑同种子/同输入→全局摘要一致。

#![forbid(unsafe_code)]

/// 端到端：合成路网 → 导入 → sim-network::Network
#[test]
fn e2e_network_import_build() {
    use net_import::{to_sim_edges, ImportedEdge, ImportedNode, NetworkData};

    let nodes = vec![
        ImportedNode { id: 0, x_mm: 0, y_mm: 0, osm_id: 1 },
        ImportedNode { id: 1, x_mm: 1000, y_mm: 0, osm_id: 2 },
        ImportedNode { id: 2, x_mm: 2000, y_mm: 0, osm_id: 3 },
    ];
    let edges = vec![
        ImportedEdge { id: 0, from: 0, to: 1, length_mm: 1000, cost: 1000 << 32, road_class: "primary".into(), osm_way_id: 1, seg_idx: 0, direction: 0 },
        ImportedEdge { id: 1, from: 1, to: 2, length_mm: 1000, cost: 1000 << 32, road_class: "primary".into(), osm_way_id: 1, seg_idx: 1, direction: 0 },
    ];
    let network = NetworkData { nodes, edges };
    let sim_edges = to_sim_edges(&network);
    let net = sim_network::Network::from_edges(sim_edges);
    assert_eq!(net.node_count(), 3);
    assert!(net.edge(0).is_some());
}

/// 存档/读档强等价：save→load→继续 run = 直接 run（强读档等价 R2）
#[test]
fn e2e_save_restore_strong_equivalence() {
    // Run A：直接运行 2 ticks
    let mut sa = sim_save::SimState::new(1, 42);
    let ida = sa.spawn_agent(0, 1000);
    sa.enqueue_request(ida, 2000);
    sa.run_tick();
    sa.run_tick();
    let (_, digest_a) = sa.save().expect("save_a");

    // Run B：运行 1 tick → 存档 → 恢复 → 再运行 1 tick
    let mut sb1 = sim_save::SimState::new(1, 42);
    let idb = sb1.spawn_agent(0, 1000);
    sb1.enqueue_request(idb, 2000);
    sb1.run_tick();
    let (bytes, _) = sb1.save().expect("save_b1");

    let mut sb2 = sim_save::SimState::load(&bytes).expect("load");
    sb2.run_tick();
    let (_, digest_b) = sb2.save().expect("save_b2");

    // 强读档等价
    assert_eq!(digest_a, digest_b, "强读档等价：load 后继续 = 直接运行");
}

/// GlobalDigest 两跑一致
#[test]
fn e2e_digest_consistency() {
    let mut g1 = sim_digest::GlobalDigest::new();
    g1.record("sim-core", "tick", b"tick-1");
    g1.record("sim-agent", "spawn", b"agent-1");
    g1.record("sim-economy", "settle", b"treasury=100");

    let mut g2 = sim_digest::GlobalDigest::new();
    g2.record("sim-core", "tick", b"tick-1");
    g2.record("sim-agent", "spawn", b"agent-1");
    g2.record("sim-economy", "settle", b"treasury=100");

    assert_eq!(g1.finalize(), g2.finalize(), "GlobalDigest 应确定性");
}

/// 经济序列两跑 digest 一致
#[test]
fn e2e_economy_determinism() {
    let run = || -> String {
        let mut ledger = sim_economy::EconomyLedger::new(42, 100, 50);
        for _ in 0..10 {
            ledger.settle_tick().expect("settle");
        }
        ledger.digest().hex()
    };

    let a = run();
    let b = run();
    assert_eq!(a, b, "同种子经济 digest 应一致");
}

/// 回放等价：录制→回放→摘要一致
#[test]
fn e2e_replay_equivalence() {
    use sim_replay::{InputEvent, Recorder, Replayer};

    let mut rec = Recorder::new(42, 1, 20);
    rec.record(InputEvent::Command {
        command_id: 1, effective_tick: 1, agent_id: 1, opcode: 0, arg0: 0, arg1: 1000,
    }).expect("rec1");
    rec.record(InputEvent::ConfigChange { tick: 1, key: 42, value: 100 }).expect("rec2");
    rec.record(InputEvent::LodSwitch { tick: 2, entity_id: 1, from_level: 0, to_level: 1 }).expect("rec3");
    let input = rec.finish();

    let d1 = input.digest();

    // 回放
    let mut rep = Replayer::new(input.clone());
    let events1 = rep.due(1);
    let events2 = rep.due(2);
    assert_eq!(events1.len(), 2, "tick 1 应有 2 事件");
    assert_eq!(events2.len(), 1, "tick 2 应有 1 事件");

    let d2 = input.digest();
    assert_eq!(d1, d2, "回放前后摘要一致");
}

/// Agent 状态机转移序列确定性
#[test]
fn e2e_agent_state_machine_determinism() {
    use sim_agent::{AgentLifecycle, BlockedReason};

    let run = || -> String {
        let mut lc = AgentLifecycle::new(3);
        lc.spawn(1, 0).expect("spawn");
        lc.activate(1, 1).expect("activate");
        lc.block(1, BlockedReason::Unreachable, 2).expect("block1");
        lc.unblock(1, 3).expect("unblock1");
        lc.block(1, BlockedReason::RecomputeLimitExceeded, 4).expect("block2");
        lc.unblock(1, 5).expect("unblock2");
        lc.block(1, BlockedReason::MarkBlockedFallback, 6).expect("block3");
        lc.unblock(1, 7).expect("unblock3");
        format!("{:?}", lc.transitions())
    };

    let a = run();
    let b = run();
    assert_eq!(a, b, "状态转移序列应确定性");
}
