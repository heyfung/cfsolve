//! 先过挑战、再在同一会话里解 widget，输出配套的 cf_clearance 与 token。
//!
//! 模式一（导航）：solve_after_clear —— 同一 BrowserClient 先 clear 再 solve
//! cargo run --release --example solve_cleared -- \
//!   --profile profiles/safari-26-ios.json \
//!   --url 'https://authenticator.cursor.sh/sign-up/password?...' \
//!   --sitekey 0x4AAAAAAAMNIvC45A4Wjjln [--proxy socks5://u:p@h:p]
//!
//! 模式二（喂 HTML）：给了 --html-file 就直接在该页面 HTML 上解 widget，不导航
//!
//! 输出：
//!   CLEARANCE <cf_clearance 值或空>
//!   TOKEN <token>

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

    let widget = Widget {
        sitekey,
        action: arg(&args, "--action"),
        cdata: arg(&args, "--cdata"),
    };

    let (clearance, token) = if let Some(path) = arg(&args, "--html-file") {
        let html = std::fs::read_to_string(&path).context("read --html-file")?;
        let turnstile = Turnstile {
            url: url.clone(),
            page: PageSource::Html {
                html,
                referrer_policy: None,
            },
            widget: Some(widget),
        };
        (None, browser.solve_turnstile(turnstile, &options).await?)
    } else {
        let (cl, tk, cookies) = browser
            .solve_after_clear_cookies(&url, Some(widget), &options)
            .await?;
        for (name, value) in &cookies {
            println!("COOKIE {}={}", name, value);
        }
        (cl, tk)
    };

    match clearance {
        Some(c) => {
            println!("CLEARANCE {}", c.clearance);
            // 挑战通过后 CF/AuthKit 还会种 cf_chl_rc_*、__wuid 等，全部导出让调用方注入
            for cookie in &c.cookies {
                println!("COOKIE {}={}", cookie.name(), cookie.value());
            }
        }
        None => println!("CLEARANCE "),
    }
    println!("TOKEN {token}");
    Ok(())
}
