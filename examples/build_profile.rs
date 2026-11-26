//! Store a real browser's probe answers for a device profile.
//! Usage: build_profile <capture.json> [cssom.json] > answers.json
//!
//! The capture is a session's `capture.json` from the capture proxy, or what
//! `scripts/cdp_capture.mjs` writes: the iframe's HTML, its POSTs with their
//! responses, and the plaintext payloads. Each probe's record from the second
//! payload is stored under the reference build's names; see
//! `cfsolve::stage2::replay`. An adjacent `iframe.deobfuscated.js` (from
//! `capture_session`) is used instead of deobfuscating the capture's script.

use std::path::Path;
use std::{env, fs};

use anyhow::{Context, Result};
use cfsolve::capture::CapturedSession;
use cfsolve::stage2::replay::Answers;

fn main() -> Result<()> {
    let mut arguments = env::args().skip(1);
    let path = arguments.next().context("supply a capture JSON file")?;
    let capture = CapturedSession::read(Path::new(&path))?;
    let source = capture.source_beside(Path::new(&path))?;
    let program = capture.program()?;
    // CFSOLVE_PAYLOAD=page 用最后一条 payload 构 challenge-page-answers，默认用探针 payload
    let payload = if env::var("CFSOLVE_PAYLOAD").as_deref() == Ok("page") {
        capture.last_payload().context("the capture has no page payload")?
    } else {
        capture.probe_payload()?
    };
    let mut answers = Answers::capture(&source, &program, payload)?;
    if let Some(path) = arguments.next() {
        answers.measure_stylesheets(
            &source,
            &program,
            capture.iframe_html(),
            serde_json::from_str(&fs::read_to_string(path)?)?,
        )?;
    }
    println!("{}", serde_json::to_string_pretty(&answers)?);
    Ok(())
}

