use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use solar_domain::ProjectId;

use crate::consent::Scope;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Grant {
    pub project: ProjectId,
    pub key: String,
    pub scope: Scope,
}

#[derive(Debug, Default)]
pub struct GrantBook {
    session: HashSet<(ProjectId, String)>,
    project: HashSet<(ProjectId, String)>,
}

impl GrantBook {
    #[must_use]
    pub fn covers(&self, project: ProjectId, key: &str) -> bool {
        let pair = (project, key.to_owned());
        self.session.contains(&pair) || self.project.contains(&pair)
    }

    pub fn add(&mut self, project: ProjectId, key: &str, scope: Scope) {
        let pair = (project, key.to_owned());
        match scope {
            Scope::Once => {}
            Scope::Session => {
                self.session.insert(pair);
            }
            Scope::Project => {
                self.project.insert(pair);
            }
        }
    }

    pub fn clear_session(&mut self) {
        self.session.clear();
    }

    pub fn revoke_project(&mut self, project: ProjectId) {
        self.session.retain(|(p, _)| *p != project);
        self.project.retain(|(p, _)| *p != project);
    }

    #[must_use]
    pub fn export(&self) -> Vec<Grant> {
        let mut out: Vec<Grant> = self
            .project
            .iter()
            .map(|(project, key)| Grant {
                project: *project,
                key: key.clone(),
                scope: Scope::Project,
            })
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }

    pub fn import(&mut self, grants: &[Grant]) {
        for grant in grants.iter().filter(|g| g.scope == Scope::Project) {
            self.project.insert((grant.project, grant.key.clone()));
        }
    }
}
