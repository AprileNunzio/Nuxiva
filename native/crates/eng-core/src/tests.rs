#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::{Value, json};

use crate::{EngError, evaluate};

fn run(input: &Value) -> Value {
    serde_json::from_str(&evaluate(&input.to_string()).unwrap()).unwrap()
}

fn close(value: &Value, expected: f64, tolerance: f64) {
    let got = value.as_f64().unwrap();
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn awg_area_matches_the_standard_table() {
    close(&json!(crate::wire::area_mm2(10)), 5.26, 0.02);
    close(&json!(crate::wire::area_mm2(18)), 0.823, 0.01);
}

#[test]
fn wire_drop_and_ampacity_are_calculated() {
    let out =
        run(&json!({"kind": "wire", "awg": 18, "current_a": 5, "length_m": 2, "voltage_v": 12}));
    assert_eq!(out["provenance"], "calculated");
    close(&out["values"]["round_trip_resistance_ohm"], 0.0969, 0.001);
    close(&out["values"]["voltage_drop_v"], 0.4845, 0.01);
    assert_eq!(out["verdict"], "fail");
    close(&out["values"]["suggested_awg"], 16.0, 0.01);
    let relaxed = run(
        &json!({"kind": "wire", "awg": 18, "current_a": 5, "length_m": 2, "voltage_v": 12, "max_drop_pct": 4.2}),
    );
    assert_eq!(relaxed["verdict"], "marginal");
}

#[test]
fn undersized_or_bundled_wire_fails() {
    let thin =
        run(&json!({"kind": "wire", "awg": 22, "current_a": 10, "length_m": 1, "voltage_v": 12}));
    assert_eq!(thin["verdict"], "fail");
    assert!(thin["values"]["suggested_awg"].as_f64().unwrap() < 22.0);
    let bundle = run(
        &json!({"kind": "wire", "awg": 14, "current_a": 12, "length_m": 1, "voltage_v": 24, "bundle": 12}),
    );
    close(&bundle["values"]["ampacity_a"], 10.0, 0.01);
    assert_eq!(bundle["verdict"], "fail");
}

#[test]
fn power_budget_gives_runtime_and_standard_fuse() {
    let out = run(&json!({
        "battery": {"voltage_v": 24, "capacity_ah": 10, "usable_pct": 80, "max_discharge_c": 5},
        "efficiency": 1.0,
        "loads": [{"voltage_v": 12, "current_a": 2, "duty": 0.5}, {"voltage_v": 24, "current_a": 1, "peak_current_a": 3}],
        "min_runtime_h": 1,
        "kind": "power_budget"
    }));
    close(&out["values"]["average_current_a"], 1.5, 0.01);
    close(&out["values"]["runtime_h"], 5.33, 0.05);
    close(&out["values"]["peak_current_a"], 4.0, 0.05);
    close(&out["values"]["suggested_fuse_a"], 5.0, 0.001);
    assert_eq!(out["verdict"], "pass");
}

#[test]
fn hydraulic_cylinder_matches_hand_calculation() {
    let out = run(
        &json!({"kind": "hydraulic_cylinder", "bore_mm": 40, "rod_mm": 20, "pressure_bar": 100, "flow_lpm": 6, "load_n": 6000}),
    );
    close(&out["values"]["extend_force_n"], 12_566.0, 5.0);
    close(&out["values"]["retract_force_n"], 9_425.0, 5.0);
    close(&out["values"]["extend_speed_mm_s"], 79.6, 0.2);
    assert_eq!(out["verdict"], "pass");
    let weak = run(
        &json!({"kind": "hydraulic_cylinder", "bore_mm": 20, "rod_mm": 10, "pressure_bar": 50, "flow_lpm": 2, "load_n": 5000}),
    );
    assert_eq!(weak["verdict"], "fail");
}

#[test]
fn hydraulic_line_flags_velocity_and_drop() {
    let thin = run(&json!({"kind": "hydraulic_line", "flow_lpm": 10, "id_mm": 4, "length_m": 2}));
    assert_eq!(thin["verdict"], "fail");
    let good = run(&json!({"kind": "hydraulic_line", "flow_lpm": 10, "id_mm": 10, "length_m": 2}));
    close(&good["values"]["velocity_m_s"], 2.12, 0.01);
    assert_eq!(good["verdict"], "pass");
}

#[test]
fn pump_power_and_supply_current() {
    let out = run(
        &json!({"kind": "hydraulic_pump", "flow_lpm": 6, "pressure_bar": 100, "supply_voltage_v": 24, "max_supply_current_a": 100}),
    );
    close(&out["values"]["hydraulic_power_w"], 1000.0, 0.5);
    close(&out["values"]["electrical_power_w"], 1000.0 / 0.68, 1.0);
    assert_eq!(out["verdict"], "pass");
}

#[test]
fn thermal_rise_is_checked() {
    let hot = run(&json!({"kind": "thermal", "power_w": 20, "ambient_c": 40, "rth_ja_c_w": 6}));
    close(&hot["values"]["junction_temp_c"], 160.0, 0.01);
    assert_eq!(hot["verdict"], "fail");
    let ok = run(
        &json!({"kind": "thermal", "power_w": 5, "ambient_c": 25, "rth_jc_c_w": 1, "rth_cs_c_w": 0.5, "rth_sa_c_w": 4}),
    );
    assert_eq!(ok["verdict"], "pass");
}

#[test]
fn mcu_pin_rules_catch_classic_mistakes() {
    let bad = run(&json!({"kind": "mcu_gpio", "wifi": true, "pins": [
        {"gpio": 34, "use": "output"}, {"gpio": 9, "use": "input"}, {"gpio": 4, "use": "adc"}, {"gpio": 4, "use": "input"}]}));
    assert_eq!(bad["verdict"], "fail");
    let warn = run(
        &json!({"kind": "mcu_gpio", "pins": [{"gpio": 12, "use": "input"}, {"gpio": 21, "use": "i2c"}, {"gpio": 22, "use": "i2c"}]}),
    );
    assert_eq!(warn["verdict"], "marginal");
    let fine = run(
        &json!({"kind": "mcu_gpio", "pins": [{"gpio": 21, "use": "i2c"}, {"gpio": 22, "use": "i2c"}, {"gpio": 18, "use": "pwm", "current_ma": 8}]}),
    );
    assert_eq!(fine["verdict"], "pass");
    let heavy = run(
        &json!({"kind": "mcu_gpio", "pins": [{"gpio": 18, "use": "output", "current_ma": 30}]}),
    );
    assert_eq!(heavy["verdict"], "fail");
}

#[test]
fn safety_critical_always_refers_to_a_professional() {
    let out = run(
        &json!({"kind": "wire", "awg": 10, "current_a": 1, "length_m": 1, "voltage_v": 12, "application": "safety_critical"}),
    );
    assert_eq!(out["verdict"], "refer_to_professional");
    assert_eq!(out["review_required"], true);
}

#[test]
fn hostile_input_is_rejected_with_codes() {
    let code = |value: &Value| evaluate(&value.to_string()).unwrap_err();
    assert_eq!(code(&json!({"kind": "nope"})), EngError::BadKind);
    assert_eq!(
        code(&json!({"kind": "wire", "awg": 17, "current_a": 1, "length_m": 1, "voltage_v": 12})),
        EngError::UnknownItem("gauge")
    );
    assert_eq!(
        code(&json!({"kind": "wire", "awg": 18, "current_a": -1, "length_m": 1, "voltage_v": 12})),
        EngError::BadField("current_a")
    );
    assert_eq!(
        code(
            &json!({"kind": "hydraulic_cylinder", "bore_mm": 20, "rod_mm": 20, "pressure_bar": 5, "flow_lpm": 1})
        ),
        EngError::BadField("rod_mm")
    );
    assert_eq!(
        code(
            &json!({"kind": "hydraulic_line", "flow_lpm": 1, "id_mm": 5, "length_m": 1, "fluid": "lava"})
        ),
        EngError::UnknownItem("fluid")
    );
    assert_eq!(evaluate("{").unwrap_err(), EngError::BadJson);
    assert_eq!(
        evaluate(&"x".repeat(crate::MAX_INPUT + 1)).unwrap_err(),
        EngError::TooLarge
    );
    assert_eq!(
        code(
            &json!({"kind": "power_budget", "battery": {"voltage_v": 12, "capacity_ah": 1}, "loads": []})
        ),
        EngError::BadField("loads")
    );
}

#[test]
fn joint_drive_matches_hand_calculation() {
    let out = run(
        &json!({"kind": "joint_drive", "mass_kg": 5, "lever_m": 0.4, "accel_rad_s2": 0, "gear_ratio": 50, "gear_efficiency": 0.8,
        "kt_nm_per_a": 0.05, "rated_current_a": 10, "joint_speed_deg_s": 60, "no_load_rpm": 6000}),
    );
    close(&out["values"]["joint_torque_nm"], 19.613, 0.01);
    close(&out["values"]["motor_torque_nm"], 0.4903, 0.001);
    close(&out["values"]["motor_current_a"], 9.806, 0.01);
    close(&out["values"]["motor_rpm"], 500.0, 0.01);
    assert_eq!(out["verdict"], "marginal");
    let weak = run(
        &json!({"kind": "joint_drive", "mass_kg": 20, "lever_m": 0.5, "gear_ratio": 10, "kt_nm_per_a": 0.03, "rated_current_a": 5}),
    );
    assert_eq!(weak["verdict"], "fail");
}

#[test]
fn body_load_uses_segment_fractions() {
    let out = run(
        &json!({"kind": "body_load", "body_mass_kg": 80, "suit_mass_kg": 20,
        "worn": [{"segment": "forearm", "mass_kg": 0.5}, {"segment": "trunk", "mass_kg": 8}]}),
    );
    close(&out["values"]["segment_mass_forearm_kg"], 1.28, 0.001);
    close(&out["values"]["suit_to_body_mass_ratio"], 0.25, 0.0001);
    assert_eq!(out["verdict"], "pass");
    let heavy = run(&json!({"kind": "body_load", "body_mass_kg": 70, "suit_mass_kg": 40}));
    assert_eq!(heavy["verdict"], "fail");
    let bad = evaluate(&json!({"kind": "body_load", "body_mass_kg": 70, "suit_mass_kg": 1, "worn": [{"segment": "tail", "mass_kg": 1}]}).to_string());
    assert_eq!(bad.unwrap_err(), EngError::UnknownItem("segment"));
}

#[test]
fn cantilever_beam_matches_hand_calculation() {
    let report = run(
        &json!({"kind": "beam", "section": "rect", "width_m": 0.02, "height_m": 0.04,
        "length_m": 0.5, "force_n": 400.0, "support": "cantilever", "load": "point",
        "yield_mpa": 250.0, "modulus_gpa": 200.0, "density_kg_m3": 7850.0}),
    );
    close(&report["values"]["max_moment_nm"], 200.0, 1e-6);
    close(&report["values"]["max_stress_mpa"], 37.5, 0.01);
    close(&report["values"]["deflection_mm"], 0.7813, 0.001);
    close(&report["values"]["mass_kg"], 3.14, 0.01);
    assert_eq!(report["verdict"], "pass");
    assert_eq!(report["provenance"], "calculated");
}

#[test]
fn overloaded_beam_fails_and_bad_support_is_rejected() {
    let report = run(
        &json!({"kind": "beam", "section": "round", "diameter_m": 0.01,
        "length_m": 1.0, "force_n": 2000.0, "support": "simply_supported", "load": "uniform",
        "yield_mpa": 250.0, "modulus_gpa": 70.0}),
    );
    assert_eq!(report["verdict"], "fail");
    let bad = json!({"kind": "beam", "section": "round", "diameter_m": 0.01, "length_m": 1.0,
        "force_n": 1.0, "support": "floating", "load": "point", "yield_mpa": 250.0, "modulus_gpa": 70.0});
    assert!(matches!(
        evaluate(&bad.to_string()),
        Err(EngError::BadField("support"))
    ));
    let hollow = json!({"kind": "beam", "section": "tube", "diameter_m": 0.01, "wall_m": 0.006,
        "length_m": 1.0, "force_n": 1.0, "support": "cantilever", "load": "point", "yield_mpa": 250.0, "modulus_gpa": 70.0});
    assert!(matches!(
        evaluate(&hollow.to_string()),
        Err(EngError::BadField("wall_m"))
    ));
}

#[test]
fn bolt_joint_uses_the_thread_stress_area() {
    let report = run(
        &json!({"kind": "bolt_joint", "diameter_mm": 8.0, "pitch_mm": 1.25,
        "bolts": 4, "tension_n": 8000.0, "shear_n": 0.0, "yield_mpa": 640.0}),
    );
    close(&report["values"]["stress_area_mm2"], 36.6, 0.2);
    close(&report["values"]["axial_stress_mpa"], 54.6, 0.3);
    assert_eq!(report["verdict"], "pass");
    let weak = run(
        &json!({"kind": "bolt_joint", "diameter_mm": 3.0, "pitch_mm": 0.5,
        "bolts": 1, "tension_n": 3000.0, "shear_n": 1000.0, "yield_mpa": 240.0}),
    );
    assert_eq!(weak["verdict"], "fail");
}

#[test]
fn fillet_weld_capacity_follows_the_throat() {
    let report = run(
        &json!({"kind": "weld_fillet", "leg_mm": 6.0, "length_mm": 100.0,
        "force_n": 20000.0, "filler_uts_mpa": 480.0}),
    );
    close(&report["values"]["throat_mm"], 4.2426, 0.001);
    close(&report["values"]["shear_stress_mpa"], 47.14, 0.02);
    close(&report["values"]["capacity_n"], 20365.0, 20.0);
    assert_eq!(report["verdict"], "marginal");
    let weak = run(
        &json!({"kind": "weld_fillet", "leg_mm": 3.0, "length_mm": 20.0,
        "force_n": 20000.0, "filler_uts_mpa": 480.0}),
    );
    assert_eq!(weak["verdict"], "fail");
}

#[test]
fn pid_loop_is_simulated_not_guessed() {
    let calm = run(
        &json!({"kind": "pid_loop", "plant_gain": 1.0, "plant_tau_s": 1.0,
        "kp": 4.0, "ki": 2.0, "kd": 0.0, "horizon_s": 20.0, "max_settling_s": 15.0}),
    );
    assert_eq!(calm["verdict"], "pass");
    close(&calm["values"]["diverged"], 0.0, 0.0);
    let wild = run(
        &json!({"kind": "pid_loop", "plant_gain": 1.0, "plant_tau_s": 0.2,
        "delay_s": 0.5, "kp": 40.0, "ki": 0.0, "horizon_s": 10.0}),
    );
    assert_eq!(wild["verdict"], "fail");
    let too_long = json!({"kind": "pid_loop", "plant_gain": 1.0, "plant_tau_s": 1.0,
        "kp": 1.0, "dt_s": 0.00001, "horizon_s": 1000.0});
    assert!(matches!(
        evaluate(&too_long.to_string()),
        Err(EngError::BadField("horizon_s"))
    ));
}

#[test]
fn sensor_chain_loses_bits_to_noise_and_checks_nyquist() {
    let report = run(
        &json!({"kind": "sensor_chain", "span": 3300.0, "resolution_needed": 10.0,
        "adc_bits": 12, "sample_rate_hz": 1000.0, "signal_bandwidth_hz": 100.0, "noise_rms": 3.3}),
    );
    close(&report["values"]["lsb"], 0.8057, 0.001);
    close(&report["values"]["effective_bits"], 10.0, 0.05);
    assert_eq!(report["verdict"], "pass");
    let aliased = run(
        &json!({"kind": "sensor_chain", "span": 3300.0, "resolution_needed": 10.0,
        "adc_bits": 12, "sample_rate_hz": 150.0, "signal_bandwidth_hz": 100.0}),
    );
    assert_eq!(aliased["verdict"], "fail");
}

#[test]
fn harness_finds_pin_conflicts_and_sizes_each_wire() {
    let ok = run(&json!({"kind": "harness", "connections": [
        {"net": "vcc", "from": "bat.plus", "to": "esp.vin", "current_a": 1.0, "length_m": 0.3, "voltage_v": 5.0},
        {"net": "gnd", "from": "bat.minus", "to": "esp.gnd", "current_a": 1.0, "length_m": 0.3, "voltage_v": 5.0},
        {"net": "servo1", "from": "esp.gpio18", "to": "servo.sig", "current_a": 0.05, "length_m": 0.2, "voltage_v": 3.3}]}));
    close(&ok["values"]["connections"], 3.0, 0.0);
    close(&ok["values"]["nets"], 3.0, 0.0);
    assert_eq!(ok["verdict"], "pass");
    assert!(ok["values"]["table"][0]["suggested_awg"].is_number());
    let clash = run(&json!({"kind": "harness", "connections": [
        {"net": "a", "from": "esp.gpio4", "to": "led.in", "current_a": 0.02, "length_m": 0.1, "voltage_v": 3.3},
        {"net": "b", "from": "esp.gpio4", "to": "buzzer.in", "current_a": 0.02, "length_m": 0.1, "voltage_v": 3.3}]}));
    assert_eq!(clash["verdict"], "fail");
    close(&clash["values"]["table"][0]["current_a"], 0.02, 1e-9);
    let bad = json!({"kind": "harness", "connections": [{"net": "x y", "from": "a.b", "to": "c.d",
        "current_a": 1.0, "length_m": 1.0, "voltage_v": 5.0}]});
    assert!(matches!(
        evaluate(&bad.to_string()),
        Err(EngError::BadField("net"))
    ));
    let looped = json!({"kind": "harness", "connections": [{"net": "x", "from": "a.b", "to": "a.b",
        "current_a": 1.0, "length_m": 1.0, "voltage_v": 5.0}]});
    assert!(matches!(
        evaluate(&looped.to_string()),
        Err(EngError::BadField("to"))
    ));
}

#[test]
fn critical_path_finds_the_longest_chain_and_rejects_cycles() {
    let report = run(
        &json!({"kind": "critical_path", "deadline_days": 20.0, "tasks": [
        {"id": "a", "days": 3}, {"id": "b", "days": 5, "after": ["a"]},
        {"id": "c", "days": 2, "after": ["a"]}, {"id": "d", "days": 4, "after": ["b", "c"]}]}),
    );
    close(&report["values"]["total_days"], 12.0, 1e-9);
    assert_eq!(report["values"]["critical_path"], json!(["a", "b", "d"]));
    let slack = report["values"]["schedule"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "c")
        .unwrap();
    close(&slack["slack"], 3.0, 1e-9);
    assert_eq!(report["verdict"], "pass");
    let late = run(
        &json!({"kind": "critical_path", "deadline_days": 10.0, "tasks": [
        {"id": "a", "days": 12}]}),
    );
    assert_eq!(late["verdict"], "fail");
    let cycle = json!({"kind": "critical_path", "tasks": [
        {"id": "a", "days": 1, "after": ["b"]}, {"id": "b", "days": 1, "after": ["a"]}]});
    assert!(matches!(
        evaluate(&cycle.to_string()),
        Err(EngError::BadField("after"))
    ));
    let unknown =
        json!({"kind": "critical_path", "tasks": [{"id": "a", "days": 1, "after": ["z"]}]});
    assert!(matches!(
        evaluate(&unknown.to_string()),
        Err(EngError::BadField("after"))
    ));
    let twice =
        json!({"kind": "critical_path", "tasks": [{"id": "a", "days": 1}, {"id": "a", "days": 2}]});
    assert!(matches!(
        evaluate(&twice.to_string()),
        Err(EngError::BadField("id"))
    ));
}

#[test]
fn cost_rollup_adds_contingency_and_checks_the_budget() {
    let report = run(
        &json!({"kind": "cost_rollup", "budget": 100.0, "contingency_pct": 10.0, "items": [
        {"name": "sensore", "qty": 4, "unit_price": 5.5, "lead_days": 7},
        {"name": "scheda", "qty": 1, "unit_price": 30.0, "lead_days": 14}]}),
    );
    close(&report["values"]["subtotal"], 52.0, 1e-9);
    close(&report["values"]["total_with_contingency"], 57.2, 1e-9);
    close(&report["values"]["max_lead_days"], 14.0, 1e-9);
    assert_eq!(report["verdict"], "pass");
    let over = run(&json!({"kind": "cost_rollup", "budget": 50.0, "items": [
        {"name": "x", "qty": 1, "unit_price": 60.0}]}));
    assert_eq!(over["verdict"], "fail");
}

#[test]
fn pv_system_sizes_array_battery_and_inverter() {
    let report = run(
        &json!({"kind": "pv_system", "daily_kwh": 6.0, "peak_sun_hours": 4.0,
        "system_losses": 0.25, "panel_wp": 400.0, "autonomy_days": 1.0, "depth_of_discharge": 0.8,
        "battery_voltage_v": 48.0, "peak_load_w": 3000.0, "max_panels": 3}),
    );
    close(&report["values"]["array_kwp"], 2.0, 1e-9);
    close(&report["values"]["panels"], 5.0, 1e-9);
    close(&report["values"]["battery_kwh_nominal"], 7.5, 1e-9);
    close(&report["values"]["battery_ah"], 156.25, 1e-6);
    close(&report["values"]["inverter_w"], 3750.0, 1e-9);
    assert_eq!(report["verdict"], "fail");
}

#[test]
fn heat_load_adds_fabric_and_ventilation_losses() {
    let report = run(
        &json!({"kind": "heat_load", "delta_t_k": 20.0, "volume_m3": 100.0,
        "air_changes_per_h": 0.5, "safety_margin": 1.0, "installed_power_w": 3000.0,
        "surfaces": [{"area_m2": 50.0, "u_w_m2k": 0.5}, {"area_m2": 10.0, "u_w_m2k": 2.0}]}),
    );
    close(&report["values"]["fabric_loss_w"], 900.0, 1e-6);
    close(&report["values"]["ventilation_loss_w"], 340.0, 1e-6);
    close(&report["values"]["required_power_w"], 1240.0, 1e-6);
    assert_eq!(report["verdict"], "pass");
    let weak = run(
        &json!({"kind": "heat_load", "delta_t_k": 20.0, "volume_m3": 100.0,
        "installed_power_w": 500.0, "surfaces": [{"area_m2": 50.0, "u_w_m2k": 0.5}]}),
    );
    assert_eq!(weak["verdict"], "fail");
}
