pub mod archive;
pub mod kind;
pub mod ole;
pub mod pdf;
pub mod report;
pub mod script;
pub mod signature;

#[cfg(test)]
mod tests;

use kind::Kind;
use report::{Finding, Report, Severity};

pub const FULL_SCAN_LIMIT: usize = 64 * 1024 * 1024;
pub const HEAD_SCAN: usize = 8 * 1024 * 1024;

#[must_use]
pub fn inspect(name: &str, data: &[u8]) -> Report {
    let mut findings = Vec::new();
    let truncated = data.len() > FULL_SCAN_LIMIT;
    let view = data.get(..HEAD_SCAN.min(data.len())).unwrap_or(data);
    let view = if truncated { view } else { data };
    if truncated {
        findings.push(Finding::new(
            "partial_scan",
            Severity::Info,
            "file molto grande: analizzata solo la parte iniziale",
        ));
    }
    let kind = kind::detect(view, name);
    findings.extend(kind::mismatch(kind, name));
    findings.extend(signature::scan(view));
    match kind {
        Kind::Zip => findings.extend(archive::inspect(data)),
        Kind::Pdf => findings.extend(pdf::inspect(view)),
        Kind::Ole => findings.extend(ole::inspect(view)),
        Kind::Executable | Kind::Script | Kind::Text | Kind::Html => {
            findings.extend(script::inspect(view, kind));
        }
        _ => {}
    }
    if matches!(kind, Kind::Executable) {
        findings.push(Finding::new(
            "executable",
            Severity::Medium,
            "contiene codice eseguibile",
        ));
    }
    Report::new(name, kind, data.len(), findings)
}
