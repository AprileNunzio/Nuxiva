use solar_domain::{Label, SolarError, SolarResult};

const MAX_FILES: usize = 64;
const MAX_BYTES: usize = 256 << 10;

pub trait Sink {
    fn write(&mut self, path: &str, bytes: &[u8]) -> SolarResult<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skeleton {
    pub files: Vec<(String, String)>,
}

impl Skeleton {
    #[must_use]
    pub fn from_static(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(p, c)| ((*p).to_owned(), (*c).to_owned()))
                .collect(),
        }
    }
}

fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && !path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
}

pub fn instantiate(skeleton: &Skeleton, name: &Label, sink: &mut dyn Sink) -> SolarResult<usize> {
    if skeleton.files.len() > MAX_FILES {
        return Err(SolarError::limit("solar.error.template.files"));
    }
    let slug = name.slug();
    let mut total = 0usize;
    for (path, content) in &skeleton.files {
        if !safe_path(path) {
            return Err(SolarError::denied("solar.error.template.path"));
        }
        let rendered = content
            .replace("{{slug}}", &slug)
            .replace("{{name}}", name.as_str());
        total = total.saturating_add(rendered.len());
        if total > MAX_BYTES {
            return Err(SolarError::limit("solar.error.template.bytes"));
        }
        sink.write(path, rendered.as_bytes())?;
    }
    Ok(skeleton.files.len())
}
