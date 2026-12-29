use serde_json::{Value, json};

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn first_number(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse().ok()
}

fn meminfo_kib(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.strip_prefix(key))
        .and_then(|rest| rest.trim_start_matches(':').split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

#[must_use]
pub fn snapshot() -> Value {
    let uptime = read("/proc/uptime").and_then(|t| first_number(&t));
    let load = read("/proc/loadavg").and_then(|t| first_number(&t));
    let mem = read("/proc/meminfo");
    let total = mem.as_deref().and_then(|m| meminfo_kib(m, "MemTotal"));
    let available = mem.as_deref().and_then(|m| meminfo_kib(m, "MemAvailable"));
    json!({
        "os": std::env::consts::OS,
        "uptime_s": uptime,
        "load1": load,
        "mem_total_kib": total,
        "mem_available_kib": available,
    })
}
