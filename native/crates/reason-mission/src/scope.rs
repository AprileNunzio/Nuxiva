pub const MAX_PATH_BYTES: usize = 512;

#[must_use]
pub fn normalize(path: &str) -> Option<String> {
    if path.is_empty()
        || path.len() > MAX_PATH_BYTES
        || path.chars().any(char::is_control)
        || path.contains('\\')
    {
        return None;
    }
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            other => parts.push(other),
        }
    }
    if parts.is_empty() && !absolute {
        return None;
    }
    let joined = parts.join("/");
    Some(if absolute {
        format!("/{joined}")
    } else {
        joined
    })
}

#[must_use]
pub fn inside(path: &str, root: &str) -> bool {
    let (Some(path), Some(root)) = (normalize(path), normalize(root)) else {
        return false;
    };
    if root == "/" {
        return path.starts_with('/');
    }
    path == root
        || path
            .strip_prefix(root.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
}
