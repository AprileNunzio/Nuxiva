use serde_json::json;

use super::godot_scene::tscn;
use super::{Connector, Context};
use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Plan, plain, text};
use crate::request::{App, Op, OpKind, valid_label};

pub const INSPECT_SCRIPT: &str = include_str!("../../assets/godot/inspect.gd");
const IMPORTS: [&str; 18] = [
    "png", "jpg", "jpeg", "webp", "svg", "exr", "hdr", "tga", "wav", "ogg", "mp3", "glb", "gltf",
    "fbx", "obj", "dae", "ttf", "otf",
];
const EXPORTS: [&str; 6] = ["exe", "pck", "zip", "x86_64", "apk", "html"];

#[derive(Debug)]
pub struct Godot;

fn res_path(rel: &str) -> String {
    format!("res://{rel}")
}

fn project_file(ctx: &Context<'_>) -> LinkResult<()> {
    if ctx.project.join("project.godot").is_file() {
        Ok(())
    } else {
        Err(LinkError::Missing("godot.project"))
    }
}

fn headless(ctx: &Context<'_>) -> LinkResult<Vec<Arg>> {
    let mut args = plain(&["--headless", "--path"]);
    args.push(Arg::Plain(text(&ctx.project)?));
    Ok(args)
}

#[must_use]
pub fn project_godot(name: &str) -> String {
    format!(
        "config_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nconfig/features=PackedStringArray(\"4.5\", \"Forward Plus\")\n"
    )
}

impl Connector for Godot {
    fn app(&self) -> App {
        App::Godot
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
                plan.run = Some(ctx.invocation(plain(&["--headless", "--version"]), &[])?);
            }
            Op::CreateProject { name } => {
                check(valid_label(name), "project.name")?;
                let file = ctx.ensure_absent("project.godot")?;
                plan.write(file, project_godot(name).into_bytes());
                plan.write(
                    ctx.project.join(".gitignore"),
                    b".godot/\n.nuxiva/\n".to_vec(),
                );
                plan.info = json!({"project": text(&ctx.project)?});
            }
            Op::BuildScene { path, scene, dots } => {
                check(!dots, "godot.dots")?;
                project_file(ctx)?;
                scene.validate()?;
                let file = ctx.target(path, &["tscn"])?;
                plan.write(file.clone(), tscn(scene).into_bytes());
                plan.info = json!({"scene": res_path(path), "objects": scene.objects.len()});
                plan.notes.push("godot.lights_approximated");
            }
            Op::Inspect { path } => {
                project_file(ctx)?;
                let file = ctx.target(path, &["tscn"])?;
                check(file.is_file(), "godot.scene_missing")?;
                plan.write(ctx.work("inspect.gd"), INSPECT_SCRIPT.as_bytes().to_vec());
                let mut args = headless(ctx)?;
                args.extend(plain(&["--script", "res://.nuxiva/inspect.gd", "--"]));
                args.push(Arg::Plain(res_path(path)));
                plan.run = Some(ctx.invocation(args, &[])?);
            }
            Op::Import { source, target } => {
                project_file(ctx)?;
                let to = ctx.import(self, source, target, &mut plan)?;
                let mut args = headless(ctx)?;
                args.push(Arg::Plain("--import".to_owned()));
                plan.run = Some(ctx.invocation(args, &[])?);
                plan.expect.push(to);
            }
            Op::Export { preset, output } => {
                project_file(ctx)?;
                check(valid_label(preset), "godot.preset")?;
                check(
                    ctx.project.join("export_presets.cfg").is_file(),
                    "godot.export_presets",
                )?;
                let out = ctx.target(output, &EXPORTS)?;
                let mut args = headless(ctx)?;
                args.push(Arg::Plain("--export-release".to_owned()));
                args.push(Arg::Plain(preset.clone()));
                args.push(Arg::Plain(text(&out)?));
                plan.run = Some(ctx.invocation(args, &[])?);
                plan.expect.push(out);
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
