use crate::error::{ForgeError, ForgeResult};

#[must_use]
pub fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

#[must_use]
pub fn xml(text: &str) -> String {
    html(text)
}

fn clean(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 2048
        && value.chars().all(|c| {
            !c.is_control()
                && !c.is_whitespace()
                && !matches!(c, '"' | '\'' | '<' | '>' | '`' | '\\')
        })
}

#[must_use]
pub fn slug_ok(slug: &str) -> bool {
    (1..=64).contains(&slug.len())
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
}

#[must_use]
pub fn https_host_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty()
        && !host.contains('@')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
}

pub fn link(href: &str, pages: &[String]) -> ForgeResult<String> {
    if !clean(href) {
        return Err(ForgeError::Invalid("link"));
    }
    if let Some(anchor) = href.strip_prefix('#') {
        return if slug_ok(anchor) {
            Ok(href.to_owned())
        } else {
            Err(ForgeError::Invalid("link_anchor"))
        };
    }
    if let Some(page) = href.strip_suffix(".html") {
        return if pages.iter().any(|p| p == page) {
            Ok(href.to_owned())
        } else {
            Err(ForgeError::Invalid("link_page"))
        };
    }
    if let Some(address) = href.strip_prefix("mailto:") {
        return if email_ok(address) {
            Ok(href.to_owned())
        } else {
            Err(ForgeError::Invalid("link_mail"))
        };
    }
    if let Some(number) = href.strip_prefix("tel:") {
        return if phone_ok(number) {
            Ok(href.to_owned())
        } else {
            Err(ForgeError::Invalid("link_phone"))
        };
    }
    if https_host_ok(href) {
        return Ok(href.to_owned());
    }
    Err(ForgeError::Invalid("link_scheme"))
}

pub fn image(src: &str) -> ForgeResult<String> {
    if !clean(src) {
        return Err(ForgeError::Invalid("image"));
    }
    if https_host_ok(src) {
        return Ok(src.to_owned());
    }
    let Some(name) = src.strip_prefix("assets/") else {
        return Err(ForgeError::Invalid("image_source"));
    };
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return Err(ForgeError::Invalid("image_source"));
    };
    let stem_ok = (1..=64).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if stem_ok && matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "avif" | "svg") {
        Ok(src.to_owned())
    } else {
        Err(ForgeError::Invalid("image_source"))
    }
}

#[must_use]
pub fn email_ok(address: &str) -> bool {
    let Some((user, domain)) = address.split_once('@') else {
        return false;
    };
    (1..=64).contains(&user.len())
        && (3..=190).contains(&domain.len())
        && domain.contains('.')
        && user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
        && domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

#[must_use]
pub fn phone_ok(number: &str) -> bool {
    let digits = number.bytes().filter(u8::is_ascii_digit).count();
    (6..=20).contains(&digits)
        && number
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b' ' | b'.'))
}

pub fn color(value: &str) -> ForgeResult<String> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(ForgeError::Invalid("color"));
    };
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(format!("#{}", hex.to_ascii_lowercase()))
    } else {
        Err(ForgeError::Invalid("color"))
    }
}
