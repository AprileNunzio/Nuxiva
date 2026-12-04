use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{LearnError, LearnResult, StoreError};
use crate::manifest::{Manifest, path_ok};
use crate::writer::{Outcome, Receipt, Store, apply, undo};

#[derive(Debug)]
pub struct GitStore {
    root: PathBuf,
}

impl GitStore {
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        let meta = fs::symlink_metadata(root).map_err(|_| StoreError)?;
        if !meta.is_dir() {
            return Err(StoreError);
        }
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    pub fn init(root: &Path) -> Result<Self, StoreError> {
        fs::create_dir_all(root).map_err(|_| StoreError)?;
        let store = Self::open(root)?;
        if !store.versioned() {
            store.git(&["init", "-q"])?;
            store.git(&[
                "commit",
                "-q",
                "--allow-empty",
                "--no-verify",
                "-m",
                "learning: start",
            ])?;
        }
        Ok(store)
    }

    fn git(&self, args: &[&str]) -> Result<(), StoreError> {
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
            ])
            .args([
                "-c",
                "user.name=nuxiva",
                "-c",
                "user.email=nuxiva@localhost",
            ])
            .args(args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| StoreError)?;
        if status.success() {
            Ok(())
        } else {
            Err(StoreError)
        }
    }

    fn resolve(&self, path: &str) -> Result<PathBuf, StoreError> {
        if !path_ok(path) {
            return Err(StoreError);
        }
        let mut current = self.root.clone();
        for part in path.split('/') {
            current.push(part);
            match fs::symlink_metadata(&current) {
                Ok(meta) if meta.file_type().is_symlink() => return Err(StoreError),
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(_) => return Err(StoreError),
            }
        }
        Ok(current)
    }

    pub fn commit(&self, paths: &[String], message: &str) -> Result<(), StoreError> {
        if paths.is_empty() {
            return Ok(());
        }
        for path in paths {
            self.resolve(path)?;
        }
        let mut add: Vec<&str> = vec!["add", "-A", "--"];
        add.extend(paths.iter().map(String::as_str));
        self.git(&add)?;
        let mut commit: Vec<&str> = vec!["commit", "-q", "--no-verify", "-m", message, "--"];
        commit.extend(paths.iter().map(String::as_str));
        self.git(&commit)
    }
}

impl Store for GitStore {
    fn versioned(&self) -> bool {
        self.root.join(".git").exists()
    }

    fn read(&self, path: &str) -> Result<Option<String>, StoreError> {
        match fs::read_to_string(self.resolve(path)?) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StoreError),
        }
    }

    fn write(&mut self, path: &str, content: &str) -> Result<(), StoreError> {
        let target = self.resolve(path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|_| StoreError)?;
        }
        let temp = target.with_extension("md.tmp");
        fs::write(&temp, content).map_err(|_| StoreError)?;
        fs::rename(&temp, &target).map_err(|_| {
            let _ = fs::remove_file(&temp);
            StoreError
        })
    }

    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        match fs::remove_file(self.resolve(path)?) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(StoreError),
        }
    }
}

pub fn apply_committed(store: &mut GitStore, manifest: &Manifest) -> LearnResult<Outcome> {
    let outcome = apply(store, manifest)?;
    if let Outcome::Applied(receipt) = &outcome {
        let paths: Vec<String> = receipt.changes.iter().map(|c| c.path.clone()).collect();
        if store.commit(&paths, "learning: apply").is_err() {
            undo(store, receipt)?;
            return Err(LearnError::Store);
        }
    }
    Ok(outcome)
}

pub fn undo_committed(store: &mut GitStore, receipt: &Receipt) -> LearnResult<()> {
    undo(store, receipt)?;
    let paths: Vec<String> = receipt.changes.iter().map(|c| c.path.clone()).collect();
    store
        .commit(&paths, "learning: undo")
        .map_err(|_| LearnError::Store)
}
