//! 带 cookie 去清盾：用一个陈旧/伪造的 `cf_clearance` 让服务器重新挑战，再把它清掉。
//!
//! cargo run --release --example clear_with_cookies -- \
//!   --profile profiles/chrome-148-real2.json \
//!   --url 'https://authenticator.cursor.sh/sign-up' \
//!   --cookies 'cf_clearance=deadbeef' [--proxy socks5h://u:p@h:p]
//!
//! 成功时打印 `cf_clearance=<value>`，并列出清除后会话里的 cookie 名。

use anyhow::{Context, Result};
use cfsolve::{Browser, Options, Url};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let profile =
        arg(&args, "--profile").unwrap_or_else(|| "profiles/chrome-148-real2.json".into());
    let url: Url = arg(&args, "--url").context("missing --url")?.parse()?;
    let cookies: Vec<(String, String)> = arg(&args, "--cookies")
        .unwrap_or_default()
        .split(';')
        .filter_map(|pair| {
            let split = pair.find('=')?;
            let name = pair[..split].trim();
            let value = pair[split + 1..].trim();
            (!name.is_empty()).then(|| (name.to_owned(), value.to_owned()))
        })
        .collect();

    let browser = Browser::read(&profile)?;
    let mut options = Options::default();
    if let Some(proxy) = arg(&args, "--proxy") {
        options.proxy = Some(proxy);
    }

    eprintln!("seeding {} cookies", cookies.len());
    let (clearance, remaining) = browser.clear_with_cookies(&url, &cookies, &options).await?;
    println!("cf_clearance={}", clearance.clearance);
    let names: Vec<&str> = remaining.iter().map(|(name, _)| name.as_str()).collect();
    eprintln!("cookies after clearing: {}", names.join(", "));
    Ok(())
}
