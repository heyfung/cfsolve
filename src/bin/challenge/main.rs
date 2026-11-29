//! Runs a [`cfsolve::Browser`] session from a page or iframe URL. Builds the first payload and,
//! with `--solve`, answers the probe and checkbox programs.

mod cli;
mod io;

use std::sync::Arc;
use std::{env, fs};

use anyhow::{Context, Result};
use cfsolve::{Browser, Options, Outcome};
use tokio::runtime::Builder;

use crate::cli::Entry;
use crate::io::Artifacts;

#[cfg(all(target_os = "linux", feature = "perf-alloc"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<()> {
    let Some(arguments) = cli::parse(env::args_os().skip(1))? else {
        println!("{}", cli::USAGE);
        return Ok(());
    };
    // Load the browser before any network access.
    let browser = Browser::read(&arguments.fingerprint)?;
    let trusted_root = arguments
        .trust_ca
        .map(|path| fs::read(&path).with_context(|| format!("reading {}", path.display())))
        .transpose()?;
    let artifacts = Artifacts::try_new(arguments.directory)?;
    let options = Options {
        proxy: arguments.proxy,
        trusted_root,
        sink: Some(Arc::new(artifacts)),
    };
    // A CLI handles one solve. Large server core counts must not create dozens
    // of idle scheduler threads in every concurrently launched child process.
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    runtime.block_on(async {
        match arguments.entry {
            Entry::Iframe(iframe) => browser.prepare(iframe, &options).await,
            Entry::Page { url, widget } => {
                browser
                    .send_first_payload(&url, widget.as_ref(), &options)
                    .await
            }
            Entry::Solve(url) => {
                match browser.solve(&url, &options).await? {
                    Outcome::Token(token) => println!("{token}"),
                    Outcome::Cleared(cleared) => println!("cf_clearance={}", cleared.clearance),
                }
                Ok(())
            }
            Entry::Turnstile(turnstile) => {
                println!("{}", browser.solve_turnstile(turnstile, &options).await?);
                Ok(())
            }
        }
    })?;
    Ok(())
}
