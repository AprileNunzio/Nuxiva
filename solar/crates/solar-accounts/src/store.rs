use serde::{Deserialize, Serialize};
use solar_domain::{Entropy, SolarError, SolarResult};

use crate::invite::{INVITE_TTL_MS, Invite, hash_token, random_hex};
use crate::user::{Role, User, UserView, app_permission, clean_name, permission_known};

const MAX_USERS: usize = 64;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Accounts {
    users: Vec<User>,
    invites: Vec<Invite>,
}

impl Accounts {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&User> {
        self.users.iter().find(|u| u.id == id)
    }

    #[must_use]
    pub fn is_admin(&self, id: &str) -> bool {
        self.get(id).is_some_and(|u| u.role == Role::Admin)
    }

    #[must_use]
    pub fn can(&self, id: &str, permission: &str) -> bool {
        self.get(id)
            .is_some_and(|u| u.role == Role::Admin || u.permissions.iter().any(|p| p == permission))
    }

    #[must_use]
    pub fn can_control_app(&self, id: &str, app: &str) -> bool {
        self.can(id, "apps.control") || self.can(id, &app_permission(app))
    }

    pub fn set_permissions(&mut self, id: &str, permissions: &[String]) -> SolarResult<()> {
        if permissions.len() > 32 || permissions.iter().any(|p| !permission_known(p)) {
            return Err(SolarError::invalid("solar.error.accounts.permission"));
        }
        let user = self
            .users
            .iter_mut()
            .find(|u| u.id == id)
            .ok_or_else(|| SolarError::not_found("solar.error.accounts.unknown_user"))?;
        let mut clean: Vec<String> = permissions.to_vec();
        clean.sort();
        clean.dedup();
        user.permissions = clean;
        Ok(())
    }

    #[must_use]
    pub fn admins(&self) -> usize {
        self.users.iter().filter(|u| u.role == Role::Admin).count()
    }

    #[must_use]
    pub fn list(&self, devices: impl Fn(&str) -> usize, now_ms: u64) -> Vec<UserView> {
        self.users
            .iter()
            .map(|u| UserView {
                id: u.id.clone(),
                name: u.name.clone(),
                role: u.role,
                identity: u.identity.clone(),
                permissions: u.permissions.clone(),
                devices: devices(&u.id),
                invite_pending: self
                    .invites
                    .iter()
                    .any(|i| i.user_id == u.id && i.expires_ms > now_ms),
            })
            .collect()
    }

    fn push_user(
        &mut self,
        name: &str,
        role: Role,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        let name = clean_name(name)?;
        if self.users.len() >= MAX_USERS {
            return Err(SolarError::limit("solar.error.accounts.too_many"));
        }
        if self
            .users
            .iter()
            .any(|u| u.name.eq_ignore_ascii_case(&name))
        {
            return Err(SolarError::conflict("solar.error.accounts.name_taken"));
        }
        let id = random_hex(entropy, 16)?;
        self.users.push(User {
            id: id.clone(),
            name,
            role,
            identity: "nuxiva.local".to_owned(),
            created_ms: now_ms,
            permissions: Vec::new(),
        });
        Ok(id)
    }

    pub fn create_user(
        &mut self,
        name: &str,
        role: Role,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<(String, String)> {
        let id = self.push_user(name, role, entropy, now_ms)?;
        let token = self.issue_invite(&id, entropy, now_ms)?;
        Ok((id, token))
    }

    pub fn bootstrap_admin(
        &mut self,
        name: &str,
        enrolled: impl Fn(&str) -> bool,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        let existing = self.users.iter().find(|u| u.role == Role::Admin);
        match existing {
            Some(admin) if enrolled(&admin.id) => {
                Err(SolarError::denied("solar.error.accounts.bootstrap_closed"))
            }
            Some(admin) => Ok(admin.id.clone()),
            None => self.push_user(name, Role::Admin, entropy, now_ms),
        }
    }

    pub fn issue_invite(
        &mut self,
        user_id: &str,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        if self.get(user_id).is_none() {
            return Err(SolarError::not_found("solar.error.accounts.unknown_user"));
        }
        self.invites
            .retain(|i| i.user_id != user_id && i.expires_ms > now_ms);
        let token = random_hex(entropy, 48)?;
        self.invites.push(Invite {
            user_id: user_id.to_owned(),
            hash: hash_token(&token),
            expires_ms: now_ms.saturating_add(INVITE_TTL_MS),
        });
        Ok(token)
    }

    pub fn invited(&self, token: &str, now_ms: u64) -> SolarResult<&User> {
        let hash = hash_token(token);
        self.invites
            .iter()
            .find(|i| i.hash == hash && i.expires_ms > now_ms)
            .and_then(|i| self.get(&i.user_id))
            .ok_or_else(|| SolarError::denied("solar.error.accounts.invite"))
    }

    pub fn consume_invite(&mut self, token: &str, now_ms: u64) -> SolarResult<String> {
        let user_id = self.invited(token, now_ms)?.id.clone();
        let hash = hash_token(token);
        self.invites.retain(|i| i.hash != hash);
        Ok(user_id)
    }

    pub fn delete_user(&mut self, id: &str) -> SolarResult<()> {
        let user = self
            .get(id)
            .ok_or_else(|| SolarError::not_found("solar.error.accounts.unknown_user"))?;
        if user.role == Role::Admin && self.admins() <= 1 {
            return Err(SolarError::conflict("solar.error.accounts.last_admin"));
        }
        self.users.retain(|u| u.id != id);
        self.invites.retain(|i| i.user_id != id);
        Ok(())
    }
}
