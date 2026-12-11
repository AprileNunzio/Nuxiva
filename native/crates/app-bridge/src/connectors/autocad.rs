use serde_json::json;

use super::{Connector, Context};
use crate::cad::save_as_script;
use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};

#[derive(Debug)]
pub struct Autocad;

pub fn drawing_plan(
    ctx: &Context<'_>,
    path: &str,
    drawing: &crate::cad::Drawing,
    plan: &mut Plan,
) -> LinkResult<std::path::PathBuf> {
    let file = ctx.target(path, &["dxf"])?;
    plan.write(file.clone(), drawing.to_dxf()?.into_bytes());
    plan.info = json!({"dxf": text(&file)?, "entities": drawing.entities.len(), "layers": drawing.layers.len()});
    Ok(file)
}

impl Connector for Autocad {
    fn app(&self) -> App {
        App::Autocad
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Probe, OpKind::Drawing]
    }

    fn imports(&self) -> &'static [&'static str] {
        &[]
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.info = json!({"exe": text(ctx.exe()?)?});
            }
            Op::Drawing { path, drawing, dwg } => {
                let dxf = drawing_plan(ctx, path, drawing, &mut plan)?;
                if let Some(dwg) = dwg {
                    let out = ctx.target(dwg, &["dwg"])?;
                    check(!out.exists(), "autocad.dwg_exists")?;
                    let script = ctx.work("saveas.scr");
                    plan.write(script.clone(), save_as_script(&text(&out)?).into_bytes());
                    let mut args = plain(&["/i"]);
                    args.push(Arg::Plain(text(&dxf)?));
                    args.push(Arg::Plain("/s".to_owned()));
                    args.push(Arg::Plain(text(&script)?));
                    args.extend(plain(&["/l", "en-US"]));
                    plan.run = Some(ctx.invocation(args, &[])?);
                    plan.expect.push(out);
                    plan.notes.push("untested_without_autocad");
                }
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
