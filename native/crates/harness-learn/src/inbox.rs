use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use harness_core::{Candidate, Component, HarnessError, HarnessResult, Op};
use serde::Serialize;

pub const MAX_BATCH: usize = 16;
pub const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_IDENTIFIER: usize = 64;

#[derive(Serialize)]
struct Item<'a> {
    domain: &'a str,
    component: Component,
    name: &'a str,
    op: &'static str,
    content: Option<&'a str>,
    rationale: &'a str,
}

#[derive(Serialize)]
struct Batch<'a> {
    items: Vec<Item<'a>>,
}

fn identifier_ok(text: &str) -> bool {
    let mut bytes = text.bytes();
    let first_ok = bytes
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    first_ok
        && text.len() <= MAX_IDENTIFIER
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

fn fail(message: &str) -> HarnessError {
    HarnessError::Store(message.to_owned())
}

pub fn render(domain: &str, candidates: &[Candidate]) -> HarnessResult<(Vec<String>, usize)> {
    if !identifier_ok(domain) {
        return Err(HarnessError::InvalidName);
    }
    let mut items: Vec<Item<'_>> = Vec::new();
    let mut skipped = 0usize;
    for candidate in candidates {
        for edit in &candidate.edits {
            if !identifier_ok(&edit.name) || edit.validate().is_err() {
                skipped = skipped.saturating_add(1);
                continue;
            }
            let (op, content) = match &edit.op {
                Op::Set { content } => ("set", Some(content.as_str())),
                Op::Remove => ("remove", None),
            };
            items.push(Item {
                domain,
                component: edit.component,
                name: &edit.name,
                op,
                content,
                rationale: &edit.rationale,
            });
        }
    }
    let mut documents = Vec::new();
    let mut iter = items.into_iter().peekable();
    while iter.peek().is_some() {
        let batch = Batch {
            items: iter.by_ref().take(MAX_BATCH).collect(),
        };
        let document = serde_json::to_string(&batch).map_err(|_| HarnessError::Parse)?;
        if document.len() > MAX_FILE_BYTES {
            skipped = skipped.saturating_add(batch.items.len());
            continue;
        }
        documents.push(document);
    }
    Ok((documents, skipped))
}

pub fn deliver(
    dir: &Path,
    domain: &str,
    candidates: &[Candidate],
) -> HarnessResult<(usize, usize)> {
    if !dir.is_absolute() {
        return Err(fail("inbox path must be absolute"));
    }
    let meta = fs::symlink_metadata(dir).map_err(|_| fail("inbox unavailable"))?;
    if !meta.is_dir() {
        return Err(fail("inbox is not a directory"));
    }
    let (documents, skipped) = render(domain, candidates)?;
    let mut written = 0usize;
    for document in documents {
        let stem: String = blake3::hash(document.as_bytes())
            .to_hex()
            .chars()
            .take(32)
            .collect();
        let target = dir.join(format!("{stem}.json"));
        if fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        let temporary = dir.join(format!(".tmp-{stem}"));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|_| fail("inbox write failed"))?;
        let result = file
            .write_all(document.as_bytes())
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::rename(&temporary, &target));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
            return Err(fail("inbox write failed"));
        }
        written = written.saturating_add(1);
    }
    Ok((written, skipped))
}
