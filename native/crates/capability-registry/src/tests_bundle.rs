use std::path::{Path, PathBuf};

use crate::{Registry, RegistryError, bundle_files};

const ONE: &str = r#"{"schema":1,"capabilities":[{"id":"alpha","version":1,"origin":"local","summary":"Read the alpha value.","inputs":[],"output":"text","effects":["read"],"reversible":true,"min_role":"family","nodes":["server"]}]}"#;
const TWO: &str = r#"{"schema":1,"capabilities":[{"id":"beta","version":1,"origin":"local","summary":"Read the beta value.","inputs":[],"output":"text","effects":["read"],"reversible":true,"min_role":"family","nodes":["server"]}]}"#;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("capreg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("area")).expect("mkdir");
    dir
}

fn shipped_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts/capabilities")
}

#[test]
fn bundle_merges_every_file_in_sorted_order() {
    let dir = scratch("merge");
    std::fs::write(dir.join("area/b.json"), TWO).expect("write");
    std::fs::write(dir.join("a.json"), ONE).expect("write");
    std::fs::write(dir.join("area/notes.txt"), "x").expect("write");
    let files = bundle_files(&dir).expect("files");
    assert_eq!(files.len(), 2);
    assert!(files[0] < files[1]);
    let registry = Registry::from_path(&dir).expect("load");
    assert_eq!(registry.ids().collect::<Vec<_>>(), vec!["alpha", "beta"]);
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn bundle_rejects_the_same_id_in_two_files() {
    let dir = scratch("dup");
    std::fs::write(dir.join("a.json"), ONE).expect("write");
    std::fs::write(dir.join("area/a.json"), ONE).expect("write");
    assert!(
        matches!(Registry::from_path(&dir), Err(RegistryError::Duplicate(id)) if id == "alpha")
    );
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn bundle_rejects_broken_files_and_missing_paths() {
    let dir = scratch("broken");
    std::fs::write(dir.join("a.json"), ONE).expect("write");
    std::fs::write(dir.join("area/z.json"), "not json").expect("write");
    assert!(Registry::from_path(&dir).is_err());
    assert!(Registry::from_path(&dir.join("missing")).is_err());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn bundle_refuses_symlinks() {
    let dir = scratch("link");
    std::fs::write(dir.join("a.json"), ONE).expect("write");
    std::os::unix::fs::symlink(dir.join("a.json"), dir.join("area/b.json")).expect("link");
    assert!(matches!(
        Registry::from_path(&dir),
        Err(RegistryError::Invalid("bundle_symlink"))
    ));
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn single_file_path_still_loads() {
    let dir = scratch("single");
    std::fs::write(dir.join("a.json"), ONE).expect("write");
    assert_eq!(
        Registry::from_path(&dir.join("a.json"))
            .expect("load")
            .len(),
        1
    );
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn shipped_bundle_files_stay_under_the_line_limit() {
    for file in bundle_files(&shipped_root()).expect("files") {
        let text = std::fs::read_to_string(&file).expect("read");
        assert!(text.lines().count() <= 500, "{}", file.display());
    }
}
