use serde_json::json;

use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::media::MEDIA_INPUTS;
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};
use crate::workspace::{Need, extension};

#[derive(Debug)]
pub struct Ffmpeg;

impl Connector for Ffmpeg {
    fn app(&self) -> App {
        App::Ffmpeg
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Probe, OpKind::Media]
    }

    fn imports(&self) -> &'static [&'static str] {
        &MEDIA_INPUTS
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.run = Some(ctx.invocation(plain(&["-hide_banner", "-version"]), &[])?);
            }
            Op::Media {
                source,
                output,
                clip,
            } => {
                clip.validate()?;
                let input = ctx.workspace.resolve(source, Need::Read)?;
                check(input.is_file(), "media.source")?;
                check(
                    MEDIA_INPUTS.contains(&extension(&input).as_str()),
                    "media.source_extension",
                )?;
                let out = ctx.target(output, clip.preset.outputs())?;
                check(!out.exists(), "media.output_exists")?;
                let args = clip
                    .args(&text(&input)?, &text(&out)?)
                    .into_iter()
                    .map(Arg::Plain)
                    .collect();
                let folder = out
                    .parent()
                    .ok_or(LinkError::Invalid("media.output"))?
                    .to_path_buf();
                let mut run = ctx.invocation(args, &[])?;
                run.cwd.clone_from(&folder);
                plan.dirs.push(folder);
                plan.run = Some(run);
                plan.expect.push(out.clone());
                plan.info = json!({"output": text(&out)?, "preset": clip.preset});
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
