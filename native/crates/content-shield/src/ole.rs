use crate::report::{Finding, Severity};

fn wide(text: &str) -> Vec<u8> {
    text.bytes().flat_map(|b| [b, 0]).collect()
}

fn contains(data: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && data.windows(needle.len()).any(|w| w == needle)
}

fn has_text(data: &[u8], text: &str) -> bool {
    contains(data, text.as_bytes()) || contains(data, &wide(text))
}

const AUTO: &[&str] = &[
    "AutoOpen",
    "Auto_Open",
    "AutoExec",
    "Document_Open",
    "Workbook_Open",
    "AutoClose",
];
const DROPPERS: &[&str] = &[
    "Shell",
    "WScript.Shell",
    "URLDownloadToFile",
    "CreateObject",
    "powershell",
];

#[must_use]
pub fn inspect(data: &[u8]) -> Vec<Finding> {
    let mut out = Vec::new();
    if !has_text(data, "_VBA_PROJECT") && !has_text(data, "VBA") {
        return out;
    }
    out.push(Finding::new(
        "office_macros",
        Severity::High,
        "il documento contiene macro",
    ));
    let auto = AUTO.iter().any(|name| has_text(data, name));
    let dropper = DROPPERS.iter().any(|name| has_text(data, name));
    if auto && dropper {
        out.push(Finding::new(
            "macro_autorun_dropper",
            Severity::Critical,
            "macro che parte da sola e può avviare programmi o scaricare file",
        ));
    } else if auto {
        out.push(Finding::new(
            "macro_autorun",
            Severity::High,
            "macro che parte da sola all'apertura",
        ));
    }
    out
}
