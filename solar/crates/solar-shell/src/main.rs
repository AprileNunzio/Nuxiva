#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use solar_design::{MotionPreference, Theme, ThemeKind};
use solar_domain::SolarResult;
use solar_overview::Workspace;
use solar_shell::{
    AppWindow, ChatLine, Controller, ErrorText, KeyStore, MessageRow, ProjectLine, ProjectRow,
    apply_theme, data_dir, model_from_env, open_controller, open_workspace, pick_locale,
    show_overview, wire_control,
};
use solar_system::{OsEntropy, SystemClock};

#[cfg(windows)]
fn system_locale() -> String {
    solar_winsys::user_locale().unwrap_or_default()
}

#[cfg(not(windows))]
fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

#[cfg(windows)]
fn protector() -> Arc<dyn solar_shell::KeyProtector> {
    Arc::new(solar_shell::DpapiProtector)
}

#[cfg(not(windows))]
fn protector() -> Arc<dyn solar_shell::KeyProtector> {
    Arc::new(solar_shell::DevProtector)
}

struct State {
    controller: Controller,
    workspace: Workspace,
    motion: bool,
    projects: Vec<ProjectLine>,
    selected: Option<usize>,
}

fn rows(projects: &[ProjectLine]) -> ModelRc<ProjectRow> {
    ModelRc::new(VecModel::from(
        projects
            .iter()
            .map(|p| ProjectRow {
                id: SharedString::from(p.id.as_str()),
                name: SharedString::from(p.name.as_str()),
            })
            .collect::<Vec<_>>(),
    ))
}

fn lines(history: &[ChatLine]) -> ModelRc<MessageRow> {
    ModelRc::new(VecModel::from(
        history
            .iter()
            .map(|m| MessageRow {
                mine: m.mine,
                text: SharedString::from(m.text.as_str()),
            })
            .collect::<Vec<_>>(),
    ))
}

fn report(window: &AppWindow, result: &SolarResult<()>) {
    match result {
        Ok(()) => {
            window.set_status(0);
            window.set_status_detail(SharedString::new());
        }
        Err(error) => {
            window.set_status(1);
            let code = error.detail().unwrap_or_else(|| error.key());
            let text = window
                .global::<ErrorText>()
                .invoke_describe(SharedString::from(code));
            window.set_status_detail(SharedString::from(format!("{text} ({code})")));
            record_failure(&format!(
                "{} {}",
                error.key(),
                error.detail().unwrap_or_default()
            ));
        }
    }
}

fn refresh(window: &AppWindow, state: &mut State) -> SolarResult<()> {
    state.projects = state.controller.projects()?;
    window.set_projects(rows(&state.projects));
    let history = match state.selected.and_then(|i| state.projects.get(i)) {
        Some(project) => state.controller.history(&project.id)?,
        None => Vec::new(),
    };
    window.set_messages(lines(&history));
    window.set_damaged(i32::try_from(state.controller.damaged()).unwrap_or(i32::MAX));
    window.set_selected(
        state
            .selected
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1),
    );
    Ok(())
}

fn wire(window: &AppWindow, state: &Rc<RefCell<State>>) {
    let shared = Rc::clone(state);
    let weak = window.as_weak();
    window.on_open_overview(move || {
        let Some(window) = weak.upgrade() else { return };
        let state = shared.borrow();
        show_overview(&window, &state.workspace.overview(), state.motion);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    window.on_select_project(move |index| {
        let Some(window) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        state.selected = usize::try_from(index).ok();
        let result = refresh(&window, &mut state);
        report(&window, &result);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    window.on_create_project(move |name| {
        let Some(window) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        let result = state
            .controller
            .create_project(name.as_str())
            .and_then(|created| {
                state.projects = state.controller.projects()?;
                state.selected = state.projects.iter().position(|p| p.id == created.id);
                refresh(&window, &mut state)
            });
        report(&window, &result);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    window.on_send_message(move |text| {
        let Some(window) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        let Some(project) = state
            .selected
            .and_then(|i| state.projects.get(i))
            .map(|p| p.id.clone())
        else {
            return;
        };
        let result = state
            .controller
            .send(&project, text.as_str())
            .and_then(|_| state.controller.reply(&project))
            .and_then(|_| refresh(&window, &mut state));
        report(&window, &result);
    });
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = data_dir().map_err(|e| e.key())?;
    let keys = KeyStore::new(root.join("vault.key"), protector(), Arc::new(OsEntropy));
    let mut controller = open_controller(&root, &keys, Arc::new(SystemClock), Arc::new(OsEntropy))
        .map_err(|e| e.key())?;
    if let Some(model) = model_from_env() {
        controller = controller.with_model(model);
    }
    let workspace = open_workspace(
        &root,
        &keys,
        Arc::new(OsEntropy),
        solar_domain::Clock::now_ms(&SystemClock),
    )
    .map_err(|e| e.key())?;
    let window = AppWindow::new()?;
    let theme = Theme::new(ThemeKind::Dark, MotionPreference::Full);
    let motion = theme.motion.parallax;
    apply_theme(&window, &theme);
    slint::select_bundled_translation(pick_locale(&system_locale()))?;
    let state = Rc::new(RefCell::new(State {
        controller,
        workspace,
        motion,
        projects: Vec::new(),
        selected: None,
    }));
    let initial = refresh(&window, &mut state.borrow_mut());
    report(&window, &initial);
    wire(&window, &state);
    let _control_timer = wire_control(&window, &state, |s: &mut State| &mut s.controller);
    window.run()?;
    Ok(())
}

fn record_failure(message: &str) {
    eprintln!("{message}");
    let Ok(root) = data_dir() else { return };
    if std::fs::create_dir_all(&root).is_err() {
        return;
    }
    let target = root.join("solar-error.log");
    if let Err(error) = std::fs::write(&target, message) {
        eprintln!("{error}");
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            record_failure(&error.to_string());
            ExitCode::FAILURE
        }
    }
}
