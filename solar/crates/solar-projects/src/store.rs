use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use solar_domain::{Clock, Entropy, ExecMode, Label, Project, ProjectId, SolarError, SolarResult};

use crate::confine::is_link;
use crate::files::ProjectFiles;
use crate::fsio::atomic_write;

const MANIFEST: &str = "project.json";
const MAX_MANIFEST_BYTES: u64 = 64 << 10;
const MAX_PROJECTS: usize = 2048;

#[derive(Debug, Default)]
pub struct Listing {
    pub projects: Vec<Project>,
    pub damaged: Vec<String>,
}

#[derive(Debug)]
pub struct ProjectStore {
    root: PathBuf,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
}

impl ProjectStore {
    pub fn open(
        root: &Path,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
    ) -> SolarResult<Self> {
        fs::create_dir_all(root).map_err(|e| SolarError::io("solar.error.store.open", &e))?;
        if is_link(root)? {
            return Err(SolarError::denied("solar.error.path.link"));
        }
        let root =
            fs::canonicalize(root).map_err(|e| SolarError::io("solar.error.store.open", &e))?;
        Ok(Self {
            root,
            clock,
            entropy,
        })
    }

    pub fn create(&self, name: &str) -> SolarResult<Project> {
        let label = Label::parse(name)?;
        let id = ProjectId::generate(self.entropy.as_ref())?;
        let project = Project::new(id, label, self.clock.now_ms());
        let dir = self.root.join(&project.dir);
        fs::create_dir(&dir).map_err(|e| SolarError::io("solar.error.store.create", &e))?;
        for sub in ["files", "chats"] {
            fs::create_dir(dir.join(sub))
                .map_err(|e| SolarError::io("solar.error.store.create", &e))?;
        }
        self.save(&project)?;
        Ok(project)
    }

    fn save(&self, project: &Project) -> SolarResult<()> {
        project.validate()?;
        let bytes = serde_json::to_vec_pretty(project).map_err(|e| {
            SolarError::invalid("solar.error.store.encode").with_detail(e.to_string())
        })?;
        atomic_write(
            &self.root.join(&project.dir).join(MANIFEST),
            &bytes,
            self.entropy.as_ref(),
        )
    }

    fn load(&self, dir_name: &str) -> SolarResult<Project> {
        let path = self.root.join(dir_name).join(MANIFEST);
        let meta = fs::metadata(&path).map_err(|e| SolarError::io("solar.error.store.read", &e))?;
        if meta.len() > MAX_MANIFEST_BYTES {
            return Err(SolarError::limit("solar.error.store.manifest_size"));
        }
        let bytes = fs::read(&path).map_err(|e| SolarError::io("solar.error.store.read", &e))?;
        let project: Project = serde_json::from_slice(&bytes).map_err(|e| {
            SolarError::integrity("solar.error.store.decode").with_detail(e.to_string())
        })?;
        project.validate()?;
        if project.dir != dir_name {
            return Err(SolarError::integrity("solar.error.project.dir_mismatch"));
        }
        Ok(project)
    }

    pub fn list(&self) -> SolarResult<Listing> {
        let reader =
            fs::read_dir(&self.root).map_err(|e| SolarError::io("solar.error.store.list", &e))?;
        let mut listing = Listing::default();
        for (seen, item) in reader.enumerate() {
            if seen >= MAX_PROJECTS {
                return Err(SolarError::limit("solar.error.store.too_many"));
            }
            let item = item.map_err(|e| SolarError::io("solar.error.store.list", &e))?;
            if !item.path().is_dir() || is_link(&item.path())? {
                continue;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            match self.load(&name) {
                Ok(project) => listing.projects.push(project),
                Err(_) => listing.damaged.push(name),
            }
        }
        listing.projects.sort_by_key(|p| p.created_ms);
        Ok(listing)
    }

    pub fn get(&self, id: ProjectId) -> SolarResult<Project> {
        self.list()?
            .projects
            .into_iter()
            .find(|p| p.id == id)
            .ok_or(SolarError::not_found("solar.error.project.not_found"))
    }

    pub fn set_mode(&self, id: ProjectId, mode: ExecMode) -> SolarResult<Project> {
        let mut project = self.get(id)?;
        project.mode = mode;
        self.save(&project)?;
        Ok(project)
    }

    pub fn files(&self, id: ProjectId) -> SolarResult<ProjectFiles> {
        let project = self.get(id)?;
        Ok(ProjectFiles::new(
            self.root.join(&project.dir).join("files"),
            Arc::clone(&self.entropy),
        ))
    }

    pub fn project_dir(&self, id: ProjectId) -> SolarResult<PathBuf> {
        let project = self.get(id)?;
        Ok(self.root.join(&project.dir))
    }

    pub fn chats_dir(&self, id: ProjectId) -> SolarResult<PathBuf> {
        let project = self.get(id)?;
        Ok(self.root.join(&project.dir).join("chats"))
    }
}
