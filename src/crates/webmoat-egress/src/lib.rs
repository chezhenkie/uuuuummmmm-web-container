//! The egress listener is part of the webmoat process and the
//! container's only route out (spec 02 section 8): source CIDR check,
//! batch tag check (`batch:<tag>` proxy credentials, constant-time
//! compare, 407 challenge), scheme and port rules, operator
//! blocklist before the allowlist, the active batch client's host
//! list, then resolve once and connect only to a vetted address
//! (loopback, private, link-local, CGNAT, multicast, broadcast,
//! reserved, unspecified and own-address answers are refused in every
//! embedded IPv4/IPv6 form; the DNS lookup is bounded and no second
//! resolve happens).
//! CONNECT tunnels HTTPS blindly and absolute-form forwards plain
//! HTTP origin-form; TLS is never intercepted and page bodies are
//! never read for policy. One log line per request carries host,
//! port, result and byte counts only. Traffic-integrity hashing on
//! this surface is telemetry only (no verifying peer), so the copy
//! loop is the hook point and no field ships.

use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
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

type ResolveFuture = Pin<Box<dyn Future<Output = io::Result<Vec<SocketAddr>>> + Send>>;
type Resolver = Arc<dyn Fn(String, u16) -> ResolveFuture + Send + Sync>;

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

fn tail_v4(hi: u16, lo: u16) -> Ipv4Addr {
    Ipv4Addr::new(
        (hi >> 8) as u8,
        hi as u8,
        (lo >> 8) as u8,
        lo as u8,
    )
}

/// Every IPv4 address embedded in an IPv6 form: IPv4-mapped, IPv4-compatible,
/// NAT64 64:ff9b::/96 and 6to4 2002::/16.
fn embedded_v4s(v6: Ipv6Addr) -> [Option<Ipv4Addr>; 4] {
    let s = v6.segments();
    let mut out = [None; 4];
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0xffff {
        out[0] = Some(tail_v4(s[6], s[7]));
    }
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
        out[1] = Some(tail_v4(s[6], s[7]));
    }
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
        out[2] = Some(tail_v4(s[6], s[7]));
    }
    if s[0] == 0x2002 {
        out[3] = Some(tail_v4(s[1], s[2]));
    }
    out
}

fn ip_v4_forms(ip: IpAddr) -> [Option<Ipv4Addr>; 5] {
    let mut forms = [None; 5];
    match ip {
        IpAddr::V4(v4) => forms[0] = Some(v4),
        IpAddr::V6(v6) => forms[1..].copy_from_slice(&embedded_v4s(v6)),
    }
    forms
}

/// Match own addresses across exact forms and equivalent embedded forms.
fn own_contains(own: &[IpAddr], ip: IpAddr) -> bool {
    if own.contains(&ip) {
        return true;
    }
    let target = ip_v4_forms(ip);
    for candidate in own {
        let forms = ip_v4_forms(*candidate);
        if target
            .iter()
            .flatten()
            .any(|t| forms.iter().flatten().any(|o| o == t))
        {
            return true;
        }
    }
    false
}

fn v4_refused(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    o[0] == 0 // unspecified / this network
        || o[0] == 10
        || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT
        || o[0] == 127 // loopback
        || (o[0] == 169 && o[1] == 254) // link-local
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF protocol assignments
        || (o[0] == 192 && o[1] == 0 && o[2] == 2) // TEST-NET-1
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 192 && o[1] == 88 && o[2] == 99) // 6to4 relay anycast
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // benchmarking
        || (o[0] == 198 && o[1] == 51 && o[2] == 100) // TEST-NET-2
        || (o[0] == 203 && o[1] == 0 && o[2] == 113) // TEST-NET-3
        || o[0] >= 224 // multicast, reserved and broadcast
}

fn v6_refused(v6: Ipv6Addr) -> bool {
    let s = v6.segments();
    let unspecified = s.iter().all(|seg| *seg == 0);
    unspecified
        || v6 == Ipv6Addr::LOCALHOST
        || (s[0] & 0xfe00) == 0xfc00 // unique local
        || (s[0] & 0xffc0) == 0xfe80 // link-local
        || (s[0] & 0xffc0) == 0xfec0 // site-local
        || (s[0] & 0xff00) == 0xff00 // multicast
        || (s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0x0001) // local NAT64
        || (s[0] == 0x0100 && s[1] == 0 && s[2] == 0 && s[3] == 0) // discard-only
        || (s[0] == 0x2001 && s[1] == 0) // Teredo
        || (s[0] == 0x2001 && s[1] == 0x0002 && s[2] == 0) // benchmarking
        || (s[0] == 0x2001 && (s[1] & 0xfff0) == 0x0010) // ORCHID
        || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
        || s[0] == 0x3ffe // 6bone
}

fn addr_refused(ip: IpAddr, own: &[IpAddr]) -> bool {
    if own_contains(own, ip) {
        return true;
    }
    match ip {
        IpAddr::V4(v4) => v4_refused(v4),
        IpAddr::V6(v6) => {
            if v6_refused(v6) {
                return true;
            }
            embedded_v4s(v6)
                .into_iter()
                .flatten()
                .any(v4_refused)
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn interface_addresses() -> Vec<IpAddr> {
    use std::os::raw::c_void;
    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        _name: *mut std::os::raw::c_char,
        _flags: u32,
        addr: *const c_void,
        _netmask: *const c_void,
        _ifu: *const c_void,
        _data: *mut c_void,
    }
    extern "C" {
        fn getifaddrs(ifap: *mut *mut IfAddrs) -> i32;
        fn freeifaddrs(ifa: *mut IfAddrs);
    }
    let mut out = Vec::new();
    let mut head: *mut IfAddrs = std::ptr::null_mut();
    if unsafe { getifaddrs(&mut head) } != 0 {
        return out;
    }
    let mut cur = head;
    while !cur.is_null() {
        unsafe {
            let addr = (*cur).addr as *const u8;
            if !addr.is_null() {
                let family = std::ptr::read_unaligned(addr as *const u16);
                if family == 2 {
                    let bytes = std::ptr::read_unaligned(addr.add(4) as *const [u8; 4]);
                    out.push(IpAddr::V4(Ipv4Addr::from(bytes)));
                } else if family == 10 {
                    let bytes = std::ptr::read_unaligned(addr.add(8) as *const [u8; 16]);
                    out.push(IpAddr::V6(Ipv6Addr::from(bytes)));
                }
            }
            cur = (*cur).next;
        }
    }
    unsafe { freeifaddrs(head) };
    out
}

#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "openbsd",
    target_os = "netbsd"
))]
fn interface_addresses() -> Vec<IpAddr> {
    use std::os::raw::c_void;
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    const AF_INET6: u16 = 30;
    #[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
    const AF_INET6: u16 = 28;
    #[cfg(any(target_os = "openbsd", target_os = "netbsd"))]
    const AF_INET6: u16 = 24;
    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        _name: *mut std::os::raw::c_char,
        _flags: u32,
        addr: *const c_void,
        _netmask: *const c_void,
        _ifu: *const c_void,
        _data: *mut c_void,
    }
    extern "C" {
        fn getifaddrs(ifap: *mut *mut IfAddrs) -> i32;
        fn freeifaddrs(ifa: *mut IfAddrs);
    }
    let mut out = Vec::new();
    let mut head: *mut IfAddrs = std::ptr::null_mut();
    if unsafe { getifaddrs(&mut head) } != 0 {
        return out;
    }
    let mut cur = head;
    while !cur.is_null() {
        unsafe {
            let addr = (*cur).addr as *const u8;
            if !addr.is_null() {
                let family = std::ptr::read_unaligned(addr.add(1));
                if family == 2 {
                    let bytes = std::ptr::read_unaligned(addr.add(4) as *const [u8; 4]);
                    out.push(IpAddr::V4(Ipv4Addr::from(bytes)));
                } else if family == AF_INET6 {
                    let bytes = std::ptr::read_unaligned(addr.add(8) as *const [u8; 16]);
                    out.push(IpAddr::V6(Ipv6Addr::from(bytes)));
                }
            }
            cur = (*cur).next;
        }
    }
    unsafe { freeifaddrs(head) };
    out
}

#[cfg(all(
    unix,
    not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "dragonfly",
        target_os = "openbsd",
        target_os = "netbsd"
    ))
))]
fn interface_addresses() -> Vec<IpAddr> {
    Vec::new()
}

#[cfg(windows)]
fn interface_addresses() -> Vec<IpAddr> {
    use std::os::raw::c_void;
    #[derive(Clone, Copy)]
    #[repr(C)]
    struct SocketAddress {
        sockaddr: *const u8,
        len: i32,
    }
    #[repr(C)]
    struct UnicastAddress {
        _length: u32,
        _flags: u32,
        next: *mut UnicastAddress,
        address: SocketAddress,
    }
    #[repr(C)]
    struct AdapterAddresses {
        _length: u32,
        _if_index: u32,
        next: *mut AdapterAddresses,
        _adapter_name: *mut u8,
        first_unicast: *mut UnicastAddress,
    }
    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetAdaptersAddresses(
            family: u32,
            flags: u32,
            reserved: *mut c_void,
            addresses: *mut c_void,
            size: *mut u32,
        ) -> u32;
    }
    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    const GAA_FLAGS: u32 = 0x2 | 0x4 | 0x8;
    let mut out = Vec::new();
    let mut size: u32 = 16 * 1024;
    let mut buf: Vec<u64>;
    loop {
        buf = vec![0u64; ((size as usize) + 7) / 8];
        let rc = unsafe {
            GetAdaptersAddresses(
                0,
                GAA_FLAGS,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut c_void,
                &mut size,
            )
        };
        if rc == 0 {
            break;
        }
        if rc != ERROR_BUFFER_OVERFLOW || size == 0 {
            return out;
        }
    }
    let mut adapter = buf.as_mut_ptr() as *mut AdapterAddresses;
    while !adapter.is_null() {
        unsafe {
            let mut unicast = (*adapter).first_unicast;
            while !unicast.is_null() {
                let sa = (*unicast).address;
                if !sa.sockaddr.is_null() {
                    let base = sa.sockaddr;
                    let family = std::ptr::read_unaligned(base as *const u16);
                    if family == 2 && sa.len >= 8 {
                        let bytes = std::ptr::read_unaligned(base.add(4) as *const [u8; 4]);
                        out.push(IpAddr::V4(Ipv4Addr::from(bytes)));
                    } else if family == 23 && sa.len >= 24 {
                        let bytes = std::ptr::read_unaligned(base.add(8) as *const [u8; 16]);
                        out.push(IpAddr::V6(Ipv6Addr::from(bytes)));
                    }
                }
                unicast = (*unicast).next;
            }
            adapter = (*adapter).next;
        }
    }
    out
}

#[cfg(not(any(unix, windows)))]
fn interface_addresses() -> Vec<IpAddr> {
    Vec::new()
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
    for ip in interface_addresses() {
        if !own.contains(&ip) {
            own.push(ip);
        }
    }
    own
}

pub async fn run_egress(
    listener: TcpListener,
    settings: EgressSettings,
    policy: SharedPolicy,
    logger: Arc<Logger>,
    shutdown: watch::Receiver<bool>,
) {
    run_egress_with_resolver(listener, settings, policy, logger, shutdown, default_resolver()).await;
}

fn default_resolver() -> Resolver {
    Arc::new(|host: String, port: u16| {
        Box::pin(async move {
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
                .await?
                .collect();
            Ok(addrs)
        })
    })
}

async fn run_egress_with_resolver(
    listener: TcpListener,
    settings: EgressSettings,
    policy: SharedPolicy,
    logger: Arc<Logger>,
    mut shutdown: watch::Receiver<bool>,
    resolver: Resolver,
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
                let resolver = resolver.clone();
                tokio::spawn(async move {
                    handle_connection(
                        stream, peer.ip(), settings, cidrs, policy, logger, own, resolver,
                    )
                    .await;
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
    resolver: Resolver,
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
    let lookup_timeout = std::time::Duration::from_millis(settings.connect_timeout_ms.max(1));
    let resolved: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => match tokio::time::timeout(lookup_timeout, resolver(host.clone(), port)).await {
            Ok(Ok(addrs)) => addrs,
            _ => Vec::new(),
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


    async fn start_egress_with_resolver(
        sources: Vec<String>,
        hosts: Vec<String>,
        blocklist: Arc<Blocklist>,
        max_tunnels: usize,
        connect_timeout_ms: u64,
        resolver: Resolver,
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
            max_tunnels,
            connect_timeout_ms,
            idle_timeout_ms: 2_000,
        };
        tokio::spawn(run_egress_with_resolver(
            listener,
            settings,
            policy.clone(),
            logger.clone(),
            rx,
            resolver,
        ));
        (port, policy, logger, tx)
    }

    async fn start_egress(
        sources: Vec<String>,
        hosts: Vec<String>,
        blocklist: Arc<Blocklist>,
    ) -> (u16, SharedPolicy, Arc<Logger>, watch::Sender<bool>) {
        start_egress_with_resolver(sources, hosts, blocklist, 4, 2_000, default_resolver()).await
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

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn cidr_and_vetting() {
        let cidr = Cidr::parse("192.168.127.0/24").unwrap();
        assert!(cidr.contains(ip("192.168.127.9")));
        assert!(!cidr.contains(ip("192.168.128.9")));
        assert!(addr_refused(ip("127.0.0.1"), &[]));
        assert!(addr_refused(ip("100.64.0.1"), &[]));
        assert!(addr_refused(ip("169.254.1.1"), &[]));
        assert!(!addr_refused(ip("93.184.216.34"), &[]));
    }

    #[test]
    fn ipv4_vetting_covers_special_ranges() {
        let refused = [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "127.0.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "100.127.255.255",
            "224.0.0.1",
            "239.255.255.255",
            "255.255.255.255",
            "240.0.0.1",
            "192.0.0.1",
            "192.0.2.1",
            "192.88.99.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
        ];
        for text in refused {
            assert!(addr_refused(ip(text), &[]), "{text} should be refused");
        }
        let allowed = ["8.8.8.8", "93.184.216.34", "100.128.0.1", "172.32.0.1"];
        for text in allowed {
            assert!(!addr_refused(ip(text), &[]), "{text} should be allowed");
        }
    }

    #[test]
    fn ipv6_vetting_covers_embedded_and_special_forms() {
        let refused = [
            "::",
            "::1",
            "fc00::1",
            "fd00::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "100::1",
            "2001::1",
            "2001:2::1",
            "2001:db8::1",
            "3ffe::1",
            "64:ff9b:1::1",
            "::ffff:0.0.0.0",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.1.1",
            "::ffff:100.64.0.1",
            "::ffff:224.0.0.1",
            "::ffff:255.255.255.255",
            "::ffff:192.0.2.1",
            "64:ff9b::7f00:1",
            "64:ff9b::a00:1",
            "64:ff9b::a9fe:101",
            "64:ff9b::6440:1",
            "64:ff9b::e000:1",
            "64:ff9b::ffff:ffff",
            "2002:7f00:1::1",
            "2002:a00:101::1",
            "2002:c0a8:101::1",
            "2002:e000:1::1",
            "::127.0.0.1",
            "::10.0.0.1",
            "::a9fe:101",
            "::6440:1",
        ];
        for text in refused {
            assert!(addr_refused(ip(text), &[]), "{text} should be refused");
        }
        let allowed = [
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
            "::ffff:93.184.216.34",
            "64:ff9b::5db8:d822",
            "2002:5db8:d822::1",
            "::93.184.216.34",
        ];
        for text in allowed {
            assert!(!addr_refused(ip(text), &[]), "{text} should be allowed");
        }
    }

    #[test]
    fn own_address_comparison_covers_equivalent_forms() {
        let own_v4 = vec![ip("93.184.216.34")];
        for text in [
            "93.184.216.34",
            "::ffff:93.184.216.34",
            "64:ff9b::5db8:d822",
            "2002:5db8:d822::1",
            "::93.184.216.34",
        ] {
            assert!(
                addr_refused(ip(text), &own_v4),
                "{text} embeds an own address"
            );
        }
        assert!(!addr_refused(ip("93.184.216.35"), &own_v4));
        assert!(addr_refused(ip("93.184.216.34"), &[ip("::ffff:93.184.216.34")]));
        assert!(addr_refused(ip("93.184.216.34"), &[ip("64:ff9b::5db8:d822")]));
        assert!(addr_refused(ip("93.184.216.34"), &[ip("2002:5db8:d822::1")]));
        let own_v6 = vec![ip("2001:4860:4860::8888")];
        assert!(addr_refused(ip("2001:4860:4860::8888"), &own_v6));
        assert!(!addr_refused(ip("2001:4860:4860::8844"), &own_v6));
        let own_public = vec![ip("8.8.8.8")];
        assert!(addr_refused(ip("::ffff:8.8.8.8"), &own_public));
        assert!(addr_refused(ip("64:ff9b::808:808"), &own_public));
        assert!(addr_refused(ip("2002:808:808::1"), &own_public));
    }

    #[test]
    fn own_addresses_includes_bind_and_interfaces() {
        let own = own_addresses("127.0.0.2:4567");
        assert!(own.contains(&ip("127.0.0.2")));
        let enumerated = own_addresses("0.0.0.0:0");
        assert!(
            enumerated.contains(&ip("127.0.0.1")),
            "loopback interface missing: {enumerated:?}"
        );
    }

    #[tokio::test]
    async fn stalled_resolver_times_out_and_releases_permit() {
        let stalled: Resolver = Arc::new(|_host, _port| {
            Box::pin(async { std::future::pending::<io::Result<Vec<SocketAddr>>>().await })
        });
        let (port, _p, _l, _tx) = start_egress_with_resolver(
            vec!["127.0.0.1/32".to_string()],
            vec!["stalled.test".to_string()],
            Arc::new(Blocklist::new()),
            1,
            80,
            stalled,
        )
        .await;
        let request = format!(
            "CONNECT stalled.test:443 HTTP/1.1\r\nHost: stalled.test:443\r\nProxy-Authorization: Basic {}\r\n\r\n",
            auth_value()
        );
        let started = Instant::now();
        let resp = raw_request(port, &request).await;
        assert!(resp.contains("403"), "expected 403 after resolver timeout: {resp}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "resolver timeout took {:?}",
            started.elapsed()
        );
        let second = Instant::now();
        let resp = raw_request(port, &request).await;
        assert!(resp.contains("403"), "second request not served: {resp}");
        assert!(
            second.elapsed() < std::time::Duration::from_secs(2),
            "permit was not released after timeout: {:?}",
            second.elapsed()
        );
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
