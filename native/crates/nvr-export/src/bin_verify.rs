use std::path::Path;
use std::process::ExitCode;

use nuxiva_nvr_export::bundle::{parse_public_key, verify_dir};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, key] = args.as_slice() else {
        eprintln!("usage: nuxiva-nvr-verify <export-dir> <public-key-hex>");
        return ExitCode::from(2);
    };
    let outcome = parse_public_key(key).and_then(|k| verify_dir(Path::new(dir), &k));
    match outcome {
        Ok(manifest) => {
            println!(
                "OK camera={} segments={} from={} to={}",
                manifest.camera,
                manifest.segments.len(),
                manifest.from_ms,
                manifest.to_ms
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("FAIL {e:?}");
            ExitCode::from(1)
        }
    }
}
