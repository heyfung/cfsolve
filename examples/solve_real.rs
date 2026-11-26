//! 先过挑战、再在同一会话里导航真页面解 widget（widget 报告站点自己的 DOM）。
//!
//! cargo run --release --example solve_real -- \
//!   --profile profiles/safari-26-ios.json \
//!   --url 'https://authenticator.cursor.sh/sign-up' \
//!   --sitekey 0x4AAAAAAAMNIvC45A4Wjjln [--proxy socks5://u:p@h:p] [--out DIR]
//!
//! 输出：
//!   CLEARANCE <cf_clearance 值或空>
//!   TOKEN <token>

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use cfsolve::{Browser, Options, PageSource, Sink, Turnstile, Url, Widget};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// Writes every session artifact under one directory and echoes progress.
struct DirSink {
    root: PathBuf,
}

impl Sink for DirSink {
    fn artifact(&self, name: &str, contents: &[u8]) -> Result<()> {
        let path = self.root.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, contents)
            .with_context(|| format!("writing {}", path.display()))
    }

    fn progress(&self, message: &str) {
        eprintln!("{message}");
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let profile = arg(&args, "--profile").unwrap_or_else(|| "profiles/safari-26-ios.json".into());
    let url: Url = arg(&args, "--url")
        .context("missing --url")?
        .parse()
        .context("bad --url")?;
    let sitekey = arg(&args, "--sitekey").context("missing --sitekey")?;

    let browser = Browser::read(&profile)?;
    let mut options = Options::default();
    if let Some(proxy) = arg(&args, "--proxy") {
        options.proxy = Some(proxy);
    }
    if let Some(out) = arg(&args, "--out") {
        options.sink = Some(Arc::new(DirSink {
            root: PathBuf::from(out),
        }));
    }

    let widget = Widget {
        sitekey,
        action: arg(&args, "--action"),
        cdata: arg(&args, "--cdata"),
    };

    // With `--html-file`, solve the requested widget inside that page's own HTML, so the widget
    // reports the site's real page instead of a blank stand-in.
    if let Some(path) = arg(&args, "--html-file") {
        let html = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {path}"))?;
        let turnstile = Turnstile {
            url: url.clone(),
            page: PageSource::Html {
                html,
                referrer_policy: None,
            },
            widget: Some(widget),
        };
        let token = browser.solve_turnstile(turnstile, &options).await?;
        println!("CLEARANCE ");
        println!("TOKEN {token}");
        return Ok(());
    }

    let (clearance, token, cookies) = browser
        .solve_after_clear_real_page(&url, Some(widget), &options)
        .await?;

    match clearance {
        Some(c) => println!("CLEARANCE {}", c.clearance),
        None => println!("CLEARANCE "),
    }
    for (name, value) in &cookies {
        println!("COOKIE {}={}", name, value);
    }
    println!("TOKEN {token}");
    Ok(())
}
