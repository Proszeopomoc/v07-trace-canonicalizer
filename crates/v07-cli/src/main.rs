#![forbid(unsafe_code)]

use std::env;
use std::process::ExitCode;

fn print_usage() {
    println!("v07trace Rust port scaffold");
    println!("usage: v07trace <version|selftest>");
    println!("analyze/cluster/pack are unavailable until compatibility gates pass");
}

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("version") => {
            println!("v07trace-rust 0.2.0");
            println!("PORT_STATUS={}", v07_core::status());
            println!("PYTHON_REFERENCE_TAG={}", v07_core::PYTHON_REFERENCE_TAG);
            ExitCode::SUCCESS
        }
        Some("selftest") => {
            println!("PORT_STATUS={}", v07_core::status());
            println!("ANALYSIS_SCHEMA={}", v07_core::ANALYSIS_SCHEMA);
            println!("CONTAINER_SCHEMA={}", v07_core::CONTAINER_SCHEMA);
            println!("FINAL_MARKER=PASS_V07_RUST_SCAFFOLD_SELFTEST");
            ExitCode::SUCCESS
        }
        _ => {
            print_usage();
            ExitCode::from(2)
        }
    }
}
