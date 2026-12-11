use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::job::{scene_job, simple_job};
use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::geometry::Frame;
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};
use crate::workspace::{Need, extension, split_relative};

pub const BRIDGE: &str = include_str!("../../assets/unreal/nuxiva_bridge.py");
const IMPORTS: [&str; 10] = [
    "fbx", "obj", "glb", "gltf", "png", "jpg", "tga", "exr", "wav", "usd",
];

#[derive(Debug)]
pub struct Unreal;

fn uproject(ctx: &Context<'_>) -> LinkResult<PathBuf> {
    let entries = fs::read_dir(&ctx.project).map_err(|_| LinkError::Missing("unreal.project"))?;
    let found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| extension(p) == "uproject" && p.is_file())
        .take(2)
        .collect();
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(LinkError::Missing("unreal.project")),
        _ => Err(LinkError::Invalid("unreal.project")),
    }
}

pub fn game_path(rel: &str, with_ext: Option<&str>) -> LinkResult<String> {
    let parts = split_relative(rel)?;
    check(
        parts.first() == Some(&"Content") && parts.len() >= 2,
        "unreal.content_path",
    )?;
    let mut tail: Vec<String> = parts.iter().skip(1).map(|p| (*p).to_owned()).collect();
    if let Some(ext) = with_ext {
        let last = tail.pop().unwrap_or_default();
        let stem = last
            .strip_suffix(&format!(".{ext}"))
            .ok_or(LinkError::Invalid("path.extension"))?;
        check(
            stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "unreal.asset_name",
        )?;
        tail.push(stem.to_owned());
    }
    check(
        tail.iter()
            .all(|p| p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')),
        "unreal.asset_name",
    )?;
    Ok(format!("/Game/{}", tail.join("/")))
}

fn batch(ctx: &Context<'_>, plan: &mut Plan, job: &Value) -> LinkResult<()> {
    let project = uproject(ctx)?;
    let script = ctx.work("nuxiva_bridge.py");
    let job_path = ctx.work("job.json");
    plan.write(script.clone(), BRIDGE.as_bytes().to_vec());
    plan.write(
        job_path.clone(),
        serde_json::to_vec(job).map_err(|_| LinkError::Malformed)?,
    );
    let mut args = vec![
        Arg::Plain(text(&project)?),
        Arg::Plain("-run=pythonscript".to_owned()),
    ];
    args.push(Arg::Keyed {
        key: "-script".to_owned(),
        value: text(&script)?,
    });
    args.extend(plain(&[
        "-unattended",
        "-nop4",
        "-nosplash",
        "-NullRHI",
        "-stdout",
    ]));
    plan.run = Some(ctx.invocation(args, &[("NUXIVA_JOB", text(&job_path)?)])?);
    plan.result_file = Some(ctx.work("result.json"));
    plan.notes.push("untested_without_unreal");
    Ok(())
}

impl Connector for Unreal {
    fn app(&self) -> App {
        App::Unreal
    }

    fn ops(&self) -> &'static [OpKind] {
        &[
            OpKind::Probe,
            OpKind::BuildScene,
            OpKind::Inspect,
            OpKind::Import,
        ]
    }

    fn imports(&self) -> &'static [&'static str] {
        &IMPORTS
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.info = json!({"exe": text(ctx.exe()?)?, "project": uproject(ctx).ok().map(|p| p.display().to_string())});
            }
            Op::BuildScene { path, scene, dots } => {
                check(!dots, "unreal.dots")?;
                let level = game_path(path, Some("umap"))?;
                batch(
                    ctx,
                    &mut plan,
                    &scene_job(Frame::Unreal, scene, &level, false)?,
                )?;
                plan.notes
                    .extend(["unreal.material_color_only", "unreal.keyframes_ignored"]);
            }
            Op::Inspect { path } => {
                let level = game_path(path, Some("umap"))?;
                batch(ctx, &mut plan, &simple_job("inspect", &level, json!({})))?;
            }
            Op::Import { source, target } => {
                let from = ctx.workspace.resolve(source, Need::Read)?;
                let ext = extension(&from);
                check(
                    IMPORTS.contains(&ext.as_str()) && from.is_file(),
                    "import.source",
                )?;
                let folder = game_path(target, None)?;
                let name = from
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_owned)
                    .ok_or(LinkError::Invalid("import.source"))?;
                split_relative(&name)?;
                let staged = ctx.work("imports").join(&name);
                check(!staged.exists(), "import.exists")?;
                plan.copies.push((from, staged));
                batch(
                    ctx,
                    &mut plan,
                    &simple_job(
                        "import",
                        &folder,
                        json!({"source": format!(".nuxiva/imports/{name}")}),
                    ),
                )?;
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
