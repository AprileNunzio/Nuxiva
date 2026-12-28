use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use solar_domain::{Entropy, SolarError, SolarResult};

pub fn atomic_write(path: &Path, bytes: &[u8], entropy: &dyn Entropy) -> SolarResult<()> {
    let parent = path
        .parent()
        .ok_or(SolarError::invalid("solar.error.path.no_parent"))?;
    let mut tag = [0u8; 8];
    entropy.fill(&mut tag)?;
    let suffix = tag.iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    });
    let tmp = parent.join(format!(".solar-tmp-{suffix}"));
    let outcome = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    match outcome {
        Ok(()) => Ok(()),
        Err(e) => {
            let cleanup = fs::remove_file(&tmp);
            let err = SolarError::io("solar.error.fs.write", &e);
            match cleanup {
                Ok(()) => Err(err),
                Err(c) if c.kind() == std::io::ErrorKind::NotFound => Err(err),
                Err(c) => Err(err.with_detail(format!("{e}; cleanup: {c}"))),
            }
        }
    }
}
