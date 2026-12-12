use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, Copy)]
pub struct Element<'a> {
    pub attrs: &'a str,
    pub inner: &'a str,
}

pub fn guard(xml: &str) -> CamResult<()> {
    let upper = xml.to_ascii_uppercase();
    if upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") {
        Err(CamError::BadResponse)
    } else {
        Ok(())
    }
}

fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, tail)| tail)
}

fn tag_at(xml: &str, start: usize) -> Option<(&str, &str, usize, bool)> {
    let rest = xml.get(start.saturating_add(1)..)?;
    let close = rest.find('>')?;
    let raw = rest.get(..close)?;
    let end = start.saturating_add(close).saturating_add(2);
    let self_closing = raw.ends_with('/');
    let body = raw.trim_end_matches('/');
    let split = body.find(char::is_whitespace).unwrap_or(body.len());
    let name = body.get(..split)?;
    let attrs = body.get(split..).unwrap_or("");
    Some((name, attrs, end, self_closing))
}

#[must_use]
pub fn find_all<'a>(xml: &'a str, wanted: &str) -> Vec<Element<'a>> {
    let mut found = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = xml.get(cursor..).and_then(|s| s.find('<')) {
        let start = cursor.saturating_add(offset);
        cursor = start.saturating_add(1);
        let Some((name, attrs, end, self_closing)) = tag_at(xml, start) else {
            break;
        };
        if name.starts_with(['/', '?', '!']) || local(name) != wanted {
            continue;
        }
        if self_closing {
            found.push(Element { attrs, inner: "" });
            continue;
        }
        if let Some(inner_end) = matching_close(xml, end, wanted) {
            found.push(Element {
                attrs,
                inner: xml.get(end..inner_end).unwrap_or(""),
            });
            cursor = end;
        }
    }
    found
}

fn matching_close(xml: &str, from: usize, wanted: &str) -> Option<usize> {
    let mut depth = 1_u32;
    let mut cursor = from;
    while let Some(offset) = xml.get(cursor..).and_then(|s| s.find('<')) {
        let start = cursor.saturating_add(offset);
        let (name, _, end, self_closing) = tag_at(xml, start)?;
        cursor = end;
        if let Some(closing) = name.strip_prefix('/') {
            if local(closing) == wanted {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(start);
                }
            }
        } else if !self_closing && !name.starts_with(['?', '!']) && local(name) == wanted {
            depth = depth.saturating_add(1);
        }
    }
    None
}

#[must_use]
pub fn first<'a>(xml: &'a str, wanted: &str) -> Option<Element<'a>> {
    find_all(xml, wanted).into_iter().next()
}

#[must_use]
pub fn text(xml: &str, wanted: &str) -> Option<String> {
    first(xml, wanted).map(|e| decode(e.inner.trim()))
}

#[must_use]
pub fn attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let mut from = 0;
    while let Some(offset) = attrs.get(from..).and_then(|s| s.find(&needle)) {
        let at = from.saturating_add(offset);
        let boundary = at == 0
            || attrs
                .get(..at)
                .is_some_and(|h| h.ends_with(char::is_whitespace));
        let value = attrs.get(at.saturating_add(needle.len())..)?;
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        if boundary {
            let body = value.get(1..)?;
            let close = body.find(quote)?;
            return body.get(..close).map(decode);
        }
        from = at.saturating_add(needle.len());
    }
    None
}

#[must_use]
pub fn decode(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[must_use]
pub fn escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
