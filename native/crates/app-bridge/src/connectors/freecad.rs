use serde_json::{Value, json};

use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Plan, text};
use crate::request::{App, Op, OpKind};

pub const BRIDGE: &str = include_str!("../../assets/freecad_bridge.py");
const EXPORTS: [&str; 4] = ["step", "stp", "stl", "obj"];

#[derive(Debug)]
pub struct Freecad;

fn batch(ctx: &Context<'_>, plan: &mut Plan, job: &Value) -> LinkResult<()> {
    let script = ctx.work("freecad_bridge.py");
    let job_path = ctx.work("job.json");
    plan.write(script.clone(), BRIDGE.as_bytes().to_vec());
    plan.write(
        job_path.clone(),
        serde_json::to_vec(job).map_err(|_| LinkError::Malformed)?,
    );
    plan.run = Some(ctx.invocation(
        vec![Arg::Plain(text(&script)?)],
        &[("NUXIVA_JOB", text(&job_path)?)],
    )?);
    plan.result_file = Some(ctx.work("result.json"));
    Ok(())
}

impl Connector for Freecad {
    fn app(&self) -> App {
        App::Freecad
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Model, OpKind::Inspect]
    }

    fn imports(&self) -> &'static [&'static str] {
        &[]
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Model {
                path,
                part,
                exports,
            } => {
                part.validate()?;
                check(exports.len() <= 8, "freecad.exports")?;
                let file = ctx.target(path, &["fcstd"])?;
                let outs = exports
                    .iter()
                    .map(|e| ctx.target(e, &EXPORTS).and_then(|p| text(&p)))
                    .collect::<LinkResult<Vec<_>>>()?;
                let job = json!({"version": 1, "op": "model", "path": text(&file)?, "part": part, "exports": outs});
                batch(ctx, &mut plan, &job)?;
                plan.dirs.extend(outs.iter().filter_map(|o| {
                    std::path::Path::new(o)
                        .parent()
                        .map(std::path::Path::to_path_buf)
                }));
                plan.expect.push(file);
                plan.expect
                    .extend(outs.iter().map(std::path::PathBuf::from));
            }
            Op::Inspect { path } => {
                let file = ctx.target(path, &["fcstd"])?;
                check(file.is_file(), "freecad.missing")?;
                batch(
                    ctx,
                    &mut plan,
                    &json!({"version": 1, "op": "inspect", "path": text(&file)?}),
                )?;
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
