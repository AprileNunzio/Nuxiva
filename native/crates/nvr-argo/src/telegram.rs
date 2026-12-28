use std::collections::BTreeSet;

use nuxiva_nvr_event::Event;

const MAX_TEXTS: usize = 5;
const MAX_CAMERA: usize = 64;

fn label_name(language: &str, label: &str) -> Option<&'static str> {
    let names: [&str; 5] = match language {
        "en" => ["Person", "Vehicle", "Animal", "Package", "Motion"],
        "fr" => ["Personne", "Véhicule", "Animal", "Colis", "Mouvement"],
        "es" => ["Persona", "Vehículo", "Animal", "Paquete", "Movimiento"],
        _ => ["Persona", "Veicolo", "Animale", "Pacco", "Movimento"],
    };
    let index = ["person", "vehicle", "animal", "package", "motion"]
        .iter()
        .position(|l| *l == label)?;
    names.get(index).copied()
}

fn preposition(language: &str) -> &'static str {
    match language {
        "en" => "on",
        "fr" => "sur",
        "es" => "en",
        _ => "su",
    }
}

#[must_use]
pub fn texts(events: &[Event], since_ms: u64, language: &str) -> Vec<String> {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut out = Vec::new();
    for e in events.iter().rev().filter(|e| e.start_ms > since_ms) {
        let Some(name) = label_name(language, &e.label) else {
            continue;
        };
        if e.camera.len() > MAX_CAMERA || !seen.insert((e.camera.clone(), e.label.clone())) {
            continue;
        }
        out.push(format!("{name} {} {}", preposition(language), e.camera));
        if out.len() >= MAX_TEXTS {
            break;
        }
    }
    out
}
