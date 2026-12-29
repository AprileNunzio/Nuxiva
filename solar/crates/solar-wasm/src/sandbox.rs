use solar_domain::{SolarError, SolarResult};
use wasmtime::{Config, Engine, Instance, Module, Store, StoreLimits, StoreLimitsBuilder};

const MAX_MODULE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub fuel: u64,
    pub memory_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            fuel: 5_000_000,
            memory_bytes: 16 * 1024 * 1024,
        }
    }
}

pub struct WasmSandbox {
    engine: Engine,
    module: Module,
    limits: Limits,
}

impl core::fmt::Debug for WasmSandbox {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WasmSandbox").finish_non_exhaustive()
    }
}

struct State {
    limits: StoreLimits,
}

impl WasmSandbox {
    pub fn load(bytes: &[u8], limits: Limits) -> SolarResult<Self> {
        if bytes.len() > MAX_MODULE_BYTES {
            return Err(SolarError::limit("solar.error.wasm.module_size"));
        }
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine =
            Engine::new(&config).map_err(|_| SolarError::integrity("solar.error.wasm.engine"))?;
        let module = Module::new(&engine, bytes)
            .map_err(|_| SolarError::invalid("solar.error.wasm.module"))?;
        if module.imports().next().is_some() {
            return Err(SolarError::denied("solar.error.wasm.imports_forbidden"));
        }
        Ok(Self {
            engine,
            module,
            limits,
        })
    }

    pub fn call(&self, export: &str, arg: i32) -> SolarResult<i32> {
        let mut store = Store::new(
            &self.engine,
            State {
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.limits.memory_bytes)
                    .instances(1)
                    .build(),
            },
        );
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(self.limits.fuel)
            .map_err(|_| SolarError::integrity("solar.error.wasm.fuel"))?;
        let instance = Instance::new(&mut store, &self.module, &[])
            .map_err(|_| SolarError::denied("solar.error.wasm.instantiate"))?;
        let func = instance
            .get_typed_func::<i32, i32>(&mut store, export)
            .map_err(|_| SolarError::not_found("solar.error.wasm.export"))?;
        func.call(&mut store, arg)
            .map_err(|_| SolarError::limit("solar.error.wasm.trap"))
    }
}
