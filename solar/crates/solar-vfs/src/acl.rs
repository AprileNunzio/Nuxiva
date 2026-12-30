use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::path::VfsPath;
use crate::zone::Zone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Read,
    Write,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub folder: VfsPath,
    pub access: Access,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Principal {
    User {
        id: String,
        admin: bool,
        groups: Vec<String>,
    },
    App {
        id: String,
        on_behalf_of: String,
        grants: Vec<Grant>,
    },
}

fn allowed(access: Access, ceiling: Access) -> bool {
    matches!(
        (access, ceiling),
        (Access::Read, _) | (Access::Write, Access::Write)
    )
}

fn owner_of(path: &VfsPath) -> Option<&str> {
    path.segment(1)
}

fn user_decision(id: &str, admin: bool, groups: &[String], path: &VfsPath, access: Access) -> bool {
    match Zone::of(path) {
        Zone::Users | Zone::Trash => owner_of(path) == Some(id),
        Zone::Shared => match owner_of(path) {
            Some(group) => groups.iter().any(|g| g == group) || (admin && access == Access::Read),
            None => access == Access::Read,
        },
        Zone::Root | Zone::Apps => access == Access::Read,
        Zone::System => admin && access == Access::Read,
        Zone::Mounts => admin,
        Zone::AppData | Zone::Unknown => false,
    }
}

fn app_decision(id: &str, grants: &[Grant], path: &VfsPath, access: Access) -> bool {
    if Zone::of(path) == Zone::AppData && path.segment(1) == Some(id) {
        return true;
    }
    grants
        .iter()
        .any(|g| path.starts_with(&g.folder) && allowed(access, g.access))
}

pub fn decide(principal: &Principal, path: &VfsPath, access: Access) -> SolarResult<()> {
    let permitted = match principal {
        Principal::User { id, admin, groups } => user_decision(id, *admin, groups, path, access),
        Principal::App {
            id,
            on_behalf_of,
            grants,
        } => {
            let granted = app_decision(id, grants, path, access);
            let personal = Zone::of(path) != Zone::Users || path.segment(1) == Some(on_behalf_of);
            granted && personal
        }
    };
    if permitted {
        Ok(())
    } else {
        Err(SolarError::denied("solar.error.vfs.denied"))
    }
}
