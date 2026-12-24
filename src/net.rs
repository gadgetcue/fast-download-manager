//! Network bonding: use several internet connections at once (for example two
//! 5G phones, Wi-Fi and Ethernet). Every connection of a download is pinned to
//! one network adapter, so the adapters' speeds add up. Faster links finish
//! their segments sooner and take over work from slower ones automatically
//! (dynamic segmentation in the engine).
//!
//! Windows: sockets are bound to the adapter's IP address; Windows' strong-host
//! routing then sends them through that adapter's own gateway.
//! macOS / Linux: sockets are bound to the interface itself (IP_BOUND_IF /
//! SO_BINDTODEVICE).

use std::net::IpAddr;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct NetAdapter {
    /// Interface name ("Wi-Fi", "Ethernet 2", "en0", "wlan0"). Used as the key in settings.
    pub name: String,
    pub ip: IpAddr,
}

/// Adapters that can carry internet traffic: up, IPv4, not loopback / link-local.
/// The local address the system would use to reach the internet (the connection with
/// the best route). Nothing is sent: connecting a UDP socket only picks a route.
pub fn default_route_ip() -> Option<IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("1.1.1.1:53").ok()?;
    Some(s.local_addr().ok()?.ip())
}

pub fn adapters() -> Vec<NetAdapter> {
    // Tests can stand in fake adapters (e.g. two loopback addresses).
    #[cfg(test)]
    if let Some(v) = TEST_ADAPTERS.lock().clone() {
        return v;
    }
    #[cfg(test)]
    if let Ok(v) = std::env::var("FDM_TEST_ADAPTERS") {
        return v
            .split(',')
            .filter_map(|p| p.split_once('='))
            .filter_map(|(n, ip)| Some(NetAdapter { name: n.to_string(), ip: ip.parse().ok()? }))
            .collect();
    }
    let mut out: Vec<NetAdapter> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.is_oper_up() && !i.is_loopback() && !i.is_link_local())
        .filter(|i| matches!(i.ip(), IpAddr::V4(_)))
        .filter(|i| {
            // Skip common virtual adapters that never reach the internet on their own.
            let n = i.name.to_ascii_lowercase();
            !["vethernet", "virtualbox", "vmware", "docker", "wsl", "hyper-v", "vboxnet", "virbr", "br-", "veth"]
                .iter()
                .any(|v| n.contains(v))
        })
        .map(|i| NetAdapter { name: i.name.clone(), ip: i.ip() })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

#[cfg(test)]
pub static TEST_ADAPTERS: parking_lot::Mutex<Option<Vec<NetAdapter>>> = parking_lot::Mutex::new(None);

/// An HTTP client whose connections go out through one adapter.
pub fn client_for(adapter: &NetAdapter) -> Option<reqwest::Client> {
    // A system proxy (often on this PC itself) can't be reached from another adapter's address.
    let b = base_builder().no_proxy();
    #[cfg(windows)]
    let b = b.local_address(adapter.ip);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "android", target_os = "ios"))]
    let b = b.interface(&adapter.name);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos", target_os = "android", target_os = "ios")))]
    let b = b.local_address(adapter.ip);
    b.build().ok()
}

pub fn base_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(32)
        .tcp_nodelay(true)
        .redirect(reqwest::redirect::Policy::limited(15))
}

/// What a check of one adapter found.
#[derive(Clone, Debug, Default)]
pub struct NetStats {
    /// Round-trip time of a tiny request, in milliseconds.
    pub latency_ms: u128,
    /// Download speed measured over a few seconds, in megabits per second.
    pub mbps: Option<f64>,
    /// The internet address this network uses. Two adapters with the same one share a single
    /// internet connection (e.g. Wi-Fi and Ethernet on the same router), so combining them
    /// adds no speed.
    pub public_ip: Option<String>,
}

/// Result of checking one adapter: can it reach the internet on its own, and how fast?
#[derive(Clone, Debug)]
pub struct NetCheck {
    pub name: String,
    pub result: Result<NetStats, String>,
}

impl NetCheck {
    /// Other adapters in `all` that leave through the same internet connection.
    pub fn shares_with<'a>(&self, all: &'a [NetCheck]) -> Vec<&'a str> {
        let Some(ip) = self.result.as_ref().ok().and_then(|s| s.public_ip.as_deref()) else { return vec![] };
        all.iter()
            .filter(|c| c.name != self.name)
            .filter(|c| c.result.as_ref().ok().and_then(|s| s.public_ip.as_deref()) == Some(ip))
            .map(|c| c.name.as_str())
            .collect()
    }
}

async fn check_one(a: NetAdapter) -> NetCheck {
    let Some(c) = client_for(&a) else {
        return NetCheck { name: a.name, result: Err("couldn't use this adapter".into()) };
    };
    // 1. Reachability and latency.
    let t = std::time::Instant::now();
    let latency = match tokio::time::timeout(
        Duration::from_secs(8),
        c.get("http://connectivitycheck.gstatic.com/generate_204").send(),
    )
    .await
    {
        Ok(Ok(r)) if r.status().is_success() => t.elapsed().as_millis(),
        Ok(Ok(r)) => return NetCheck { name: a.name, result: Err(format!("HTTP {}", r.status())) },
        Ok(Err(e)) if e.is_connect() => {
            return NetCheck { name: a.name, result: Err("no internet on this network".into()) };
        }
        Ok(Err(e)) => return NetCheck { name: a.name, result: Err(e.to_string()) },
        Err(_) => return NetCheck { name: a.name, result: Err("timed out".into()) },
    };
    let mut stats = NetStats { latency_ms: latency, ..Default::default() };
    // 2. Public address (to spot two adapters sharing one internet connection).
    if let Ok(Ok(r)) = tokio::time::timeout(Duration::from_secs(6), c.get("https://api.ipify.org").send()).await {
        if let Ok(Ok(ip)) = tokio::time::timeout(Duration::from_secs(4), r.text()).await {
            let ip = ip.trim().to_string();
            if ip.parse::<IpAddr>().is_ok() {
                stats.public_ip = Some(ip);
            }
        }
    }
    // 3. A short speed sample (stops after ~4 s or 25 MB).
    if let Ok(Ok(r)) = tokio::time::timeout(
        Duration::from_secs(6),
        c.get("https://speed.cloudflare.com/__down?bytes=25000000").send(),
    )
    .await
    {
        use futures_util::StreamExt;
        let start = std::time::Instant::now();
        let mut got = 0u64;
        let mut s = r.bytes_stream();
        while start.elapsed() < Duration::from_secs(4) {
            match tokio::time::timeout(Duration::from_secs(2), s.next()).await {
                Ok(Some(Ok(b))) => got += b.len() as u64,
                _ => break,
            }
        }
        let secs = start.elapsed().as_secs_f64().max(0.2);
        if got > 0 {
            stats.mbps = Some(got as f64 * 8.0 / secs / 1_000_000.0);
        }
    }
    NetCheck { name: a.name, result: Ok(stats) }
}

/// Checks every adapter at the same time.
pub async fn check_all() -> Vec<NetCheck> {
    let tasks: Vec<_> = adapters().into_iter().map(|a| tokio::spawn(check_one(a))).collect();
    let mut out = vec![];
    for t in tasks {
        if let Ok(r) = t.await {
            out.push(r);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// Real-network check of this machine's adapters (needs internet).
    #[test]
    #[ignore]
    fn checks_real_adapters() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let r = rt.block_on(super::check_all());
        for c in &r {
            println!("{} => {:?}", c.name, c.result);
        }
        assert!(!r.is_empty());
    }
}
