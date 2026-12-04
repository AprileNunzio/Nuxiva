#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::json;

use crate::tests::{close, run};
use crate::{EngError, evaluate};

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

#[test]
fn column_buckling_uses_the_euler_load() {
    let report = run(
        &json!({"kind": "column_buckling", "section": "rect", "width_m": 0.02, "height_m": 0.02,
        "length_m": 1.0, "axial_n": 5000.0, "modulus_gpa": 200.0, "yield_mpa": 250.0}),
    );
    close(&report["values"]["euler_critical_n"], 26_319.0, 5.0);
    close(&report["values"]["slenderness"], 173.2, 0.1);
    assert_eq!(report["values"]["euler_valid"], 1.0);
    assert_eq!(report["verdict"], "pass");
    let heavy = run(
        &json!({"kind": "column_buckling", "section": "rect", "width_m": 0.02, "height_m": 0.02,
        "length_m": 1.0, "axial_n": 20_000.0, "modulus_gpa": 200.0, "yield_mpa": 250.0}),
    );
    assert_eq!(heavy["verdict"], "fail");
}

#[test]
fn footing_checks_bearing_and_sliding() {
    let report = run(
        &json!({"kind": "footing", "axial_n": 100_000.0, "width_m": 1.0, "length_m": 1.0,
        "allowable_kpa": 150.0, "horizontal_n": 20_000.0, "friction_coefficient": 0.5}),
    );
    close(&report["values"]["bearing_pressure_kpa"], 100.0, 1e-6);
    close(&report["values"]["sliding_safety_factor"], 2.5, 1e-6);
    assert_eq!(report["verdict"], "pass");
    let weak = run(
        &json!({"kind": "footing", "axial_n": 100_000.0, "width_m": 0.5, "length_m": 0.5, "allowable_kpa": 150.0}),
    );
    assert_eq!(weak["verdict"], "fail");
}

#[test]
fn pallet_load_takes_the_better_orientation_and_the_weight_limit() {
    let report = run(
        &json!({"kind": "pallet_load", "box_length_cm": 40.0, "box_width_cm": 30.0, "box_height_cm": 20.0,
        "box_kg": 5.0, "pallet_length_cm": 120.0, "pallet_width_cm": 80.0, "max_height_cm": 160.0, "max_load_kg": 1000.0}),
    );
    close(&report["values"]["boxes_per_layer"], 8.0, 0.0);
    close(&report["values"]["layers"], 8.0, 0.0);
    close(&report["values"]["boxes"], 64.0, 0.0);
    close(&report["values"]["load_kg"], 320.0, 1e-6);
    let light = run(
        &json!({"kind": "pallet_load", "box_length_cm": 40.0, "box_width_cm": 30.0, "box_height_cm": 20.0,
        "box_kg": 5.0, "pallet_length_cm": 120.0, "pallet_width_cm": 80.0, "max_height_cm": 160.0, "max_load_kg": 100.0}),
    );
    close(&light["values"]["boxes"], 20.0, 0.0);
}

#[test]
fn dilution_solves_the_mixing_equation() {
    let report = run(
        &json!({"kind": "dilution", "stock_concentration": 10.0, "target_concentration": 1.0,
        "final_volume_ml": 100.0, "max_concentration": 2.0}),
    );
    close(&report["values"]["stock_ml"], 10.0, 1e-9);
    close(&report["values"]["solvent_ml"], 90.0, 1e-9);
    close(&report["values"]["dilution_factor"], 10.0, 1e-9);
    let up = json!({"kind": "dilution", "stock_concentration": 1.0, "target_concentration": 2.0, "final_volume_ml": 10.0});
    assert!(matches!(
        evaluate(&up.to_string()),
        Err(EngError::BadField("target_concentration"))
    ));
}

#[test]
fn small_circuits_match_hand_calculations() {
    let rc =
        run(&json!({"kind": "rc_filter", "r_ohm": 1000.0, "c_f": 1.0e-7, "target_hz": 1600.0}));
    close(&rc["values"]["corner_hz"], 1591.5, 0.1);
    assert_eq!(rc["verdict"], "pass");
    let led = run(&json!({"kind": "led_resistor", "supply_v": 5.0, "led_v": 2.0, "led_ma": 20.0}));
    close(&led["values"]["resistor_ohm"], 150.0, 1e-6);
    close(&led["values"]["resistor_power_w"], 0.06, 1e-6);
    let bad = json!({"kind": "led_resistor", "supply_v": 2.0, "led_v": 3.0, "led_ma": 20.0});
    assert!(matches!(
        evaluate(&bad.to_string()),
        Err(EngError::BadField("supply_v"))
    ));
    let div = run(
        &json!({"kind": "divider", "vin_v": 5.0, "r1_ohm": 10_000.0, "r2_ohm": 10_000.0, "target_v": 2.5}),
    );
    close(&div["values"]["vout_v"], 2.5, 1e-6);
    let loaded = run(
        &json!({"kind": "divider", "vin_v": 5.0, "r1_ohm": 10_000.0, "r2_ohm": 10_000.0, "load_ohm": 10_000.0, "target_v": 2.5}),
    );
    assert_eq!(loaded["verdict"], "fail");
}

#[test]
fn board_rules_follow_ipc_and_the_microstrip_formula() {
    let trace = run(
        &json!({"kind": "trace_width", "current_a": 1.0, "temp_rise_c": 10.0, "copper_oz": 1.0}),
    );
    close(&trace["values"]["min_width_mm"], 0.30, 0.01);
    let inner = run(&json!({"kind": "trace_width", "current_a": 1.0, "layer": "internal"}));
    assert!(
        inner["values"]["min_width_mm"].as_f64().unwrap()
            > trace["values"]["min_width_mm"].as_f64().unwrap()
    );
    let line = run(
        &json!({"kind": "microstrip", "line": "microstrip", "width_mm": 3.0, "height_mm": 1.6,
        "thickness_mm": 0.035, "er": 4.4, "target_ohm": 50.0}),
    );
    close(&line["values"]["impedance_ohm"], 49.4, 0.5);
    assert_eq!(line["verdict"], "pass");
    let wide = json!({"kind": "microstrip", "line": "microstrip", "width_mm": 10.0, "height_mm": 1.0, "er": 4.4});
    assert!(matches!(
        evaluate(&wide.to_string()),
        Err(EngError::BadField("width_mm"))
    ));
}

#[test]
fn link_budget_uses_free_space_loss() {
    let report = run(
        &json!({"kind": "link_budget", "tx_dbm": 14.0, "tx_gain_dbi": 2.0, "rx_gain_dbi": 2.0,
        "freq_mhz": 868.0, "distance_km": 5.0, "rx_sensitivity_dbm": -137.0}),
    );
    close(&report["values"]["free_space_loss_db"], 105.2, 0.1);
    close(&report["values"]["margin_db"], 39.8, 0.2);
    assert_eq!(report["verdict"], "pass");
    let far = run(
        &json!({"kind": "link_budget", "tx_dbm": 14.0, "freq_mhz": 868.0, "distance_km": 500.0, "rx_sensitivity_dbm": -120.0}),
    );
    assert_eq!(far["verdict"], "fail");
}
