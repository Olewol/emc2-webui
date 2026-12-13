use std::{
    fs,
    io::{Read, Write},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use hickory_resolver::{TokioResolver, proto::rr::RData};
use laravel::{
    container::Inject,
    http::{IntoResponse, Response, StatusCode},
    routing::{Params, Router},
};
use regex::Regex;
use reqwest::{Client, Url};
use serde_json::{Value, json};
use tokio::sync::{Mutex, OnceCell, Semaphore};

use crate::{
    http::handlers::{error, json_body, unreadable_store},
    outbox::Dispatch,
    store::Store,
};

const LIMIT: usize = 512 * 1024;
const DEADLINE: Duration = Duration::from_secs(8);
const FRESH: Duration = Duration::from_secs(3 * 86400);

pub struct Logos {
    workers: Semaphore,
    scan: Mutex<()>,
    resolver: OnceCell<TokioResolver>,
    registry: Mutex<Option<(std::time::Instant, Option<std::sync::Arc<Vec<Value>>>)>>,
}

impl Default for Logos {
    fn default() -> Self {
        Self {
            workers: Semaphore::new(4),
            scan: Mutex::new(()),
            resolver: OnceCell::new(),
            registry: Mutex::new(None),
        }
    }
}

type Image = (Vec<u8>, String);

pub fn routes(router: &mut Router) {
    router.get("/api/logo/{domain}", logo);
    router.post("/api/logos/sync", sync);
}

pub fn domain(value: &str) -> Option<String> {
    static HOST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)*\.[a-z]{2,}$",
        )
        .unwrap()
    });
    let host = value.rsplit('@').next()?.trim().to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.len() > 253
        || !HOST.is_match(host)
        || host.starts_with("gmx.")
        || matches!(
            host,
            "gmail.com"
                | "googlemail.com"
                | "outlook.com"
                | "hotmail.com"
                | "live.com"
                | "msn.com"
                | "yahoo.com"
                | "ymail.com"
                | "icloud.com"
                | "me.com"
                | "mac.com"
                | "aol.com"
                | "proton.me"
                | "protonmail.com"
                | "mail.com"
                | "zoho.com"
                | "fastmail.com"
                | "hey.com"
                | "yandex.com"
                | "qq.com"
                | "163.com"
                | "126.com"
        )
    {
        return None;
    }
    Some(host.to_owned())
}

fn base(host: &str) -> &str {
    let mut dots = host.rmatch_indices('.');
    dots.next();
    let Some((second, _)) = dots.next() else {
        return host;
    };
    if matches!(
        &host[second + 1..],
        "ac.uk"
            | "co.id"
            | "co.il"
            | "co.in"
            | "co.jp"
            | "co.ke"
            | "co.kr"
            | "co.nz"
            | "co.th"
            | "co.uk"
            | "co.za"
            | "com.ar"
            | "com.au"
            | "com.br"
            | "com.cn"
            | "com.hk"
            | "com.mx"
            | "com.my"
            | "com.ng"
            | "com.ph"
            | "com.pl"
            | "com.sg"
            | "com.tr"
            | "com.tw"
            | "com.ua"
            | "com.vn"
            | "gov.uk"
            | "ne.jp"
            | "net.au"
            | "org.au"
            | "org.uk"
            | "or.jp"
    ) {
        return dots.next().map_or(host, |(third, _)| &host[third + 1..]);
    }
    &host[second + 1..]
}

pub(crate) fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            a > 0
                && a < 224
                && !matches!(a, 10 | 127)
                && !(a == 100 && (64..=127).contains(&b)
                    || a == 169 && b == 254
                    || a == 172 && (16..=31).contains(&b)
                    || a == 192 && (matches!(b, 168 | 0 | 2) || b == 88 && c == 99)
                    || a == 198 && (matches!(b, 18 | 19) || b == 51 && c == 100)
                    || a == 203 && b == 0 && c == 113)
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (0x2000..0x4000).contains(&a)
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
                && a != 0x2002
                && !(a == 0x3fff && b <= 0xfff)
        }
    }
}

fn bimi_url(record: &str) -> Option<Url> {
    let mut parts = record.split(';');
    let (key, value) = parts.next()?.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("v") || !value.trim().eq_ignore_ascii_case("bimi1") {
        return None;
    }
    let (_, location) = parts
        .filter_map(|part| part.split_once('='))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case("l"))?;
    let location = location.trim();
    if location.len() > 2048
        || location
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let url = Url::parse(location).ok()?;
    if url.as_str().len() > 2048
        || url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    match url.host()? {
        url::Host::Domain(host)
            if host.contains('.')
                && !host.ends_with('.')
                && !matches!(
                    host.rsplit('.').next()?,
                    "localhost"
                        | "local"
                        | "internal"
                        | "home"
                        | "lan"
                        | "test"
                        | "invalid"
                        | "example"
                        | "onion"
                ) => {}
        url::Host::Ipv4(ip) if public(ip.into()) => {}
        url::Host::Ipv6(ip) if public(ip.into()) => {}
        _ => return None,
    }
    Some(url)
}

fn client() -> reqwest::ClientBuilder {
    Client::builder()
        .https_only(true)
        .no_proxy()
        .timeout(DEADLINE)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
}

async fn bytes(mut response: reqwest::Response, limit: usize) -> Option<Vec<u8>> {
    if !response.status().is_success() {
        return None;
    }
    let mut result = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > limit - result.len() {
            return None;
        }
        result.extend_from_slice(&chunk);
    }
    (!result.is_empty()).then_some(result)
}

fn svg(body: &[u8]) -> bool {
    let prefix = String::from_utf8_lossy(&body[..body.len().min(256)])
        .trim_start()
        .to_ascii_lowercase();
    ["<svg", "<?xml", "<!doctype svg"]
        .iter()
        .any(|start| prefix.starts_with(start))
}

async fn bimi(logos: &Logos, host: &str) -> anyhow::Result<Option<Image>> {
    let dns = logos
        .resolver
        .get_or_try_init(|| async { TokioResolver::builder_tokio()?.build() })
        .await?;
    let mut candidates = vec![host];
    if base(host) != host {
        candidates.push(base(host));
    }
    let mut failure = None;
    for candidate in candidates {
        let answer = match dns.txt_lookup(format!("default._bimi.{candidate}.")).await {
            Ok(answer) => answer,
            Err(error) if error.is_no_records_found() || error.is_nx_domain() => continue,
            Err(error) => {
                failure = Some(error);
                continue;
            }
        };
        for record in answer.answers() {
            let RData::TXT(txt) = &record.data else {
                continue;
            };
            let text: Vec<u8> = txt
                .txt_data
                .iter()
                .flat_map(|part| part.iter().copied())
                .collect();
            let Some(url) = std::str::from_utf8(&text).ok().and_then(bimi_url) else {
                continue;
            };
            let target = url.host_str().unwrap().trim_matches(['[', ']']);
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((target, 443))
                .await?
                .take(33)
                .collect();
            if addresses.is_empty()
                || addresses.len() > 32
                || addresses.iter().any(|address| !public(address.ip()))
            {
                return Ok(None);
            }
            let transport = client().resolve_to_addrs(target, &addresses).build()?;
            let response = transport
                .get(url)
                .header("accept", "image/svg+xml")
                .header("user-agent", "Mozilla/5.0")
                .send()
                .await?;
            if response.status() != reqwest::StatusCode::OK
                || response.headers().contains_key("content-encoding")
                || !response
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| {
                        v.split(';')
                            .next()
                            .unwrap_or_default()
                            .trim()
                            .eq_ignore_ascii_case("image/svg+xml")
                    })
            {
                return Ok(None);
            }
            return Ok(bytes(response, 128 * 1024)
                .await
                .filter(|body| svg(body))
                .map(|body| (body, "image/svg+xml".into())));
        }
    }
    failure.map_or(Ok(None), |error| Err(error.into()))
}

fn read(path: &Path, max: usize) -> Option<(Vec<u8>, bool)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max as u64 {
        return None;
    }
    let mut body = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(max as u64 + 1)
        .read_to_end(&mut body)
        .ok()?;
    (body.len() <= max).then(|| {
        (
            body,
            meta.modified()
                .ok()
                .and_then(|stamp| stamp.elapsed().ok())
                .is_some_and(|ago| ago < FRESH),
        )
    })
}

fn write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&temp)?;
        file.write_all(body)?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn trim(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut kept = Vec::new();
    let mut bytes = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("svg" | "json")
        ) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        bytes += meta.len();
        kept.push((meta.modified().ok(), meta.len(), path));
        kept.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        while kept.len() > 256 || bytes > 16 * 1024 * 1024 {
            let (_, size, path) = kept.pop().unwrap();
            bytes -= size;
            let _ = fs::remove_file(path);
        }
    }
}

fn entries(value: &Value) -> Option<Vec<Value>> {
    value["icons"]
        .as_array()
        .filter(|icons| icons.len() <= 20000)
        .cloned()
}

async fn registry(
    logos: &Logos,
    root: &Path,
    client: &Client,
) -> Option<std::sync::Arc<Vec<Value>>> {
    let mut registry = logos.registry.lock().await;
    if let Some((until, value)) = &*registry
        && *until > std::time::Instant::now()
    {
        return value.clone();
    }
    let path = root.join("logo-registry.json");
    let cached = read(&path, 9 * 1024 * 1024).and_then(|(body, _)| {
        let value = serde_json::from_slice::<Value>(&body).ok()?;
        let age = crate::store::now_millis()
            .ok()?
            .saturating_sub(value["fetchedAt"].as_u64()?);
        Some((entries(&value)?, age < FRESH.as_millis() as u64))
    });
    let value = match cached {
        Some((value, true)) => Some(value),
        cached => {
            let fresh = async {
                let response = client
                    .get("https://thesvg.org/api/registry.json")
                    .send()
                    .await
                    .ok()?;
                let body = bytes(response, 8 * 1024 * 1024).await?;
                let value = serde_json::from_slice::<Value>(&body).ok()?;
                let icons = entries(&value)?;
                let pending = json!({"fetchedAt":crate::store::now_millis().ok()?,"icons":&icons});
                let _ = write(&path, pending.to_string().as_bytes());
                Some(icons)
            }
            .await;
            fresh.or_else(|| cached.map(|(value, _)| value))
        }
    }
    .map(std::sync::Arc::new);
    let retry = if value.is_some() {
        FRESH
    } else {
        Duration::from_secs(300)
    };
    *registry = Some((std::time::Instant::now() + retry, value.clone()));
    value
}

fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn icon_location(icons: &[Value], host: &str) -> Option<String> {
    let label = key(base(host).split('.').next()?);
    let segment = |name: &str, max| {
        !name.is_empty()
            && name.len() <= max
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    };
    let mut best = None;
    for icon in icons {
        let Some(slug) = icon["slug"].as_str().filter(|slug| segment(slug, 200)) else {
            continue;
        };
        let alias = icon["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter_map(Value::as_str)
            .any(|name| key(name) == label);
        let title = icon["title"]
            .as_str()
            .is_some_and(|name| key(name) == label);
        let named = key(slug) == label;
        let site = icon["url"]
            .as_str()
            .and_then(|url| Url::parse(url).ok())
            .filter(|url| matches!(url.scheme(), "https" | "http"));
        let site_host = site.as_ref().and_then(Url::host_str).and_then(domain);
        let site_score = if site_host.as_deref() == Some(host) {
            200
        } else if site_host
            .as_deref()
            .is_some_and(|site| base(site) == base(host))
        {
            100
        } else {
            0
        };
        let score = if site_score != 0 {
            site_score
                + 4 * i32::from(site.as_ref().is_some_and(|url| url.path() == "/"))
                + 2 * i32::from(alias || title || named)
                + i32::from(!slug.ends_with("-badge"))
        } else if named {
            3
        } else if alias {
            2
        } else if title {
            1
        } else {
            continue;
        };
        if best
            .as_ref()
            .is_some_and(|(previous, _)| *previous >= score)
        {
            continue;
        }
        let variants: Vec<_> = icon["variants"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter_map(Value::as_str)
            .filter(|name| segment(name, 64))
            .collect();
        let variant = ["color", "default", "mono"]
            .into_iter()
            .find(|v| variants.contains(v))
            .or_else(|| variants.first().copied())
            .unwrap_or("default");
        best = Some((
            score,
            format!("https://thesvg.org/icons/{slug}/{variant}.svg"),
        ));
    }
    best.map(|(_, url)| url)
}

async fn company(
    logos: &Logos,
    root: &Path,
    host: &str,
    client: &Client,
) -> Result<Option<Image>, ()> {
    let directory = root.join("logos");
    let path = directory.join(format!("{host}.svg"));
    let cached = read(&path, LIMIT).filter(|(body, _)| svg(body));
    if let Some((body, true)) = cached {
        return Ok(Some((body, "image/svg+xml".into())));
    }
    let index = registry(logos, root, client).await;
    let icon = index.as_ref().and_then(|icons| icon_location(icons, host));
    if let Some(url) = &icon
        && let Ok(response) = client.get(url).send().await
        && let Some(body) = bytes(response, LIMIT).await.filter(|body| svg(body))
    {
        let _ = write(&path, &body);
        trim(&directory);
        return Ok(Some((body, "image/svg+xml".into())));
    }
    let published = tokio::time::timeout(DEADLINE, bimi(logos, host)).await;
    if let Ok(Ok(Some((body, kind)))) = published {
        let _ = write(&path, &body);
        trim(&directory);
        return Ok(Some((body, kind)));
    }
    if let Some((body, _)) = cached {
        return Ok(Some((body, "image/svg+xml".into())));
    }
    if index.is_none() || icon.is_some() || !matches!(published, Ok(Ok(None))) {
        Err(())
    } else {
        Ok(None)
    }
}

fn image_type(value: &str) -> bool {
    value.strip_prefix("image/").is_some_and(|sub| {
        !sub.is_empty()
            && sub
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-' | b'_'))
    })
}

async fn favicon(root: &Path, host: &str, client: &Client) -> Option<Image> {
    let directory = root.join("logos");
    let path = directory.join(format!("{host}.json"));
    let cached = read(&path, 700000).and_then(|(body, fresh)| {
        let value = serde_json::from_slice::<Value>(&body).ok()?;
        let kind = value["type"]
            .as_str()
            .filter(|kind| image_type(kind))?
            .to_owned();
        let body = STANDARD.decode(value["body"].as_str()?).ok()?;
        (!body.is_empty() && body.len() <= LIMIT).then_some(((body, kind), fresh))
    });
    if let Some((image, true)) = cached {
        return Some(image);
    }
    let fetched = async {
        let response = client
            .get(format!("https://icons.duckduckgo.com/ip3/{host}.ico"))
            .send()
            .await
            .ok()?;
        let kind = response
            .headers()
            .get("content-type")?
            .to_str()
            .ok()?
            .split(';')
            .next()?
            .trim();
        if !image_type(kind) {
            return None;
        }
        let kind = kind.to_owned();
        let body = bytes(response, LIMIT).await?;
        let value = json!({"type":&kind,"body":STANDARD.encode(&body)});
        let _ = write(&path, value.to_string().as_bytes());
        trim(&directory);
        Some((body, kind))
    }
    .await;
    fetched.or_else(|| cached.map(|(image, _)| image))
}

async fn logo(
    store: Inject<Store>,
    logos: Inject<Logos>,
    Params(host): Params<String>,
) -> Response {
    let missing = || {
        StatusCode::NOT_FOUND
            .into_response()
            .with_header("cache-control", "public, max-age=600")
    };
    let Some(host) = domain(&host) else {
        return missing();
    };
    let Ok(Ok(_slot)) =
        tokio::time::timeout(Duration::from_secs(2), logos.workers.acquire()).await
    else {
        return missing();
    };
    let Ok(client) = client().build() else {
        return missing();
    };
    let root = store.logo_directory();
    let image = match company(&logos, root, &host, &client).await {
        Ok(Some(image)) => Some(image),
        _ => favicon(root, &host, &client).await,
    };
    let Some((body, kind)) = image else {
        return missing();
    };
    (StatusCode::OK, body)
        .into_response()
        .with_header("content-type", kind)
        .with_header("cache-control", "public, max-age=604800")
        .with_header("x-content-type-options", "nosniff")
        .with_header(
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        )
}

async fn sync(store: Inject<Store>, logos: Inject<Logos>, dispatch: Inject<Dispatch>) -> Response {
    let Ok(_scan) = logos.scan.try_lock() else {
        return error(StatusCode::CONFLICT, "A logo scan is already running.");
    };
    let _work = match dispatch.admit() {
        Ok(work) => work,
        Err(message) => return error(StatusCode::SERVICE_UNAVAILABLE, message),
    };
    let root: PathBuf = store.logo_directory().into();
    let Ok(Ok(domains)) = tokio::task::spawn_blocking(move || store.logo_domains()).await else {
        return unreadable_store();
    };
    let Ok(client) = client().build() else {
        return unreadable_store();
    };
    let total = domains.len();
    let mut queue = domains.into_iter();
    let mut workers = tokio::task::JoinSet::new();
    let mut counts = [0; 3];
    loop {
        while workers.len() < 4 {
            let Some(host) = queue.next() else { break };
            let (logos, root, client) = (logos.clone(), root.clone(), client.clone());
            workers.spawn(async move {
                let Ok(_slot) = logos.workers.acquire().await else {
                    return 2;
                };
                match company(&logos, &root, &host, &client).await {
                    Ok(Some(_)) => 0,
                    Ok(None) => 1,
                    Err(()) => 2,
                }
            });
        }
        let Some(result) = workers.join_next().await else {
            break;
        };
        counts[result.unwrap_or(2)] += 1;
    }
    json_body(
        json!({"total":total,"found":counts[0],"missing":counts[1],"failed":counts[2]}).to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bimi_urls_and_resolved_addresses_must_be_public_https() {
        assert!(bimi_url("v=BIMI1; l=https://logos.example.org/mark.svg").is_some());
        for invalid in [
            "other; v=BIMI1; l=https://logos.example.org/mark.svg",
            "v=BIMI1; l=http://logos.example.org/mark.svg",
            "v=BIMI1; l=https://logos.example.org:444/mark.svg",
            "v=BIMI1; l=https://127.0.0.1/mark.svg",
            "v=BIMI1; l=https://[::ffff:127.0.0.1]/mark.svg",
            "v=BIMI1; l=https://logos.internal/mark.svg",
        ] {
            assert!(bimi_url(invalid).is_none());
        }
        for private in [
            "10.0.0.1",
            "100.64.0.1",
            "169.254.1.1",
            "172.16.0.1",
            "192.168.0.1",
            "fc00::1",
            "fe80::1",
        ] {
            assert!(!public(private.parse().unwrap()));
        }
    }
}
