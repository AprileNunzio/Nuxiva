use std::process::ExitCode;

use harness_night::Stop;
use harness_runtime::{Config, run_now};

fn main() -> ExitCode {
    let config = match Config::from_lookup(&|name| std::env::var(name).ok()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("harness.config: {error}");
            return ExitCode::from(2);
        }
    };
    match run_now(&config) {
        Ok(report) => {
            let stop = match report.stop {
                Stop::Finished => "finished",
                Stop::OutsideWindow => "outside_window",
                Stop::BudgetSpent => "budget_spent",
                Stop::TaskLimit => "task_limit",
            };
            println!(
                "harness.night tasks={} improved={} executions={} lessons={} proposals={} failures={} stop={stop}",
                report.tasks_run,
                report.improved,
                report.executions,
                report.lessons_added,
                report.proposals_delivered,
                report.failures
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("harness.run: {error}");
            ExitCode::FAILURE
        }
    }
}
