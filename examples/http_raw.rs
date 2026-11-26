//! 用设备自身的 TLS/H2 指纹发一个请求（GET/POST 任意），打印状态/Location/Set-Cookie。
//! 目的：让整个注册流程都跑在签发 cf_clearance 的那个客户端上。
//!
//! cargo run --release --example http_raw -- --profile p.json --url URL [--method POST]
//!   [--cookies 'a=b; c=d'] [--headers h.json] [--body-file f] [--proxy socks5://...] [--out resp.txt]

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
    let method = arg(&args, "--method").unwrap_or_else(|| "GET".into());
    let body = arg(&args, "--body-file")
        .map(|p| fs::read(p))
        .transpose()?;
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
    let (status, location, set_cookies, text) = client
        .request_raw(&method, &url, &cookies, &headers, body)
        .await?;
    if let Some(path) = arg(&args, "--out") {
        fs::write(&path, text.as_bytes())?;
    }
    println!("STATUS {status}");
    println!("LOCATION {location}");
    for c in &set_cookies {
        println!("SET-COOKIE {c}");
    }
    println!("LEN {}", text.len());
    Ok(())
}
