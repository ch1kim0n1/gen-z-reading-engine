//! Compile the included SDK example without installing external tools.
use std::io::Write;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wasm = wat::parse_str(include_str!("../../../examples/plugins/uppercase.wat"))?;
    std::fs::File::create_new("uppercase.wasm")?.write_all(&wasm)?;
    Ok(())
}
