use super::*;

fn wasm(wat_text: &str) -> Vec<u8> {
    wat::parse_str(wat_text).expect("wat")
}

#[test]
fn runs_pure_function() {
    let module = wasm(
        r#"(module (func (export "run") (param i32) (result i32) local.get 0 i32.const 2 i32.mul))"#,
    );
    let sandbox = WasmSandbox::load(&module, Limits::default()).expect("load");
    assert_eq!(sandbox.call("run", 21).expect("call"), 42);
    assert!(sandbox.call("missing", 1).is_err());
}

#[test]
fn infinite_loop_is_stopped_by_fuel() {
    let module = wasm(
        r#"(module (func (export "run") (param i32) (result i32) (loop $l br $l) i32.const 0))"#,
    );
    let sandbox = WasmSandbox::load(
        &module,
        Limits {
            fuel: 10_000,
            ..Limits::default()
        },
    )
    .expect("load");
    assert!(sandbox.call("run", 0).is_err());
}

#[test]
fn imports_are_forbidden() {
    let module = wasm(
        r#"(module (import "env" "host" (func)) (func (export "run") (param i32) (result i32) local.get 0))"#,
    );
    assert!(WasmSandbox::load(&module, Limits::default()).is_err());
}

#[test]
fn memory_growth_is_capped() {
    let module = wasm(
        r#"(module (memory 1) (func (export "run") (param i32) (result i32) local.get 0 memory.grow))"#,
    );
    let sandbox = WasmSandbox::load(
        &module,
        Limits {
            memory_bytes: 2 * 65536,
            ..Limits::default()
        },
    )
    .expect("load");
    assert_eq!(sandbox.call("run", 1).expect("call"), 1);
    assert_eq!(sandbox.call("run", 100).expect("call"), -1);
}

#[test]
fn rejects_garbage_and_oversize() {
    assert!(WasmSandbox::load(b"not wasm", Limits::default()).is_err());
    assert!(WasmSandbox::load(&vec![0u8; 8 * 1024 * 1024 + 1], Limits::default()).is_err());
}
