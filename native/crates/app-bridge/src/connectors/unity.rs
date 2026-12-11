use serde_json::{Value, json};

use super::job::{scene_job, simple_job};
use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::geometry::Frame;
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind};

pub const BRIDGE: &str = include_str!("../../assets/unity/NuxivaBridge.cs");
pub const MOTION: &str = include_str!("../../assets/unity/NuxivaMotion.cs");
pub const RUNTIME_ASMDEF: &str = include_str!("../../assets/unity/Nuxiva.Runtime.asmdef");
pub const EDITOR_ASMDEF: &str = include_str!("../../assets/unity/Nuxiva.Bridge.Editor.asmdef");
const IMPORTS: [&str; 15] = [
    "png", "jpg", "jpeg", "tga", "psd", "exr", "hdr", "tif", "wav", "ogg", "mp3", "fbx", "obj",
    "ttf", "otf",
];
const TARGETS: [(&str, &[&str]); 5] = [
    ("windows64", &["exe"]),
    ("linux64", &["x86_64"]),
    ("macos", &["app"]),
    ("webgl", &[]),
    ("android", &["apk", "aab"]),
];

#[derive(Debug)]
pub struct Unity;

fn assets_path(rel: &str) -> LinkResult<()> {
    check(
        rel.starts_with("Assets/") && !rel.starts_with("Assets/Nuxiva/"),
        "unity.assets_path",
    )
}

fn project(ctx: &Context<'_>) -> LinkResult<()> {
    if ctx.project.join("Assets").is_dir() && ctx.project.join("ProjectSettings").is_dir() {
        Ok(())
    } else {
        Err(LinkError::Missing("unity.project"))
    }
}

fn install(ctx: &Context<'_>, plan: &mut Plan) {
    let base = ctx.project.join("Assets").join("Nuxiva");
    plan.write(
        base.join("Editor").join("NuxivaBridge.cs"),
        BRIDGE.as_bytes().to_vec(),
    );
    plan.write(
        base.join("Editor").join("Nuxiva.Bridge.Editor.asmdef"),
        EDITOR_ASMDEF.as_bytes().to_vec(),
    );
    plan.write(
        base.join("Runtime").join("NuxivaMotion.cs"),
        MOTION.as_bytes().to_vec(),
    );
    plan.write(
        base.join("Runtime").join("Nuxiva.Runtime.asmdef"),
        RUNTIME_ASMDEF.as_bytes().to_vec(),
    );
}

fn batch(ctx: &Context<'_>, plan: &mut Plan, job: &Value) -> LinkResult<()> {
    install(ctx, plan);
    let job_path = ctx.work("job.json");
    let bytes = serde_json::to_vec(job).map_err(|_| LinkError::Malformed)?;
    plan.write(job_path.clone(), bytes);
    let mut args = plain(&["-batchmode", "-nographics", "-quit", "-projectPath"]);
    args.push(Arg::Plain(text(&ctx.project)?));
    args.extend(plain(&[
        "-executeMethod",
        "Nuxiva.Bridge.EditorEntry.Run",
        "-logFile",
    ]));
    args.push(Arg::Plain(text(&ctx.work("unity.log"))?));
    plan.run = Some(ctx.invocation(args, &[("NUXIVA_JOB", text(&job_path)?)])?);
    plan.result_file = Some(ctx.work("result.json"));
    Ok(())
}

impl Connector for Unity {
    fn app(&self) -> App {
        App::Unity
    }

    fn ops(&self) -> &'static [OpKind] {
        &[
            OpKind::Probe,
            OpKind::CreateProject,
            OpKind::BuildScene,
            OpKind::Inspect,
            OpKind::Import,
            OpKind::Export,
        ]
    }

    fn imports(&self) -> &'static [&'static str] {
        &IMPORTS
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        match op {
            Op::Probe => {
                plan.info = json!({"exe": text(ctx.exe()?)?});
            }
            Op::CreateProject { .. } => {
                check(!ctx.project.exists(), "project.exists")?;
                let mut args = plain(&["-batchmode", "-nographics", "-quit", "-createProject"]);
                args.push(Arg::Plain(text(&ctx.project)?));
                plan.run = Some(ctx.invocation(args, &[])?);
                plan.expect.push(ctx.project.join("ProjectSettings"));
            }
            Op::BuildScene { path, scene, dots } => {
                project(ctx)?;
                assets_path(path)?;
                ctx.target(path, &["unity"])?;
                batch(
                    ctx,
                    &mut plan,
                    &scene_job(Frame::Unity, scene, path, *dots)?,
                )?;
                plan.notes.extend([
                    "unity.keyframes_as_constant_motion",
                    "untested_without_unity",
                ]);
                if *dots {
                    plan.notes.push("unity.dots_needs_entities_graphics");
                }
            }
            Op::Inspect { path } => {
                project(ctx)?;
                assets_path(path)?;
                check(
                    ctx.target(path, &["unity"])?.is_file(),
                    "unity.scene_missing",
                )?;
                batch(ctx, &mut plan, &simple_job("inspect", path, json!({})))?;
            }
            Op::Import { source, target } => {
                project(ctx)?;
                assets_path(target)?;
                ctx.import(self, source, target, &mut plan)?;
                batch(
                    ctx,
                    &mut plan,
                    &simple_job("import", "", json!({"target": target})),
                )?;
            }
            Op::Export { preset, output } => {
                project(ctx)?;
                let (_, exts) = TARGETS
                    .iter()
                    .find(|(name, _)| name == preset)
                    .ok_or(LinkError::Invalid("unity.target"))?;
                let out = if exts.is_empty() {
                    ctx.folder(output)?
                } else {
                    ctx.target(output, exts)?
                };
                batch(
                    ctx,
                    &mut plan,
                    &simple_job("build", "", json!({"target": preset, "output": output})),
                )?;
                plan.expect.push(out);
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
