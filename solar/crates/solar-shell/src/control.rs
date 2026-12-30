use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use solar_domain::SolarResult;

use crate::panels::{AuditView, ConsentChoice, ConsentLine, JobLine};
use crate::{
    AppWindow, AuditRow, ConsentRow, ControlData, Controller, ErrorText, JobRow, PAGE_CONTROL,
};

const REFRESH_EVERY: Duration = Duration::from_secs(2);

fn text(value: &str) -> SharedString {
    SharedString::from(value)
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn consent_rows(items: &[ConsentLine]) -> Vec<ConsentRow> {
    items
        .iter()
        .map(|c| ConsentRow {
            id: SharedString::from(c.id.to_string()),
            capability: text(&c.capability),
            risk: text(&c.risk),
            delay_ms: i32::try_from(c.delay_ms).unwrap_or(i32::MAX),
            can_session: c.session_scope,
            can_project: c.project_scope,
        })
        .collect()
}

fn job_rows(items: &[JobLine]) -> Vec<JobRow> {
    items
        .iter()
        .map(|j| JobRow {
            id: text(&j.id),
            title: text(&j.title),
            state: text(&j.state),
            class: text(&j.class),
            detail: text(&j.detail),
            can_cancel: !j.terminal,
            can_resume: j.state == "paused",
            needs_confirmation: j.needs_confirmation,
        })
        .collect()
}

fn audit_rows(view: &AuditView) -> Vec<AuditRow> {
    view.lines
        .iter()
        .map(|l| AuditRow {
            seq: SharedString::from(l.seq.to_string()),
            actor: text(&l.actor),
            capability: text(&l.capability),
            outcome: text(&l.outcome),
        })
        .collect()
}

fn describe(window: &AppWindow, error: &solar_domain::SolarError) -> SharedString {
    let code = error.detail().unwrap_or_else(|| error.key());
    let message = window
        .global::<ErrorText>()
        .invoke_describe(SharedString::from(code));
    SharedString::from(format!("{message} ({code})"))
}

fn reload(window: &AppWindow, controller: &mut Controller) -> SolarResult<()> {
    let data = window.global::<ControlData>();
    match data.get_tab() {
        0 => data.set_consents(model(consent_rows(&controller.consents()?))),
        1 => data.set_jobs(model(job_rows(&controller.jobs()?))),
        _ => match controller.audit() {
            Ok(view) => {
                data.set_audit_total(SharedString::from(view.total.to_string()));
                data.set_audit_intact(true);
                data.set_audit(model(audit_rows(&view)));
            }
            Err(error) if error.key() == "solar.error.audit.broken" => {
                data.set_audit_intact(false);
                data.set_audit(model(Vec::new()));
            }
            Err(error) => return Err(error),
        },
    }
    Ok(())
}

fn finish(window: &AppWindow, result: &SolarResult<()>) {
    let data = window.global::<ControlData>();
    match result {
        Ok(()) => data.set_error(SharedString::new()),
        Err(error) => data.set_error(describe(window, error)),
    }
}

fn parse_choice(raw: &str) -> Option<ConsentChoice> {
    match raw {
        "deny" => Some(ConsentChoice::Deny),
        "once" => Some(ConsentChoice::Once),
        "session" => Some(ConsentChoice::Session),
        "project" => Some(ConsentChoice::Project),
        _ => None,
    }
}

pub fn wire_control<S: 'static>(
    window: &AppWindow,
    state: &Rc<RefCell<S>>,
    pick: fn(&mut S) -> &mut Controller,
) -> Timer {
    let data = window.global::<ControlData>();
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    data.on_refresh(move || {
        let Some(window) = weak.upgrade() else { return };
        let mut guard = shared.borrow_mut();
        let result = reload(&window, pick(&mut guard));
        finish(&window, &result);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    data.on_answer(move |id, choice| {
        let Some(window) = weak.upgrade() else { return };
        let mut guard = shared.borrow_mut();
        let controller = pick(&mut guard);
        let result = match (id.as_str().parse::<u64>(), parse_choice(choice.as_str())) {
            (Ok(id), Some(choice)) => controller
                .answer_consent(id, choice)
                .and_then(|()| reload(&window, controller)),
            _ => Err(solar_domain::SolarError::invalid("solar.error.shell.reply")),
        };
        finish(&window, &result);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    data.on_cancel_job(move |job| {
        let Some(window) = weak.upgrade() else { return };
        let mut guard = shared.borrow_mut();
        let controller = pick(&mut guard);
        let result = controller
            .cancel_job(job.as_str())
            .and_then(|()| reload(&window, controller));
        finish(&window, &result);
    });
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    data.on_resume_job(move |job, confirmed| {
        let Some(window) = weak.upgrade() else { return };
        let mut guard = shared.borrow_mut();
        let controller = pick(&mut guard);
        let result = controller
            .resume_job(job.as_str(), confirmed)
            .and_then(|()| reload(&window, controller));
        finish(&window, &result);
    });
    let timer = Timer::default();
    let weak = window.as_weak();
    let shared = Rc::clone(state);
    timer.start(TimerMode::Repeated, REFRESH_EVERY, move || {
        let Some(window) = weak.upgrade() else { return };
        if window.get_page() != PAGE_CONTROL {
            return;
        }
        let Ok(mut guard) = shared.try_borrow_mut() else {
            return;
        };
        let result = reload(&window, pick(&mut guard));
        finish(&window, &result);
    });
    timer
}
