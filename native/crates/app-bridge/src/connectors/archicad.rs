use serde::{Deserialize, Serialize};
use serde_json::json;

use super::autocad::drawing_plan;
use super::{Connector, Context};
use crate::error::{LinkError, LinkResult};
use crate::plan::{LocalCall, Plan};
use crate::request::{App, Op, OpKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementType {
    Wall,
    Column,
    Beam,
    Window,
    Door,
    Object,
    Lamp,
    Slab,
    Roof,
    Mesh,
    Zone,
    CurtainWall,
    Shell,
    Skylight,
    Morph,
    Stair,
    Railing,
    Opening,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Query {
    IsAlive,
    ProductInfo,
    AllElements,
    ElementsByType { element_type: ElementType },
}

impl Query {
    #[must_use]
    pub fn body(&self) -> String {
        match self {
            Self::IsAlive => json!({"command": "API.IsAlive"}),
            Self::ProductInfo => json!({"command": "API.GetProductInfo"}),
            Self::AllElements => json!({"command": "API.GetAllElements"}),
            Self::ElementsByType { element_type } => {
                json!({"command": "API.GetElementsByType", "parameters": {"elementType": element_type}})
            }
        }
        .to_string()
    }
}

#[derive(Debug)]
pub struct Archicad;

impl Connector for Archicad {
    fn app(&self) -> App {
        App::Archicad
    }

    fn ops(&self) -> &'static [OpKind] {
        &[OpKind::Probe, OpKind::Query, OpKind::Drawing]
    }

    fn imports(&self) -> &'static [&'static str] {
        &[]
    }

    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan> {
        let mut plan = Plan::default();
        let port = ctx
            .app
            .map_or(*crate::config::ARCHICAD_PORTS.start(), |a| a.port);
        match op {
            Op::Probe => {
                plan.call = Some(LocalCall {
                    port,
                    body: Query::IsAlive.body(),
                });
            }
            Op::Query { query } => {
                plan.call = Some(LocalCall {
                    port,
                    body: query.body(),
                });
                plan.notes.push("untested_without_archicad");
            }
            Op::Drawing { path, drawing, dwg } => {
                if dwg.is_some() {
                    return Err(LinkError::Unsupported("archicad.dwg"));
                }
                drawing_plan(ctx, path, drawing, &mut plan)?;
                plan.notes.push("archicad.open_dxf_with_file_open");
            }
            _ => return Err(LinkError::Unsupported("op")),
        }
        Ok(plan)
    }
}
