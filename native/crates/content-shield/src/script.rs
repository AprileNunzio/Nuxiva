use crate::kind::Kind;
use crate::report::{Finding, Severity};

const STRONG: &[(&str, &str)] = &[
    ("frombase64string", "script che decodifica comandi nascosti"),
    ("downloadstring", "script che scarica ed esegue codice"),
    ("invoke-expression", "script che esegue testo come comando"),
    ("wscript.shell", "script che avvia programmi di sistema"),
    ("eval(unescape", "script offuscato"),
    ("eval(atob", "script offuscato"),
    ("base64 -d | sh", "comando che esegue codice decodificato"),
    ("base64 -d | bash", "comando che esegue codice decodificato"),
    ("| sh -c", "comando che esegue codice scaricato"),
    ("/dev/tcp/", "connessione remota nascosta (reverse shell)"),
    ("nc -e", "connessione remota nascosta (reverse shell)"),
    ("-encodedcommand", "comando PowerShell codificato"),
    ("-windowstyle hidden", "esecuzione nascosta"),
];

fn lowered(data: &[u8]) -> String {
    String::from_utf8_lossy(data).to_ascii_lowercase()
}

fn fetch_and_run(text: &str) -> bool {
    let pipes = ["| sh", "| bash", "|sh", "|bash", "| python", "| perl"];
    (text.contains("curl ") || text.contains("wget ")) && pipes.iter().any(|p| text.contains(p))
}

#[must_use]
pub fn inspect(data: &[u8], kind: Kind) -> Vec<Finding> {
    if kind == Kind::Executable {
        return Vec::new();
    }
    let text = lowered(data);
    let mut out = Vec::new();
    let hits: Vec<&(&str, &str)> = STRONG
        .iter()
        .filter(|(needle, _)| text.contains(needle))
        .collect();
    for (_, detail) in &hits {
        out.push(Finding::new(
            "script_suspicious_code",
            Severity::Medium,
            detail,
        ));
    }
    if fetch_and_run(&text) {
        out.push(Finding::new(
            "script_fetch_and_run",
            Severity::High,
            "scarica ed esegue codice da Internet",
        ));
    }
    if hits.len() >= 3 {
        out.push(Finding::new(
            "script_malware_pattern",
            Severity::High,
            "più tecniche di attacco combinate",
        ));
    }
    if kind == Kind::Html
        && (text.contains("<iframe") && text.contains("display:none")
            || text.contains("document.write(unescape"))
    {
        out.push(Finding::new(
            "html_hidden_injection",
            Severity::High,
            "pagina con contenuti nascosti iniettati",
        ));
    }
    out
}
