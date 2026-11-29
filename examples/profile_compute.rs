//! Replays the core computation from one saved session, with no HTTP requests.
//! profile_compute <artifact-directory> <repeats>
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cfsolve::{
    Url,
    challenge::program::PreparedSession,
    script::Source,
    stage2::{analysis, call_stack},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, time::Instant};

#[cfg(all(target_os = "linux", feature = "perf-alloc"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(unix)]
fn cpu_ms() -> Option<f64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // SAFETY: getrusage writes one initialized rusage on success.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
        return None;
    }
    let usage = unsafe { usage.assume_init() };
    Some(
        (usage.ru_utime.tv_sec + usage.ru_stime.tv_sec) as f64 * 1000.0
            + (usage.ru_utime.tv_usec + usage.ru_stime.tv_usec) as f64 / 1000.0,
    )
}
#[cfg(not(unix))]
fn cpu_ms() -> Option<f64> {
    None
}

#[derive(Serialize)]
struct Timing {
    name: &'static str,
    wall_ms: f64,
    cpu_ms: Option<f64>,
}
fn measure<T>(
    timings: &mut Vec<Timing>,
    name: &'static str,
    work: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let start = Instant::now();
    let cpu = cpu_ms();
    let value = work()?;
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let used = cpu.zip(cpu_ms()).map(|(a, b)| b - a);
    timings.push(Timing {
        name,
        wall_ms: elapsed,
        cpu_ms: used,
    });
    Ok(value)
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    ensure!(
        args.len() == 2,
        "profile_compute <artifact-directory> <repeats>"
    );
    let root = Path::new(&args[0]);
    let repeats: usize = args[1].parse()?;
    ensure!(repeats > 0, "repeats must be positive");
    let raw = fs::read_to_string(root.join("iframe.js"))?;
    let url = Url::parse(fs::read_to_string(root.join("iframe-url.txt"))?.trim())?;
    let programs = [
        "response.decoded.txt",
        "second-response.decoded.txt",
        "third-response.decoded.txt",
    ]
    .iter()
    .map(|name| {
        let text = fs::read_to_string(root.join(name))?;
        STANDARD
            .decode(text.trim())
            .context("decoding captured bytecode")
    })
    .collect::<Result<Vec<_>>>()?;
    let mut rows = Vec::new();
    let mut expected = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let cpu = cpu_ms();
        let mut timings = Vec::new();
        let (deobfuscated, cases) = measure(&mut timings, "deobfuscate_with_cases", || {
            call_stack::deobfuscate_with_cases(raw.clone())
        })?;
        let source = measure(&mut timings, "parse_vm_source", || {
            Source::try_new(&deobfuscated.text)
        })?;
        let prepared = measure(&mut timings, "prepare_initial_program", || {
            PreparedSession::try_new(&source, &url)
        })?;
        let mapping = measure(&mut timings, "recover_mapping", || prepared.mapping())?;
        let state = measure(&mut timings, "recover_state", || prepared.state())?;
        let analyzed = measure(&mut timings, "first_response_analysis", || {
            analysis::analyze(&source, &programs[0])
        })?;
        let second = measure(&mut timings, "second_response_vm", || {
            source.disassemble(&programs[1])
        })?;
        let third = measure(&mut timings, "third_response_vm", || {
            source.disassemble(&programs[2])
        })?;
        std::hint::black_box((&cases, &mapping, &state));
        let wall = start.elapsed().as_secs_f64() * 1000.0;
        let used = cpu.zip(cpu_ms()).map(|(a, b)| b - a);
        // Output checking and its serialization are deliberately outside computation timing.
        let mut digest = Sha256::new();
        digest.update(deobfuscated.text.as_bytes());
        digest.update(format!("{:?}", deobfuscated.unconverged).as_bytes());
        digest.update(serde_json::to_vec(&prepared.program().encoder_json())?);
        digest.update(serde_json::to_vec(&analyzed.artifact())?);
        digest.update(format!("{second:?}{third:?}").as_bytes());
        let hash = format!("{:x}", digest.finalize());
        if let Some(old) = &expected {
            ensure!(old == &hash, "core output changed between repeats");
        } else {
            expected = Some(hash);
        }
        rows.push(serde_json::json!({"wall_ms":wall,"cpu_ms":used,"stages":timings}));
    }
    println!(
        "{}",
        serde_json::json!({"runs":rows,"artifact_sha256":expected,
        "scope":"Core replay: JS deobfuscation, initial VM preparation and three response programs. Input file/base64 loading, HTTP/TLS, probe networking, scheduled waits, proof search, final payload encoding and diagnostic hashing are excluded."})
    );
    Ok(())
}
