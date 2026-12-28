use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Operator,
    Admin,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ViewLive,
    ViewPlayback,
    Search,
    Ptz,
    SetArming,
    Pin,
    DeleteRecording,
    Export,
    Configure,
    ManageKeys,
    ActivateModel,
    ErasePerson,
}

#[must_use]
pub const fn allowed(role: Role, action: Action, camera_in_scope: bool) -> bool {
    if !camera_in_scope
        && !matches!(
            action,
            Action::Configure | Action::ManageKeys | Action::ActivateModel | Action::ErasePerson
        )
    {
        return false;
    }
    match role {
        Role::Admin => true,
        Role::Operator => matches!(
            action,
            Action::ViewLive
                | Action::ViewPlayback
                | Action::Search
                | Action::Ptz
                | Action::SetArming
                | Action::Pin
        ),
        Role::Viewer => matches!(
            action,
            Action::ViewLive | Action::ViewPlayback | Action::Search
        ),
        Role::Agent => matches!(action, Action::Search),
    }
}
