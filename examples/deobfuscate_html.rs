//! Deobfuscate a captured iframe document's inline script for offline disassembly.
//! Usage: deobfuscate_html <original.html> <out.js>

use anyhow::{Context, Result};
use std::{env, fs};

fn main() -> Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [input, output] = arguments.as_slice() else {
        anyhow::bail!("supply the iframe HTML and an output path");
    };
    let html = fs::read_to_string(input).with_context(|| format!("reading {input}"))?;
    let javascript = cfsolve::challenge::inline_javascript(&html)?;
    let deobfuscated = cfsolve::deobfuscate(javascript)?;
    fs::write(output, &deobfuscated.text).with_context(|| format!("writing {output}"))?;
    eprintln!("wrote {} bytes", deobfuscated.text.len());
    Ok(())
}
