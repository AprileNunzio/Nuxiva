use serde::Serialize;

use crate::report::{Finding, Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Executable,
    Script,
    Zip,
    Pdf,
    Ole,
    Html,
    Image,
    Media,
    Text,
    Other,
}

fn starts(data: &[u8], prefix: &[u8]) -> bool {
    data.get(..prefix.len()).is_some_and(|head| head == prefix)
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

fn looks_textual(data: &[u8]) -> bool {
    let sample = data.get(..data.len().min(4096)).unwrap_or(data);
    !sample.is_empty()
        && sample
            .iter()
            .all(|b| matches!(b, 9 | 10 | 13 | 32..=126 | 128..=255))
}

const SCRIPT_EXTENSIONS: &[&str] = &[
    "sh", "bash", "ps1", "psm1", "bat", "cmd", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta",
    "py", "pl", "rb", "php",
];

#[must_use]
pub fn detect(data: &[u8], name: &str) -> Kind {
    if starts(data, b"MZ")
        || starts(data, b"\x7fELF")
        || starts(data, &[0xCF, 0xFA, 0xED, 0xFE])
        || starts(data, &[0xCE, 0xFA, 0xED, 0xFE])
        || starts(data, &[0xCA, 0xFE, 0xBA, 0xBE])
        || starts(data, &[0x4C, 0x00, 0x00, 0x00, 0x01, 0x14, 0x02, 0x00])
    {
        return Kind::Executable;
    }
    if starts(data, b"PK\x03\x04") || starts(data, b"PK\x05\x06") {
        return Kind::Zip;
    }
    if data
        .get(..1024.min(data.len()))
        .is_some_and(|head| head.windows(5).any(|w| w == b"%PDF-"))
    {
        return Kind::Pdf;
    }
    if starts(data, &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return Kind::Ole;
    }
    if starts(data, b"\x89PNG")
        || starts(data, b"\xff\xd8\xff")
        || starts(data, b"GIF8")
        || starts(data, b"RIFF")
    {
        return Kind::Image;
    }
    if starts(data, b"\x1a\x45\xdf\xa3")
        || data.get(4..8) == Some(b"ftyp")
        || starts(data, b"ID3")
        || starts(data, b"OggS")
        || starts(data, b"fLaC")
    {
        return Kind::Media;
    }
    if starts(data, b"#!")
        || SCRIPT_EXTENSIONS.contains(&extension(name).as_str()) && looks_textual(data)
    {
        return Kind::Script;
    }
    let lower: Vec<u8> = data
        .get(..512.min(data.len()))
        .unwrap_or(data)
        .to_ascii_lowercase();
    if lower.windows(5).any(|w| w == b"<html") || lower.windows(9).any(|w| w == b"<!doctype") {
        return Kind::Html;
    }
    if looks_textual(data) {
        return Kind::Text;
    }
    Kind::Other
}

const DOCUMENT_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "pdf", "txt", "csv", "doc", "docx", "xls", "xlsx",
    "ppt", "pptx", "odt", "ods", "mp3", "mp4", "wav", "mkv", "json", "md",
];
const ACTIVE_EXTENSIONS: &[&str] = &[
    "exe", "dll", "scr", "com", "msi", "bat", "cmd", "vbs", "vbe", "js", "jse", "wsf", "hta",
    "lnk", "ps1", "jar", "apk", "pif",
];

#[must_use]
pub fn mismatch(kind: Kind, name: &str) -> Vec<Finding> {
    let ext = extension(name);
    let mut out = Vec::new();
    if kind == Kind::Executable && DOCUMENT_EXTENSIONS.contains(&ext.as_str()) {
        out.push(Finding::new(
            "disguised_executable",
            Severity::Critical,
            "un programma eseguibile si spaccia per un documento o un'immagine",
        ));
    }
    if ACTIVE_EXTENSIONS.contains(&ext.as_str()) {
        out.push(Finding::new(
            "active_extension",
            Severity::Medium,
            "il tipo di file può eseguire codice",
        ));
    }
    let double: Vec<&str> = name.rsplit('.').take(3).collect();
    if double.len() == 3
        && ACTIVE_EXTENSIONS.contains(&ext.as_str())
        && double
            .get(1)
            .is_some_and(|mid| DOCUMENT_EXTENSIONS.contains(mid))
    {
        out.push(Finding::new(
            "double_extension",
            Severity::High,
            "doppia estensione che nasconde un file eseguibile",
        ));
    }
    if matches!(kind, Kind::Image | Kind::Media) && ACTIVE_EXTENSIONS.contains(&ext.as_str()) {
        out.push(Finding::new(
            "type_mismatch",
            Severity::High,
            "contenuto e estensione non corrispondono",
        ));
    }
    out
}
