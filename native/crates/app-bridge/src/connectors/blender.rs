use blender_bridge::{Budget, RENDER_SCRIPT, RenderPlan, argv};
use serde_json::json;

use super::{Connector, Context};
use crate::error::{LinkError, LinkResult};
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};

#[derive(Debug)]
pub struct Blender;

impl Connector for Blender {
    fn app(&self) -> App {
        App::Blender
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Probe, OpKind::Render]
    }

    fn imports(&self) -> &'static [&'static str] {
        &[]
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.run = Some(ctx.invocation(
                    plain(&["--background", "--factory-startup", "--version"]),
                    &[],
                )?);
            }
            Op::Render { scene, output } => {
                let render = RenderPlan::new(scene, Budget::default())?;
                let out = ctx.folder(output)?;
                let script = ctx.work("render_scene.py");
                let scene_file = ctx.work("scene.json");
                plan.write(script.clone(), RENDER_SCRIPT.as_bytes().to_vec());
                plan.write(scene_file.clone(), render.scene_json.into_bytes());
                plan.write(out.join(".keep"), Vec::new());
                let exe = text(ctx.exe()?)?;
                let args: Vec<Arg> = argv(&exe, &text(&script)?, &text(&scene_file)?, &text(&out)?)
                    .into_iter()
                    .skip(1)
                    .map(Arg::Plain)
                    .collect();
                let mut run = ctx.invocation(args, &[])?;
                run.timeout_seconds = run
                    .timeout_seconds
                    .min(u64::from(render.budget.wall_seconds));
                plan.run = Some(run);
                plan.expect = render.expected.iter().map(|name| out.join(name)).collect();
                plan.info = json!({"output": text(&out)?, "files": render.expected});
                plan.notes
                    .push("blender.local_process_prefer_sandbox_on_linux");
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
