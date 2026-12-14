//! The egress listener is part of the webmoat process and the
//! container's only route out (spec 02 section 8): source CIDR check,
//! batch tag check (`batch:<tag>` proxy credentials, constant-time
//! compare, 407 challenge), scheme and port rules, operator
//! blocklist before the allowlist, the active batch client's host
//! list, then resolve once and connect only to a vetted address
//! (loopback, private, link-local, CGNAT, multicast, unspecified and
//! own-address answers are refused; no second resolve happens).
//! CONNECT tunnels HTTPS blindly and absolute-form forwards plain
//! HTTP origin-form; TLS is never intercepted and page bodies are
//! never read for policy. One log line per request carries host,
//! port, result and byte counts only. Traffic-integrity hashing on
//! this surface is telemetry only (no verifying peer), so the copy
//! loop is the hook point and no field ships.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, RwLock, Semaphore};
use webmoat_blocklist::Blocklist;
use webmoat_intake::{host_matches, normalize_host};
use webstack_core::{constant_time_eq, coding::base64_decode, Logger};

const HEAD_CAP: usize = 16 * 1024;
const HEAD_TIMEOUT_MS: u64 = 10_000;
const TUNNEL_CAP: u64 = 16 * 1024 * 1024;

/// Active-batch egress policy, replaced by the runner at batch edges.
#[derive(Debug, Clone)]
pub struct Policy {
    pub batch_id: Option<String>,
    pub tag: Option<String>,
    pub hosts: Vec<String>,
    pub blocklist: Arc<Blocklist>,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            batch_id: None,
            tag: None,
            hosts: Vec::new(),
            blocklist: Arc::new(Blocklist::new()),
        }
    }
}

pub type SharedPolicy = Arc<RwLock<Policy>>;

pub fn shared_policy() -> SharedPolicy {
    Arc::new(RwLock::new(Policy::default()))
}

pub async fn set_batch(
    policy: &SharedPolicy,
    batch_id: &str,
    tag: &str,
    hosts: Vec<String>,
    blocklist: Arc<Blocklist>,
) {
    let mut guard = policy.write().await;
    guard.batch_id = Some(batch_id.to_string());
    guard.tag = Some(tag.to_string());
    guard.hosts = hosts;
    guard.blocklist = blocklist;
}

pub async fn clear_batch(policy: &SharedPolicy) {
    let mut guard = policy.write().await;
    guard.batch_id = None;
    guard.tag = None;
    guard.hosts.clear();
}

#[derive(Debug, Clone)]
pub struct EgressSettings {
    pub allowed_sources: Vec<String>,
    pub max_tunnels: usize,
    pub connect_timeout_ms: u64,
    pub idle_timeout_ms: u64,
}

pub async fn bind(bind: &str) -> io::Result<TcpListener> {
    TcpListener::bind(bind).await
}

#[derive(Clone)]
struct Cidr {
    network: u128,
    prefix: u32,
    is_v6: bool,
}

impl Cidr {
    fn parse(text: &str) -> Option<Cidr> {
        let (addr, prefix) = text.rsplit_once('/')?;
        let ip: IpAddr = addr.parse().ok()?;
        let prefix: u32 = prefix.parse().ok()?;
        let (value, is_v6, max) = match ip {
            IpAddr::V4(v4) => {
                if prefix > 32 {
                    return None;
                }
                (u32::from(v4) as u128, false, 32)
            }
            IpAddr::V6(v6) => {
                if prefix > 128 {
                    return None;
                }
                (u128::from(v6), true, 128)
            }
        };
        let _ = max;
        Some(Cidr {
            network: value,
            prefix,
            is_v6,
        })
    }

    fn contains(&self, ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(v4) => {
                if self.is_v6 {
                    // IPv4-mapped IPv6 form.
                    let mapped = (0xffffu128) << 32 | u32::from(v4) as u128;
                    self.matches(mapped, 128)
                } else {
                    self.matches(u32::from(v4) as u128, 32)
                }
            }
            IpAddr::V6(v6) => self.is_v6 && self.matches(u128::from(v6), 128),
        }
    }

    fn matches(&self, value: u128, max_bits: u32) -> bool {
        if self.prefix == 0 {
            return true;
        }
        let shift = max_bits - self.prefix.min(max_bits);
        (value >> shift) == (self.network >> shift)
    }
}

fn addr_refused(ip: IpAddr, own: &[IpAddr]) -> bool {
    if own.contains(&ip) {
        return true;
    }
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            o[0] == 0 // unspecified / software block
                || o[0] == 127 // loopback
                || o[0] == 10
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 169 && o[1] == 254) // link-local
                || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT
                || (224..=239).contains(&o[0]) // multicast
                || o[0] == 255
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                let o = v4.octets();
                return o[0] == 0
                    || o[0] == 127
                    || o[0] == 10
                    || (o[0] == 172 && (16..=31).contains(&o[1]))
                    || (o[0] == 192 && o[1] == 168)
                    || (o[0] == 169 && o[1] == 254)
                    || (o[0] == 100 && (64..=127).contains(&o[1]));
            }
            let seg = v6.segments();
            v6.is_unspecified()
                || v6.is_loopback()
                || (seg[0] & 0xfe00) == 0xfc00 // unique local
                || (seg[0] & 0xffc0) == 0xfe80 // link-local
                || (seg[0] & 0xff00) == 0xff00 // multicast
        }
    }
}

fn own_addresses(bind: &str) -> Vec<IpAddr> {
    let mut own = Vec::new();
    if let Some((host, _)) = bind.rsplit_once(':') {
        let host = host.trim_matches(['[', ']']);
        if let Ok(ip) = host.parse::<IpAddr>() {
            if !ip.is_unspecified() {
                own.push(ip);
            }
        }
    }
    // Primary egress address of this host, best effort: interface
    // addresses are almost all inside the refused private ranges
    // above, so this covers the public-address case.
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("192.0.2.1:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                own.push(addr.ip());
            }
        }
    }
    own
}

pub async fn run_egress(
    listener: TcpListener,
    settings: EgressSettings,
    policy: SharedPolicy,
    logger: Arc<Logger>,
    mut shutdown: watch::Receiver<bool>,
) {
    let cidrs: Vec<Cidr> = settings
        .allowed_sources
        .iter()
        .filter_map(|s| Cidr::parse(s))
        .collect();
    let own = own_addresses(&listener.local_addr().map(|a| a.to_string()).unwrap_or_default());
    let semaphore = Arc::new(Semaphore::new(settings.max_tunnels.max(1) as usize));
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(pair) => pair,
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let permit = match semaphore.clone().try_acquire_owned() {
                    Ok(p) => p,
                    Err(_) => {
                        drop(stream);
                        continue;
                    }
                };
                let settings = settings.clone();
                let cidrs = cidrs.clone();
                let policy = policy.clone();
                let logger = logger.clone();
                let own = own.clone();
                tokio::spawn(async move {
                    handle_connection(stream, peer.ip(), settings, cidrs, policy, logger, own).await;
                    drop(permit);
                });
            }
        }
    }
}

struct RequestHead {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    leftover: Vec<u8>,
}

impl RequestHead {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn read_head(stream: &mut TcpStream) -> Option<RequestHead> {
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 1024];
    let deadline = tokio::time::Instant::now()
        + std::time::Duration::from_millis(HEAD_TIMEOUT_MS);
    loop {
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
            let leftover = buf[pos + 4..].to_vec();
            let mut lines = head.split("\r\n");
            let request_line = lines.next()?;
            let mut parts = request_line.split_whitespace();
            let method = parts.next()?.to_string();
            let target = parts.next()?.to_string();
            let mut headers = Vec::new();
            for line in lines {
                if let Some((name, value)) = line.split_once(':') {
                    headers.push((name.trim().to_string(), value.trim().to_string()));
                }
            }
            return Some(RequestHead {
                method,
                target,
                headers,
                leftover,
            });
        }
        if buf.len() > HEAD_CAP {
            return None;
        }
        match tokio::time::timeout_at(deadline, stream.read(&mut chunk)).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => return None,
            Ok(Ok(n)) => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn log_egress(
    logger: &Logger,
    batch: Option<&str>,
    host: &str,
    port: u16,
    result: &str,
    bytes_in: u64,
    bytes_out: u64,
    started: Instant,
) {
    logger.info(
        "egress",
        &[
            ("batch", batch.unwrap_or("-").to_string()),
            ("host", host.to_string()),
            ("port", port.to_string()),
            ("result", result.to_string()),
            ("bytes_in", bytes_in.to_string()),
            ("bytes_out", bytes_out.to_string()),
            ("ms", started.elapsed().as_millis().to_string()),
        ],
    );
}

async fn respond(stream: &mut TcpStream, status: u16, reason: &str, extra: &[(&str, &str)]) {
    let mut out = format!("HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n");
    for (key, value) in extra {
        out.push_str(&format!("{key}: {value}\r\n"));
    }
    out.push_str("\r\n");
    let _ = stream.write_all(out.as_bytes()).await;
}

#[allow(clippy::too_many_arguments)]
async fn deny(
    stream: &mut TcpStream,
    logger: &Logger,
    batch_id: Option<&str>,
    started: Instant,
    host: &str,
    port: u16,
    result: &str,
    status: u16,
    reason: &str,
    extra: &[(&str, &str)],
) {
    respond(stream, status, reason, extra).await;
    log_egress(logger, batch_id, host, port, result, 0, 0, started);
}

#[allow(clippy::too_many_arguments)]
async fn handle_connection(
    mut stream: TcpStream,
    peer: IpAddr,
    settings: EgressSettings,
    cidrs: Vec<Cidr>,
    policy: SharedPolicy,
    logger: Arc<Logger>,
    own: Vec<IpAddr>,
) {
    let started = Instant::now();
    // Source check first: outside every CIDR is closed silently.
    let source_ok = cidrs.is_empty() || cidrs.iter().any(|c| c.contains(peer));
    if !source_ok {
        log_egress(&logger, None, "-", 0, "deny_source", 0, 0, started);
        return;
    }
    let Some(head) = read_head(&mut stream).await else {
        log_egress(&logger, None, "-", 0, "error", 0, 0, started);
        return;
    };
    let snapshot = policy.read().await.clone();
    let batch_id = snapshot.batch_id.clone();

    // Batch check.
    let Some(tag) = snapshot.tag.clone() else {
        deny(&mut stream, &logger, batch_id.as_deref(), started, "-", 0, "deny_auth", 403, "Forbidden", &[]).await;
        return;
    };
    let expected = format!("batch:{tag}");
    let authed = head.header("Proxy-Authorization").is_some_and(|value| {
        let Some(encoded) = value.strip_prefix("Basic ") else {
            return false;
        };
        match base64_decode(encoded.trim()) {
            Some(bytes) => constant_time_eq(&bytes, expected.as_bytes()),
            None => false,
        }
    });
    if !authed {
        deny(
            &mut stream,
            &logger,
            batch_id.as_deref(),
            started,
            "-",
            0,
            "deny_auth",
            407,
            "Proxy Authentication Required",
            &[("Proxy-Authenticate", "Basic realm=\"webmoat\"")],
        )
        .await;
        return;
    }

    // Scheme, port and target form.
    let method_upper = head.method.to_ascii_uppercase();
    let (host_raw, port, absolute_path): (String, u16, Option<String>) = if method_upper == "CONNECT" {
        match parse_authority(&head.target) {
            Some((host, Some(port))) => (host, port, None),
            _ => {
                deny(&mut stream, &logger, batch_id.as_deref(), started, "-", 0, "deny_scheme", 403, "Forbidden", &[]).await;
                return;
            }
        }
    } else {
        let lower = head.target.to_ascii_lowercase();
        let Some(rest) = lower.strip_prefix("http://").map(|_| &head.target[7..]) else {
            deny(&mut stream, &logger, batch_id.as_deref(), started, "-", 0, "deny_scheme", 403, "Forbidden", &[]).await;
            return;
        };
        let (authority, path) = match rest.find('/') {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, "/"),
        };
        if authority.contains('@') {
            deny(&mut stream, &logger, batch_id.as_deref(), started, "-", 0, "deny_scheme", 403, "Forbidden", &[]).await;
            return;
        }
        match parse_authority(authority) {
            Some((host, port)) => (host, port.unwrap_or(80), Some(path.to_string())),
            None => {
                deny(&mut stream, &logger, batch_id.as_deref(), started, "-", 0, "deny_scheme", 403, "Forbidden", &[]).await;
                return;
            }
        }
    };
    if port != 80 && port != 443 {
        deny(
            &mut stream,
            &logger,
            batch_id.as_deref(),
            started,
            &normalize_host(&host_raw),
            port,
            "deny_port",
            403,
            "Forbidden",
            &[],
        )
        .await;
        return;
    }
    let host = normalize_host(&host_raw);

    // Blocklist wins over the batch allowlist.
    if snapshot.blocklist.contains(&host) {
        deny(&mut stream, &logger, batch_id.as_deref(), started, &host, port, "deny_blocklist", 403, "Forbidden", &[]).await;
        return;
    }
    if !host_matches(&host, &snapshot.hosts) {
        deny(&mut stream, &logger, batch_id.as_deref(), started, &host, port, "deny_host", 403, "Forbidden", &[]).await;
        return;
    }

    // Resolve once, vet every answer, connect only to a vetted
    // address. No second resolve happens between check and connect.
    let resolved: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => match tokio::net::lookup_host((host.as_str(), port)).await {
            Ok(iter) => iter.collect(),
            Err(_) => Vec::new(),
        },
    };
    if resolved.is_empty() || resolved.iter().any(|a| addr_refused(a.ip(), &own)) {
        deny(&mut stream, &logger, batch_id.as_deref(), started, &host, port, "deny_addr", 403, "Forbidden", &[]).await;
        return;
    }
    let mut upstream = match tokio::time::timeout(
        std::time::Duration::from_millis(settings.connect_timeout_ms.max(1)),
        TcpStream::connect(resolved[0]),
    )
    .await
    {
        Ok(Ok(s)) => s,
        _ => {
            deny(
                &mut stream,
                &logger,
                batch_id.as_deref(),
                started,
                &host,
                port,
                "error",
                502,
                "Bad Gateway",
                &[],
            )
            .await;
            return;
        }
    };

    let (bytes_in, bytes_out) = if let Some(path) = absolute_path {
        let mut forward = format!("{} {} HTTP/1.1\r\n", head.method, path);
        for (name, value) in &head.headers {
            if name.eq_ignore_ascii_case("proxy-authorization")
                || name.eq_ignore_ascii_case("proxy-connection")
            {
                continue;
            }
            forward.push_str(&format!("{name}: {value}\r\n"));
        }
        forward.push_str("\r\n");
        if upstream.write_all(forward.as_bytes()).await.is_err()
            || upstream.write_all(&head.leftover).await.is_err()
        {
            log_egress(&logger, batch_id.as_deref(), &host, port, "error", 0, 0, started);
            return;
        }
        tunnel(stream, upstream, settings.idle_timeout_ms, head.leftover.len() as u64).await
    } else {
        if stream
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .is_err()
        {
            log_egress(&logger, batch_id.as_deref(), &host, port, "error", 0, 0, started);
            return;
        }
        if !head.leftover.is_empty() {
            let _ = upstream.write_all(&head.leftover).await;
        }
        tunnel(stream, upstream, settings.idle_timeout_ms, head.leftover.len() as u64).await
    };
    log_egress(
        &logger,
        batch_id.as_deref(),
        &host,
        port,
        "allow",
        bytes_in,
        bytes_out,
        started,
    );
}

/// Bidirectional copy with idle timeouts and the per-tunnel cap.
/// Returns (client-to-upstream, upstream-to-client) byte counts.
/// The hash telemetry hook lives in this loop when the JSON hash
/// field pin settles; tunnel bytes are never interpreted here.
async fn tunnel(
    client: TcpStream,
    upstream: TcpStream,
    idle_timeout_ms: u64,
    initial_in: u64,
) -> (u64, u64) {
    let idle = std::time::Duration::from_millis(idle_timeout_ms.max(1));
    let (mut client_read, mut client_write) = tokio::io::split(client);
    let (mut up_read, mut up_write) = tokio::io::split(upstream);
    let mut bytes_in = initial_in;
    let mut bytes_out: u64 = 0;
    let mut buf_c = [0u8; 8192];
    let mut buf_u = [0u8; 8192];
    let mut client_open = true;
    let mut up_open = true;
    loop {
        if !client_open && !up_open {
            break;
        }
        tokio::select! {
            result = tokio::time::timeout(idle, client_read.read(&mut buf_c)), if client_open => {
                match result {
                    Ok(Ok(0)) | Ok(Err(_)) | Err(_) => {
                        client_open = false;
                        let _ = up_write.shutdown().await;
                    }
                    Ok(Ok(n)) => {
                        bytes_in += n as u64;
                        if bytes_in > TUNNEL_CAP || up_write.write_all(&buf_c[..n]).await.is_err() {
                            break;
                        }
                    }
                }
            }
            result = tokio::time::timeout(idle, up_read.read(&mut buf_u)), if up_open => {
                match result {
                    Ok(Ok(0)) | Ok(Err(_)) | Err(_) => {
                        up_open = false;
                        let _ = client_write.shutdown().await;
                    }
                    Ok(Ok(n)) => {
                        bytes_out += n as u64;
                        if bytes_out > TUNNEL_CAP || client_write.write_all(&buf_u[..n]).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }
    (bytes_in, bytes_out)
}

fn parse_authority(authority: &str) -> Option<(String, Option<u16>)> {
    let authority = authority.trim();
    if authority.is_empty() {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']')?;
        let host = &rest[..end];
        let tail = &rest[end + 1..];
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?.parse::<u16>().ok()?)
        };
        return Some((host.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, port))
            if !host.is_empty()
                && !port.is_empty()
                && port.chars().all(|c| c.is_ascii_digit()) =>
        {
            Some((host.to_string(), Some(port.parse::<u16>().ok()?)))
        }
        _ => Some((authority.to_string(), None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    async fn start_egress(
        sources: Vec<String>,
        hosts: Vec<String>,
        blocklist: Arc<Blocklist>,
    ) -> (u16, SharedPolicy, Arc<Logger>, watch::Sender<bool>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let policy = shared_policy();
        set_batch(&policy, "batch-test", "tagtagtagtagtagtagtagtagtag12", hosts, blocklist).await;
        let log_path = std::env::temp_dir()
            .join(format!("webmoat-egress-test-{}.log", std::process::id()));
        let logger = Arc::new(Logger::new(&log_path, 1_048_576).unwrap());
        let (tx, rx) = watch::channel(false);
        let settings = EgressSettings {
            allowed_sources: sources,
            max_tunnels: 4,
            connect_timeout_ms: 2_000,
            idle_timeout_ms: 2_000,
        };
        tokio::spawn(run_egress(listener, settings, policy.clone(), logger.clone(), rx));
        (port, policy, logger, tx)
    }

    fn auth_value() -> String {
        // base64("batch:tagtagtagtagtagtagtagtagtag12") computed by hand
        // is brittle; build it the same way the browser would.
        let raw = b"batch:tagtagtagtagtagtagtagtagtag12";
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in raw.chunks(3) {
            let mut vals = [0u8; 3];
            vals[..chunk.len()].copy_from_slice(chunk);
            let n = ((vals[0] as u32) << 16) | ((vals[1] as u32) << 8) | vals[2] as u32;
            out.push(TABLE[(n >> 18) as usize & 63] as char);
            out.push(TABLE[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 {
                TABLE[(n >> 6) as usize & 63] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[n as usize & 63] as char
            } else {
                '='
            });
        }
        out
    }

    async fn raw_request(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut buf = String::new();
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            stream.read_to_string(&mut buf),
        )
        .await;
        buf
    }

    #[test]
    fn cidr_and_vetting() {
        let cidr = Cidr::parse("192.168.127.0/24").unwrap();
        assert!(cidr.contains("192.168.127.9".parse().unwrap()));
        assert!(!cidr.contains("192.168.128.9".parse().unwrap()));
        assert!(addr_refused("127.0.0.1".parse().unwrap(), &[]));
        assert!(addr_refused("100.64.0.1".parse().unwrap(), &[]));
        assert!(addr_refused("169.254.1.1".parse().unwrap(), &[]));
        assert!(!addr_refused("93.184.216.34".parse().unwrap(), &[]));
    }

    #[tokio::test]
    async fn deny_matrix() {
        // No auth header: 407 challenge.
        let (port, _p, _l, _tx) = start_egress(
            vec!["127.0.0.1/32".to_string()],
            vec!["example.com".to_string()],
            Arc::new(Blocklist::new()),
        )
        .await;
        let resp = raw_request(
            port,
            "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n",
        )
        .await;
        assert!(resp.contains("407"), "expected 407: {resp}");
        assert!(resp.contains("Proxy-Authenticate"), "resp: {resp}");

        // Wrong tag: still 407, logged deny_auth server-side.
        let resp = raw_request(
            port,
            "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\nProxy-Authorization: Basic d3Jvbmc=\r\n\r\n",
        )
        .await;
        assert!(resp.contains("407"), "expected 407: {resp}");

        // Good auth, denied port.
        let resp = raw_request(
            port,
            &format!(
                "CONNECT example.com:25 HTTP/1.1\r\nHost: example.com:25\r\nProxy-Authorization: Basic {}\r\n\r\n",
                auth_value()
            ),
        )
        .await;
        assert!(resp.contains("403"), "expected 403: {resp}");

        // Good auth, host off the batch list.
        let resp = raw_request(
            port,
            &format!(
                "CONNECT other.test:443 HTTP/1.1\r\nHost: other.test:443\r\nProxy-Authorization: Basic {}\r\n\r\n",
                auth_value()
            ),
        )
        .await;
        assert!(resp.contains("403"), "expected 403: {resp}");
    }

    #[tokio::test]
    async fn deny_source_and_blocklist_and_loopback_addr() {
        // Source outside the CIDRs: connection closed with no response.
        let (port, _p, _l, _tx) = start_egress(
            vec!["10.0.0.0/8".to_string()],
            vec!["localhost".to_string()],
            Arc::new(Blocklist::new()),
        )
        .await;
        let resp = raw_request(
            port,
            "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost:443\r\n\r\n",
        )
        .await;
        assert!(resp.is_empty(), "expected silent close: {resp}");

        // Blocklist wins over the allowlist.
        let mut list = Blocklist::new();
        list.insert("example.com");
        let (port, _p, _l, _tx) = start_egress(
            vec!["127.0.0.1/32".to_string()],
            vec!["example.com".to_string()],
            Arc::new(list),
        )
        .await;
        let resp = raw_request(
            port,
            &format!(
                "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\nProxy-Authorization: Basic {}\r\n\r\n",
                auth_value()
            ),
        )
        .await;
        assert!(resp.contains("403"), "expected 403: {resp}");

        // localhost resolves loopback: refused at the address check.
        let (port, _p, _l, _tx) = start_egress(
            vec!["127.0.0.1/32".to_string()],
            vec!["localhost".to_string()],
            Arc::new(Blocklist::new()),
        )
        .await;
        let resp = raw_request(
            port,
            &format!(
                "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost:443\r\nProxy-Authorization: Basic {}\r\n\r\n",
                auth_value()
            ),
        )
        .await;
        assert!(resp.contains("403"), "expected 403: {resp}");
    }
}
