//! Offline single-process profiling and deterministic output checks.
//! profile_vm <script.js> <program.base64|@manifest.json> <mode> <repeats> [output]
use std::{env, fs, time::Instant};

use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cfsolve::{script::Source, stage2::analysis};
use sha2::{Digest, Sha256};

#[cfg(all(target_os = "linux", feature = "perf-alloc"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    ensure!(
        (4..=5).contains(&args.len()),
        "profile_vm <script> <program> <analyze|listing> <repeats> [output]"
    );
    let text = fs::read_to_string(&args[0])?;
    let paths: Vec<String> = if let Some(path) = args[1].strip_prefix('@') {
        serde_json::from_str(&fs::read_to_string(path)?)?
    } else if args[2] == "deobfuscate" {
        Vec::new()
    } else {
        vec![args[1].clone()]
    };
    let programs = paths
        .iter()
        .map(|path| {
            let encoded = fs::read_to_string(path)?;
            STANDARD.decode(encoded.trim()).context("decoding program")
        })
        .collect::<Result<Vec<_>>>()?;
    let repeats: usize = args[3].parse()?;
    ensure!(repeats > 0, "repeats must be positive");
    let start = Instant::now();
    let source = if args[2] == "deobfuscate" {
        None
    } else {
        Some(Source::try_new(&text)?)
    };
    let source_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut elapsed_ms = Vec::new();
    let mut expected = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let (duration, artifact) = match args[2].as_str() {
            "analyze" => {
                ensure!(programs.len() == 1, "analyze needs one probe program");
                let result = analysis::analyze(source.as_ref().unwrap(), &programs[0])?;
                let duration = start.elapsed();
                (duration, serde_json::to_vec(&result.artifact())?)
            }
            "listing" | "listing-reuse" => {
                let source = source.as_ref().unwrap();
                let result = if args[2] == "listing-reuse" {
                    let machine = source.machine()?;
                    programs
                        .iter()
                        .map(|program| machine.disassemble(program))
                        .collect::<Result<Vec<_>>>()?
                } else {
                    programs
                        .iter()
                        .map(|program| source.disassemble(program))
                        .collect::<Result<Vec<_>>>()?
                };
                let duration = start.elapsed();
                (duration, format!("{result:?}").into_bytes())
            }
            "deobfuscate" => {
                let result = cfsolve::deobfuscate(text.clone())?;
                let duration = start.elapsed();
                (
                    duration,
                    format!("{:?}\n{}", result.unconverged, result.text).into_bytes(),
                )
            }
            _ => anyhow::bail!("mode must be analyze, listing, listing-reuse or deobfuscate"),
        };
        elapsed_ms.push(duration.as_secs_f64() * 1000.0);
        let digest = format!("{:x}", Sha256::digest(&artifact));
        if let Some(expected) = &expected {
            ensure!(expected == &digest, "output changed between repeats");
        } else {
            if let Some(output) = args.get(4) {
                fs::write(output, &artifact)?;
            }
            expected = Some(digest);
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "mode": args[2], "source_ms": source_ms, "elapsed_ms": elapsed_ms,
            "program_sha256": programs.iter().map(|p| format!("{:x}", Sha256::digest(p))).collect::<Vec<_>>(),
            "artifact_sha256": expected,
        })
    );
    Ok(())
}
