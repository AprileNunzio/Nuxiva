use crate::report::{Finding, Severity};

fn eicar() -> Vec<u8> {
    [
        "X5O!P%@AP[4\\PZX54(P^)7CC)7}$",
        "EICAR-STANDARD-ANTIVIRUS-TEST-FILE",
        "!$H+H*",
    ]
    .concat()
    .into_bytes()
}

fn contains(data: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && data.windows(needle.len()).any(|window| window == needle)
}

#[must_use]
pub fn scan(data: &[u8]) -> Vec<Finding> {
    let mut out = Vec::new();
    if contains(data, &eicar()) {
        out.push(Finding::new(
            "eicar_test_signature",
            Severity::Critical,
            "firma standard di prova degli antivirus",
        ));
    }
    out
}
