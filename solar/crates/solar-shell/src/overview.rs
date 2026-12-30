use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use solar_overview::Overview;

use crate::{AppWindow, DeviceCell, FleetCell, HubCell, MemoryCell, OverviewData, StandbyCell};

const WEIGHT_CAP: usize = 200;

fn text(value: &str) -> SharedString {
    SharedString::from(value)
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

#[allow(clippy::cast_precision_loss)]
fn weight(total: usize) -> f32 {
    total.min(WEIGHT_CAP) as f32 / WEIGHT_CAP as f32
}

pub fn show_overview(window: &AppWindow, view: &Overview, motion: bool) {
    let data = window.global::<OverviewData>();
    data.set_memory(model(
        view.memory
            .iter()
            .map(|m| MemoryCell {
                label_key: text(m.level_key),
                count: SharedString::from(m.count.to_string()),
            })
            .collect(),
    ));
    data.set_memory_total(SharedString::from(view.memory_total.to_string()));
    data.set_memory_weight(weight(view.memory_total));
    data.set_hub(model(
        view.hub
            .iter()
            .map(|h| HubCell {
                service: text(&h.service),
                account: text(&h.account),
                level_key: text(h.level_key),
            })
            .collect(),
    ));
    data.set_audit_intact(view.audit_intact);
    data.set_audit_entries(SharedString::from(view.audit_entries.to_string()));
    data.set_fleet(model(
        view.fleet
            .iter()
            .map(|f| FleetCell {
                device: text(&f.device),
                state_key: text(if f.trusted {
                    "solar.device.trusted"
                } else {
                    "solar.device.pending"
                }),
                load: SharedString::from(f.load.to_string()),
                online: f.online,
                trusted: f.trusted,
            })
            .collect(),
    ));
    data.set_devices(model(
        view.devices
            .iter()
            .map(|d| DeviceCell {
                device: text(&d.device),
                state_key: text(d.state_key),
            })
            .collect(),
    ));
    data.set_standby(StandbyCell {
        role_key: text(view.standby.role_key),
        epoch: SharedString::from(view.standby.epoch.to_string()),
        proposal: view.standby.proposal_pending,
    });
    data.set_motion(motion);
}
