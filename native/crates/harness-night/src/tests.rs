use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use harness_core::{
    Budget, Candidate, Component, Edit, Executor, Harness, HarnessResult, Library, Mode, Op,
    Policy, Proposer, Run, Scope, Trace,
};
use reason_learn::{Store, StoreError};

use super::*;

struct Marker;

impl Executor for Marker {
    fn execute(&self, harness: &Harness, _task: &str) -> HarnessResult<Trace> {
        let mut score = 300u16;
        if harness.get(Component::Skills, "checklist").is_some() {
            score += 300;
        }
        Ok(Trace::new(score, 1, "ok"))
    }
}

struct Scripted;

fn set(component: Component, name: &str) -> Edit {
    Edit {
        component,
        name: name.into(),
        op: Op::Set {
            content: "verify every step".into(),
        },
        rationale: "checklists reduce omissions".into(),
    }
}

impl Proposer for Scripted {
    fn propose(
        &self,
        _base: &Harness,
        _task: &str,
        _baseline: &Trace,
        scope: Scope,
        _library: &Library,
        _count: usize,
    ) -> HarnessResult<Vec<Candidate>> {
        Ok(vec![
            Candidate {
                scope,
                edits: vec![set(Component::Skills, "checklist")],
            },
            Candidate {
                scope,
                edits: vec![set(Component::Guardrails, "strict")],
            },
        ])
    }
}

#[derive(Default)]
struct Mem(BTreeMap<String, String>);

impl Store for Mem {
    fn versioned(&self) -> bool {
        true
    }

    fn read(&self, path: &str) -> Result<Option<String>, StoreError> {
        Ok(self.0.get(path).cloned())
    }

    fn write(&mut self, path: &str, content: &str) -> Result<(), StoreError> {
        self.0.insert(path.to_owned(), content.to_owned());
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        self.0.remove(path);
        Ok(())
    }
}

fn inbox(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let dir = std::env::temp_dir().join(format!("hn-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

fn plan(window: Window, tasks: usize, executions: u32) -> Plan {
    let budget = Budget::new(2, 32, 0).expect("budget");
    Plan::new(window, Mode::Parallel, budget, tasks, executions).expect("plan")
}

fn tasks(n: usize) -> Vec<Task> {
    (0..n)
        .map(|i| Task::new("legal", &format!("task number {i}")).expect("task"))
        .collect()
}

#[test]
fn window_wraps_midnight_and_validates() {
    let night = Window::new(23 * 60, 6 * 60).expect("window");
    assert!(night.contains(23 * 60 + 30));
    assert!(night.contains(2 * 60));
    assert!(!night.contains(12 * 60));
    assert!(!night.contains(1440));
    assert!(Window::new(60, 60).is_err());
    assert!(Window::new(1440, 5).is_err());
    assert!(
        Plan::new(
            night,
            Mode::Parallel,
            Budget::new(1, 4, 0).expect("b"),
            0,
            10
        )
        .is_err()
    );
}

#[test]
fn task_validation() {
    assert!(Task::new("legal", "do it").is_ok());
    assert!(Task::new("Legal", "do it").is_err());
    assert!(Task::new("legal", "  ").is_err());
    assert!(Task::new("legal", &"x".repeat(MAX_TASK_TEXT + 1)).is_err());
}

#[test]
fn improves_delivers_locked_proposals_and_stores_lessons() {
    let dir = inbox("full");
    let policy = Policy::strict();
    let run = Run {
        executor: &Marker,
        proposer: &Scripted,
        policy: &policy,
    };
    let mut store = Plain(Mem::default());
    let clock = || 120u16;
    let mut job = Night {
        run: &run,
        store: &mut store,
        inbox: &dir,
        clock: &clock,
    };
    let mut library = Library::new();
    let window = Window::new(60, 300).expect("window");
    let report = run_night(
        &mut job,
        &plan(window, 5, 200),
        &Harness::new(),
        &tasks(2),
        &mut library,
    )
    .expect("night");
    assert_eq!(report.tasks_run, 2);
    assert_eq!(report.improved, 1);
    assert!(report.harness.get(Component::Skills, "checklist").is_some());
    assert!(
        report
            .harness
            .get(Component::Guardrails, "strict")
            .is_none()
    );
    assert!(report.proposals_delivered >= 1);
    assert!(report.lessons_added >= 1);
    assert!(!store.0.0.is_empty());
    assert_eq!(report.stop, Stop::Finished);
    assert!(std::fs::read_dir(&dir).expect("ls").count() >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stops_outside_window_and_when_limits_are_hit() {
    let dir = inbox("stop");
    let policy = Policy::strict();
    let run = Run {
        executor: &Marker,
        proposer: &Scripted,
        policy: &policy,
    };
    let window = Window::new(60, 300).expect("window");

    let mut store = Plain(Mem::default());
    let outside = || 600u16;
    let mut job = Night {
        run: &run,
        store: &mut store,
        inbox: &dir,
        clock: &outside,
    };
    let report = run_night(
        &mut job,
        &plan(window, 5, 200),
        &Harness::new(),
        &tasks(3),
        &mut Library::new(),
    )
    .expect("night");
    assert_eq!((report.tasks_run, report.stop), (0, Stop::OutsideWindow));

    let mut store = Plain(Mem::default());
    let inside = || 100u16;
    let mut job = Night {
        run: &run,
        store: &mut store,
        inbox: &dir,
        clock: &inside,
    };
    let report = run_night(
        &mut job,
        &plan(window, 1, 200),
        &Harness::new(),
        &tasks(3),
        &mut Library::new(),
    )
    .expect("night");
    assert_eq!((report.tasks_run, report.stop), (1, Stop::TaskLimit));

    let mut store = Plain(Mem::default());
    let ticks = Cell::new(100u16);
    let drifting = || {
        let now = ticks.get();
        ticks.set(now + 100);
        now
    };
    let mut job = Night {
        run: &run,
        store: &mut store,
        inbox: &dir,
        clock: &drifting,
    };
    let report = run_night(
        &mut job,
        &plan(window, 9, 200),
        &Harness::new(),
        &tasks(5),
        &mut Library::new(),
    )
    .expect("night");
    assert_eq!(report.stop, Stop::OutsideWindow);
    assert!(report.tasks_run < 5);

    let mut store = Plain(Mem::default());
    let mut job = Night {
        run: &run,
        store: &mut store,
        inbox: &dir,
        clock: &inside,
    };
    let report = run_night(
        &mut job,
        &plan(window, 9, 3),
        &Harness::new(),
        &tasks(4),
        &mut Library::new(),
    )
    .expect("night");
    assert!(report.executions <= 3);
    assert_eq!(report.stop, Stop::BudgetSpent);
    let _ = std::fs::remove_dir_all(&dir);
}
