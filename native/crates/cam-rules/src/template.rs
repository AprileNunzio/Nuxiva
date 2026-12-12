use nuxiva_cam_event::SceneEvent;

fn clean(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_control()).take(80).collect()
}

#[must_use]
pub fn render(template: &str, event: &SceneEvent) -> String {
    let at = event.at_ms / 1000;
    template
        .replace("{camera}", &clean(&event.camera))
        .replace("{room}", &clean(&event.room))
        .replace("{zone}", &clean(&event.zone))
        .replace("{kind}", event.kind.slug())
        .replace("{label}", &clean(&event.label))
        .replace("{text}", &clean(&event.text))
        .replace("{time}", &at.to_string())
}
