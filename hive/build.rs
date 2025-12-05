//! Build script for protobuf generation
//!
//! Generates Rust code from the shared protobuf definitions.

use std::io::Result;

fn main() -> Result<()> {
    // Compile protobuf definitions
    prost_build::Config::new()
        .out_dir("src/proto")
        .compile_protos(&["../schemas/proto/messages.proto"], &["../schemas/proto"])?;

    // Tell Cargo to rerun this if protos change
    println!("cargo:rerun-if-changed=../schemas/proto/messages.proto");

    Ok(())
}

