//! Post a prepared request through the device's own transport, so the TLS/HTTP2 fingerprint and
//! client hints match the ones the Turnstile token was minted with.
//!
//! cargo run --release --example post_action -- \
//!   --profile profiles/chrome-148-real.json \
//!   --url 'https://authenticator.cursor.sh/sign-up/password?...' \
//!   --cookies 'a=b; c=d' \
//!   --headers headers.json \
//!   --body-file body.bin [--proxy socks5://u:p@h:p] [--out response.txt]

use anyhow::{Context, Result};
use cfsolve::{Browser, Options, Url};
use std::fs;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let profile = arg(&args, "--profile").context("missing --profile")?;
    let url: Url = arg(&args, "--url").context("missing --url")?.parse()?;
    let body = fs::read(arg(&args, "--body-file").context("missing --body-file")?)?;
    let cookies: Vec<(String, String)> = arg(&args, "--cookies")
        .unwrap_or_default()
        .split(';')
        .filter_map(|kv| {
            let i = kv.find('=')?;
            let name = kv[..i].trim().to_string();
            let value = kv[i + 1..].trim().to_string();
            if name.is_empty() { None } else { Some((name, value)) }
        })
        .collect();
    let headers: Vec<(String, String)> = match arg(&args, "--headers") {
        Some(path) => serde_json::from_str(&fs::read_to_string(path)?)?,
        None => Vec::new(),
    };

    let mut options = Options::default();
    if let Some(proxy) = arg(&args, "--proxy") {
        options.proxy = Some(proxy);
    }
    let browser = Browser::read(&profile)?;
    let client = browser.client_for(&options)?;
    let (status, location, text) = client
        .post_raw(&url, &cookies, &headers, body)
        .await?;
    if let Some(path) = arg(&args, "--out") {
        fs::write(&path, text.as_bytes())?;
    }
    println!("STATUS {status}");
    println!("LOCATION {location}");
    println!("LEN {}", text.len());
    Ok(())
}


