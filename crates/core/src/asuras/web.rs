//! Read-only HTTPS fetches for exact user-approved URLs. Redirects, proxies,
//! credentials, private addresses and DNS rebinding are deliberately excluded.
use anyhow::{ensure, Context, Result};
use futures_util::StreamExt;
use reqwest::Url;
use std::net::{IpAddr, SocketAddr};
pub fn url(raw: &str) -> Result<Url> {
    ensure!(raw.len() <= 2048, "URL too long");
    let mut u = Url::parse(raw)?;
    ensure!(
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port_or_known_default() == Some(443),
        "Only credential-free HTTPS on port 443 is allowed"
    );
    let host = u.host_str().context("Missing hostname")?;
    ensure!(
        host.parse::<IpAddr>().is_err()
            && !host.contains(['[', ']', ':'])
            && host.contains('.')
            && !host.ends_with(".localhost")
            && !host.ends_with(".local")
            && !host.ends_with('.'),
        "Use a public DNS hostname"
    );
    u.set_fragment(None);
    Ok(u)
}
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && (b == 168 || b == 0 || (b == 88 && c == 99)))
                || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            (s[0] & 0xe000) == 0x2000
                && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
                && s[0] != 0x2002
                && !(s[0] == 0x3fff && s[1] < 0x1000)
        }
    }
}
pub async fn fetch(raw: &str) -> Result<(String, String)> {
    let u = url(raw)?;
    let host = u.host_str().context("Missing host")?;
    let mut addresses: Vec<SocketAddr> = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        tokio::net::lookup_host((host, 443)),
    )
    .await
    .context("DNS timeout")??
    .collect();
    addresses.sort();
    addresses.dedup();
    ensure!(
        !addresses.is_empty() && addresses.len() <= 32 && addresses.iter().all(|a| public(a.ip())),
        "Non-public DNS address blocked"
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(host, &addresses)
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let response = client
        .get(u.clone())
        .header("Accept", "text/plain, text/html, application/json")
        .send()
        .await?;
    ensure!(
        response.status().is_success(),
        "HTTP status {}; redirects are not followed",
        response.status()
    );
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    ensure!(
        content_type.starts_with("text/") || content_type.starts_with("application/json"),
        "Unsupported response type"
    );
    ensure!(
        response.content_length().unwrap_or(0) <= 262144,
        "Response too large"
    );
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        ensure!(bytes.len() + chunk.len() <= 262144, "Response too large");
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let text = if content_type.starts_with("text/html") {
        let mut out = String::new();
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => {
                    tag = true;
                    out.push(' ')
                }
                '>' => tag = false,
                _ if !tag => out.push(ch),
                _ => (),
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        text
    };
    Ok((u.to_string(), text.chars().take(16000).collect()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unsafe() {
        for u in [
            "http://example.com",
            "https://user@example.com",
            "https://127.0.0.1",
            "https://[::1]",
            "https://host.local",
            "https://example.com:8080",
        ] {
            assert!(url(u).is_err(), "{u}")
        }
        for ip in [
            "127.0.0.1",
            "10.1.1.1",
            "169.254.169.254",
            "::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
            "192.168.1.1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}")
        }
        assert!(public("8.8.8.8".parse().unwrap()));
    }
}
