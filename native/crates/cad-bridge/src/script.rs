use crate::drawing::{Drawing, Entity};

fn pt(p: [f64; 2]) -> String {
    format!("{:.4},{:.4}", p[0], p[1])
}

fn layer_block(name: &str, color: u8) -> String {
    format!("_-LAYER\n_M\n{name}\n_C\n{color}\n{name}\n\n")
}

fn entity_block(entity: &Entity) -> String {
    let geometry = match entity {
        Entity::Line { from, to, .. } => format!("_LINE\n{}\n{}\n\n", pt(*from), pt(*to)),
        Entity::Circle { center, radius, .. } => {
            format!("_CIRCLE\n{}\n{radius:.4}\n", pt(*center))
        }
        Entity::Rect { min, max, .. } => format!("_RECTANG\n{}\n{}\n", pt(*min), pt(*max)),
        Entity::Text {
            at, height, value, ..
        } => format!("_-TEXT\n{}\n{height:.4}\n0\n{value}\n", pt(*at)),
    };
    format!("_-LAYER\n_S\n{}\n\n{geometry}", entity.layer())
}

#[must_use]
pub fn render(drawing: &Drawing, output_name: &str) -> String {
    let layers: String = drawing
        .layers
        .iter()
        .map(|layer| layer_block(&layer.name, layer.color))
        .collect();
    let entities: String = drawing.entities.iter().map(entity_block).collect();
    format!(
        "_FILEDIA\n0\n_CMDECHO\n0\n{layers}{entities}_ZOOM\n_E\n_SAVEAS\n2018\n{output_name}\n_QUIT\n_Y\n"
    )
}
