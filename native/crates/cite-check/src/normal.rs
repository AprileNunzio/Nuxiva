pub fn fold(c: char) -> Option<char> {
    let mapped = match c {
        '\u{2018}' | '\u{2019}' | '\u{201B}' | '\u{2032}' | '`' | '\u{B4}' => '\'',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    };
    if mapped.is_alphanumeric() {
        Some(mapped)
    } else {
        None
    }
}

pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        let lowered = c.to_lowercase().next().unwrap_or(c);
        match fold(lowered) {
            Some(kept) => current.push(kept),
            None => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub fn joined(words: &[String]) -> String {
    let mut out = String::with_capacity(words.iter().map(|w| w.len().saturating_add(1)).sum());
    out.push(' ');
    for word in words {
        out.push_str(word);
        out.push(' ');
    }
    out
}
