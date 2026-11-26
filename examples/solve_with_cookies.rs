//! 用调用方的会话 cookie 铸 Turnstile token（在「我们的会话」里解 widget）。
//!
//! cargo run --release --example solve_with_cookies -- \
//!   --profile profiles/safari-26-ios.json \
//!   --url 'https://authenticator.cursor.sh/sign-up?...' \
//!   --sitekey 0x4AAAAAAAMNIvC45A4Wjjln \
//!   --cookies 'a=b; c=d' [--proxy socks5://u:p@h:p] [--html-file page.html]
//!
//! 输出一行 TOKEN。

use anyhow::{Context, Result};
use cfsolve::{Browser, Options, PageSource, Turnstile, Url, Widget};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let profile = arg(&args, "--profile").unwrap_or_else(|| "profiles/safari-26-ios.json".into());
    let url: Url = arg(&args, "--url").context("missing --url")?.parse()?;
    let sitekey = arg(&args, "--sitekey").context("missing --sitekey")?;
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

    let browser = Browser::read(&profile)?;
    let mut options = Options::default();
    if let Some(proxy) = arg(&args, "--proxy") {
        options.proxy = Some(proxy);
    }

    let widget = Widget {
        sitekey,
        action: arg(&args, "--action"),
        cdata: arg(&args, "--cdata"),
    };
    let page = match arg(&args, "--html-file") {
        Some(path) => PageSource::Html {
            html: std::fs::read_to_string(&path).context("read --html-file")?,
            referrer_policy: None,
        },
        None => PageSource::Blank,
    };

    eprintln!("seeding {} cookies", cookies.len());
    let token = browser
        .solve_turnstile_with_cookies(Turnstile { url, page, widget: Some(widget) }, &cookies, &options)
        .await?;
    println!("TOKEN {token}");
    Ok(())
}
