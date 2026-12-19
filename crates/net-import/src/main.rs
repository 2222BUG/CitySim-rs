//! net-import CLI：OSM PBF → CitySim CSR 路网确定性转换器
//!
//! 用法：net-import <input.pbf> [--origin-lat <nano>] [--origin-lon <nano>] [--output <path>]

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("用法: net-import <input.pbf> [--origin-lat <nano>] [--origin-lon <nano>] [--output <path>]");
        return ExitCode::FAILURE;
    }

    let input_path = &args[1];
    let mut origin_lat_nano: i64 = 0;
    let mut origin_lon_nano: i64 = 0;
    let mut output_path: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--origin-lat" => {
                i += 1;
                origin_lat_nano = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "--origin-lon" => {
                i += 1;
                origin_lon_nano = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "--output" | "-o" => {
                i += 1;
                output_path = args.get(i).cloned();
            }
            other => {
                eprintln!("未知参数: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let pbf_data = match std::fs::read(input_path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("读取 {input_path} 失败: {e}");
            return ExitCode::FAILURE;
        }
    };

    match net_import::import_pbf(&pbf_data, origin_lat_nano, origin_lon_nano) {
        Ok((network, meta)) => {
            println!("导入完成：{} 节点，{} 边", network.nodes.len(), network.edges.len());
            println!("元数据：input_hash={} version={} origin=({},{})", 
                meta.input_sha256, meta.converter_version, meta.origin_lat_nano, meta.origin_lon_nano);
            println!("bbox=({},{})-({},{})",
                meta.bbox_min_lat_nano, meta.bbox_min_lon_nano,
                meta.bbox_max_lat_nano, meta.bbox_max_lon_nano);

            if let Some(out) = output_path {
                let output = format!("{:#?}", network);
                if let Err(e) = std::fs::write(&out, output) {
                    eprintln!("写入 {out} 失败: {e}");
                    return ExitCode::FAILURE;
                }
                println!("输出已写入 {out}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("导入失败: {e}");
            ExitCode::FAILURE
        }
    }
}
