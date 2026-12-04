use serde::Serialize;

use crate::error::{RemoteError, RemoteResult};

pub const MAX_COMMAND_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Read,
    Write,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Permissive,
    Ask,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Run,
    NeedConfirm,
}

impl Mode {
    pub fn parse(raw: &str) -> RemoteResult<Self> {
        match raw {
            "permissive" => Ok(Self::Permissive),
            "ask" => Ok(Self::Ask),
            "strict" => Ok(Self::Strict),
            _ => Err(RemoteError::Invalid("remote.invalid.mode")),
        }
    }
}

#[must_use]
pub const fn decide(mode: Mode, effect: Effect) -> Decision {
    match (mode, effect) {
        (Mode::Permissive, Effect::Read | Effect::Write) | (Mode::Ask, Effect::Read) => {
            Decision::Run
        }
        _ => Decision::NeedConfirm,
    }
}

const DESTRUCTIVE: [&str; 22] = [
    "rm", "rmdir", "dd", "mkfs", "wipefs", "shred", "truncate", "fdisk", "parted", "shutdown",
    "reboot", "halt", "poweroff", "init", "userdel", "deluser", "passwd", "iptables", "nft", "ufw",
    "format", "diskpart",
];
const READ: [&str; 34] = [
    "ls",
    "cat",
    "head",
    "tail",
    "grep",
    "find",
    "df",
    "du",
    "free",
    "uptime",
    "uname",
    "whoami",
    "id",
    "hostname",
    "date",
    "ss",
    "ps",
    "stat",
    "file",
    "which",
    "pwd",
    "wc",
    "dig",
    "nslookup",
    "ping",
    "lsblk",
    "nproc",
    "env",
    "echo",
    "printf",
    "test",
    "journalctl",
    "lscpu",
    "getent",
];
const PS_DESTRUCTIVE: [&str; 9] = [
    "remove-",
    "format-",
    "clear-",
    "stop-computer",
    "restart-computer",
    "uninstall-",
    "disable-",
    "reset-",
    "set-executionpolicy",
];
const PS_READ: [&str; 6] = [
    "get-",
    "test-",
    "select-",
    "measure-",
    "where-",
    "write-output",
];
const WRAPPERS: [&str; 15] = [
    "sudo", "doas", "nohup", "time", "command", "env", "xargs", "nice", "timeout", "exec",
    "ionice", "stdbuf", "watch", "setsid", "chroot",
];
const KEYWORDS: [&str; 8] = ["do", "then", "else", "elif", "if", "while", "until", "!"];
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "iex", "invoke-expression", "eval"];

fn name_of(token: &str) -> String {
    token
        .trim_matches(|c| matches!(c, '"' | '\'' | '(' | ')' | '{' | '}'))
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn is_destructive_name(base: &str) -> bool {
    DESTRUCTIVE.contains(&base)
        || base.starts_with("mkfs")
        || PS_DESTRUCTIVE.iter().any(|p| base.starts_with(p))
        || SHELLS.contains(&base)
}

fn unparsed_effect(command: &str) -> Effect {
    let crude = command
        .split([';', '|', '&', '\n', '`', '(', ')'])
        .filter(|part| !part.trim().is_empty() && !part.trim_start().starts_with('#'));
    let mut found = false;
    for part in crude {
        found |= segment_effect(part) == Effect::Destructive;
    }
    if found {
        Effect::Destructive
    } else {
        Effect::Write
    }
}

fn segments(command: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = command.chars().peekable();
    let mut prev = '\n';
    while let Some(c) = chars.next() {
        if quote.is_none() && c == '#' && prev.is_whitespace() {
            for skipped in chars.by_ref() {
                if skipped == '\n' {
                    out.push(std::mem::take(&mut current));
                    break;
                }
            }
            prev = '\n';
            continue;
        }
        prev = c;
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if q == '"' && (c == '`' || (c == '$' && chars.peek() == Some(&'('))) {
                    return None;
                }
                current.push(c);
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    current.push(c);
                }
                '`' | '>' | '<' => return None,
                '$' if chars.peek() == Some(&'(') => return None,
                ';' | '|' | '&' | '\n' => {
                    out.push(std::mem::take(&mut current));
                }
                _ => current.push(c),
            },
        }
    }
    out.push(current);
    out.retain(|s| !s.trim().is_empty());
    Some(out)
}

fn verb(segment: &str) -> (String, Vec<String>, bool) {
    let tokens: Vec<String> = segment
        .split_whitespace()
        .map(|t| {
            t.trim_matches(|c| matches!(c, '"' | '\'' | '(' | ')' | '{' | '}'))
                .to_owned()
        })
        .filter(|t| !t.is_empty())
        .collect();
    let mut iter = tokens.into_iter().peekable();
    let mut wrapped = false;
    let mut last_wrapper = String::new();
    while let Some(token) = iter.peek() {
        let lowered = name_of(token);
        if KEYWORDS.contains(&lowered.as_str()) || (token.contains('=') && !token.starts_with('-'))
        {
            iter.next();
        } else if WRAPPERS.contains(&lowered.as_str()) {
            wrapped = true;
            last_wrapper = lowered;
            iter.next();
        } else if wrapped && token.starts_with('-') {
            iter.next();
        } else {
            break;
        }
    }
    let first = iter.next().unwrap_or_default();
    let base = if first.is_empty() {
        last_wrapper
    } else {
        name_of(&first)
    };
    (base, iter.collect(), wrapped)
}

fn segment_effect(segment: &str) -> Effect {
    let (base, args, wrapped) = verb(segment);
    if base.is_empty() {
        return Effect::Write;
    }
    if is_destructive_name(&base)
        || (wrapped && args.iter().any(|a| is_destructive_name(&name_of(a))))
    {
        return Effect::Destructive;
    }
    if base == "systemctl" || base == "service" {
        let reads = args.iter().any(|a| {
            matches!(
                a.as_str(),
                "status" | "is-active" | "is-enabled" | "list-units" | "list-timers" | "show"
            )
        });
        return if reads { Effect::Read } else { Effect::Write };
    }
    if base == "git" || base == "docker" {
        let reads = args.first().is_some_and(|a| {
            matches!(
                a.as_str(),
                "status" | "log" | "diff" | "ps" | "images" | "logs" | "inspect" | "version"
            )
        });
        return if reads { Effect::Read } else { Effect::Write };
    }
    if READ.contains(&base.as_str()) || PS_READ.iter().any(|p| base.starts_with(p)) {
        if base == "find"
            && args
                .iter()
                .any(|a| matches!(a.as_str(), "-delete" | "-exec" | "-execdir"))
        {
            return Effect::Destructive;
        }
        return Effect::Read;
    }
    Effect::Write
}

pub fn classify(command: &str) -> RemoteResult<Effect> {
    if command.trim().is_empty() || command.len() > MAX_COMMAND_BYTES || command.contains('\0') {
        return Err(RemoteError::Invalid("remote.invalid.command"));
    }
    let Some(parts) = segments(command) else {
        return Ok(unparsed_effect(command));
    };
    let mut worst = Effect::Read;
    let mut count = 0_usize;
    for part in &parts {
        worst = worst.max(segment_effect(part));
        count = count.saturating_add(1);
    }
    let piped_to_shell = parts.iter().skip(1).any(|p| {
        matches!(
            verb(p).0.as_str(),
            "sh" | "bash" | "zsh" | "python" | "python3" | "perl" | "iex" | "eval"
        )
    });
    if piped_to_shell {
        worst = Effect::Destructive;
    }
    if count == 0 {
        return Ok(Effect::Write);
    }
    Ok(worst)
}
