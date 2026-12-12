use crate::inventory::Disk;

#[must_use]
pub fn mem_total_mb(meminfo: &str) -> u64 {
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|kb| kb.parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

#[must_use]
pub fn df_disks(output: &str) -> Vec<Disk> {
    output.lines().skip(1).filter_map(df_line).collect()
}

fn df_line(line: &str) -> Option<Disk> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let total = fields.get(1)?.parse::<u64>().ok()?;
    let free = fields.get(3)?.parse::<u64>().ok()?;
    let path = fields.get(5)?;
    Some(Disk {
        path: (*path).to_owned(),
        total_mb: total / 1024,
        free_mb: free / 1024,
    })
}

#[must_use]
pub fn render_nodes<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut nodes: Vec<String> = names
        .filter(|n| {
            n.starts_with("renderD") && n.len() > 7 && n.bytes().skip(7).all(|b| b.is_ascii_digit())
        })
        .map(str::to_owned)
        .collect();
    nodes.sort();
    nodes
}
