//! 测试公共设施：真实 fixture 路径解析
//!
//! cargo test 的 CWD 是各 crate 根目录（crates/net-import），
//! fixture 实际位于 workspace 根 docs/benchmarks/fixtures/。
//! 解析顺序：CWD 相对（直接运行测试 exe 的兼容路径）→ workspace 根相对。

#![allow(dead_code)]

use std::path::PathBuf;

/// 真实 PBF fixture 路径（不存在时返回 None，测试跳过）
pub fn fixture_pbf_path() -> Option<PathBuf> {
    let rel = PathBuf::from("docs/benchmarks/fixtures/singapore-latest.osm.pbf");
    if rel.exists() {
        return Some(rel);
    }
    let ws = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/benchmarks/fixtures/singapore-latest.osm.pbf");
    if ws.exists() {
        return Some(ws);
    }
    None
}

/// 读取真实 PBF fixture（不存在时返回 None，测试跳过）
pub fn load_fixture_pbf() -> Option<Vec<u8>> {
    let path = fixture_pbf_path()?;
    std::fs::read(path).ok()
}
