#![allow(clippy::case_sensitive_file_extension_comparisons)]

use crate::report::{Finding, Severity};

const EOCD: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
const CENTRAL: [u8; 4] = [0x50, 0x4B, 0x01, 0x02];
const MAX_ENTRIES: usize = 20_000;
const MAX_TOTAL: u64 = 4 * 1024 * 1024 * 1024;
const MAX_RATIO: u64 = 1000;

const ACTIVE: &[&str] = &[
    ".exe", ".dll", ".scr", ".bat", ".cmd", ".vbs", ".js", ".jse", ".hta", ".lnk", ".ps1", ".jar",
    ".msi", ".com",
];

fn le16(data: &[u8], at: usize) -> Option<usize> {
    let end = at.checked_add(2)?;
    let slice = data.get(at..end)?;
    Some(usize::from(u16::from_le_bytes([
        *slice.first()?,
        *slice.get(1)?,
    ])))
}

fn le32(data: &[u8], at: usize) -> Option<u64> {
    let end = at.checked_add(4)?;
    let slice = data.get(at..end)?;
    Some(u64::from(u32::from_le_bytes([
        *slice.first()?,
        *slice.get(1)?,
        *slice.get(2)?,
        *slice.get(3)?,
    ])))
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    let start = data.len().saturating_sub(65_557);
    let tail = data.get(start..)?;
    let at = tail.windows(4).rposition(|w| w == EOCD)?;
    start.checked_add(at)
}

struct Entry {
    name: String,
    packed: u64,
    unpacked: u64,
    encrypted: bool,
}

fn entries(data: &[u8]) -> Option<Vec<Entry>> {
    let eocd = find_eocd(data)?;
    let count = le16(data, eocd.checked_add(10)?)?;
    let mut at = usize::try_from(le32(data, eocd.checked_add(16)?)?).ok()?;
    let mut out = Vec::new();
    for _ in 0..count.min(MAX_ENTRIES.saturating_add(1)) {
        if data.get(at..at.checked_add(4)?)? != CENTRAL {
            return None;
        }
        let flags = le16(data, at.checked_add(8)?)?;
        let packed = le32(data, at.checked_add(20)?)?;
        let unpacked = le32(data, at.checked_add(24)?)?;
        let name_len = le16(data, at.checked_add(28)?)?;
        let extra = le16(data, at.checked_add(30)?)?;
        let comment = le16(data, at.checked_add(32)?)?;
        let name_at = at.checked_add(46)?;
        let raw = data.get(name_at..name_at.checked_add(name_len)?)?;
        out.push(Entry {
            name: String::from_utf8_lossy(raw).to_ascii_lowercase(),
            packed,
            unpacked,
            encrypted: flags & 1 != 0,
        });
        at = name_at
            .checked_add(name_len)?
            .checked_add(extra)?
            .checked_add(comment)?;
    }
    Some(out)
}

fn names(list: &[Entry], findings: &mut Vec<Finding>) {
    let macro_file =
        |n: &str| n.ends_with("vbaproject.bin") || n.contains("/macros/") || n.ends_with(".bas");
    if list.iter().any(|e| macro_file(&e.name)) {
        findings.push(Finding::new(
            "office_macros",
            Severity::High,
            "il documento contiene macro",
        ));
    }
    if list
        .iter()
        .any(|e| e.name.contains("/activex/") || e.name.contains("oleobject"))
    {
        findings.push(Finding::new(
            "office_active_objects",
            Severity::Medium,
            "il documento contiene oggetti attivi incorporati",
        ));
    }
    if list
        .iter()
        .any(|e| e.name.contains("..") || e.name.starts_with('/') || e.name.contains(":\\"))
    {
        findings.push(Finding::new(
            "path_traversal",
            Severity::Critical,
            "percorsi che escono dalla cartella di estrazione",
        ));
    }
    if list
        .iter()
        .any(|e| ACTIVE.iter().any(|ext| e.name.ends_with(ext)))
    {
        findings.push(Finding::new(
            "archive_executables",
            Severity::Medium,
            "l'archivio contiene programmi o script eseguibili",
        ));
    }
    if list
        .iter()
        .any(|e| e.name.ends_with(".apk") || e.name.ends_with("classes.dex"))
    {
        findings.push(Finding::new(
            "archive_app_package",
            Severity::Low,
            "contiene un pacchetto applicativo",
        ));
    }
    if list.iter().any(|e| e.encrypted) {
        findings.push(Finding::new(
            "encrypted_entries",
            Severity::Medium,
            "contiene file cifrati che non si possono controllare",
        ));
    }
}

#[must_use]
pub fn inspect(data: &[u8]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Some(list) = entries(data) else {
        findings.push(Finding::new(
            "archive_unreadable",
            Severity::Medium,
            "archivio danneggiato o non standard",
        ));
        return findings;
    };
    if list.len() > MAX_ENTRIES {
        findings.push(Finding::new(
            "archive_bomb",
            Severity::Critical,
            "numero di file fuori da ogni limite ragionevole",
        ));
        return findings;
    }
    let packed: u64 = list.iter().map(|e| e.packed).fold(0, u64::saturating_add);
    let unpacked: u64 = list.iter().map(|e| e.unpacked).fold(0, u64::saturating_add);
    if unpacked > MAX_TOTAL
        || (unpacked > 100 * 1024 * 1024
            && unpacked
                .checked_div(packed.max(1))
                .is_some_and(|ratio| ratio > MAX_RATIO))
    {
        findings.push(Finding::new(
            "archive_bomb",
            Severity::Critical,
            "si espande in una quantità di dati sproporzionata",
        ));
    }
    names(&list, &mut findings);
    findings
}
