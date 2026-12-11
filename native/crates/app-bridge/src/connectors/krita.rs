use serde_json::json;

use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};
use crate::workspace::{Need, extension};

const INPUTS: [&str; 10] = [
    "kra", "ora", "psd", "png", "jpg", "jpeg", "tif", "tiff", "webp", "exr",
];
const OUTPUTS: [&str; 9] = [
    "kra", "ora", "psd", "png", "jpg", "jpeg", "tif", "tiff", "webp",
];

#[derive(Debug)]
pub struct Krita;

impl Connector for Krita {
    fn app(&self) -> App {
        App::Krita
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Probe, OpKind::Convert]
    }

    fn imports(&self) -> &'static [&'static str] {
        &INPUTS
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.run = Some(ctx.invocation(plain(&["--version"]), &[])?);
            }
            Op::Convert { source, output } => {
                let input = ctx.workspace.resolve(source, Need::Read)?;
                check(input.is_file(), "krita.source")?;
                check(
                    INPUTS.contains(&extension(&input).as_str()),
                    "krita.source_extension",
                )?;
                let out = ctx.target(output, &OUTPUTS)?;
                check(!out.exists(), "krita.output_exists")?;
                let folder = out
                    .parent()
                    .ok_or(LinkError::Invalid("krita.output"))?
                    .to_path_buf();
                let mut args = plain(&["--nosplash", "--export", "--export-filename"]);
                args.push(Arg::Plain(text(&out)?));
                args.push(Arg::Plain(text(&input)?));
                let mut run = ctx.invocation(args, &[])?;
                run.cwd.clone_from(&folder);
                plan.dirs.push(folder);
                plan.run = Some(run);
                plan.expect.push(out.clone());
                plan.info = json!({"output": text(&out)?});
                plan.notes.push("krita.linux_needs_display");
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
