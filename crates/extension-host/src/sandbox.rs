use anyhow::{Context, Result, ensure};
use harness_extension_api::{Extension, Input, Output, VERSION};
use std::path::Path;
use wasmi::{Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

pub struct Sandbox {
    engine: Engine,
    module: Module,
}

impl Sandbox {
    pub fn load(path: &Path) -> Result<Self> {
        ensure!(
            path.metadata()?.len() <= 1024 * 1024,
            "Extension module too large"
        );
        Self::compile(&std::fs::read(path)?)
    }

    pub(super) fn compile(bytes: &[u8]) -> Result<Self> {
        let mut config = wasmi::Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes)?;
        ensure!(module.imports().next().is_none(), "Host imports disabled");
        let sandbox = Self { engine, module };
        sandbox.instance()?;
        Ok(sandbox)
    }

    fn instance(&self) -> Result<(Store<StoreLimits>, wasmi::Instance)> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(4 * 1024 * 1024)
            .memories(1)
            .instances(1)
            .tables(1)
            .table_elements(256)
            .build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|limits| limits);
        store.set_fuel(12_000_000)?;
        let linker = Linker::new(&self.engine);
        let instance = linker
            .instantiate(&mut store, &self.module)?
            .start(&mut store)?;
        let version = instance.get_typed_func::<(), i32>(&store, "harness_version")?;
        ensure!(
            version.call(&mut store, ())? == i32::from(VERSION),
            "Incompatible extension version"
        );
        instance.get_typed_func::<(i32, i32), i64>(&store, "harness_handle")?;
        Ok((store, instance))
    }

    fn execute(&self, input: &Input) -> Result<Output> {
        let (mut store, instance) = self.instance()?;
        let memory = instance
            .get_memory(&store, "memory")
            .context("Missing memory")?;
        let data = serde_json::to_vec(input)?;
        ensure!(data.len() <= 65536, "Extension input exceeds budget");
        let offset = if instance.get_export(&store, "harness_alloc").is_some() {
            let alloc = instance.get_typed_func::<i32, i32>(&store, "harness_alloc")?;
            alloc.call(&mut store, data.len() as i32)?
        } else {
            0
        };
        memory.write(&mut store, offset as usize, &data)?;
        let handle = instance.get_typed_func::<(i32, i32), i64>(&store, "harness_handle")?;
        let result = handle.call(&mut store, (offset, data.len() as i32))? as u64;
        let length = result as u32 as usize;
        ensure!(length <= 65536, "Extension output exceeds budget");
        if length == 0 {
            return Ok(Output::default());
        }
        let mut bytes = vec![0; length];
        memory.read(&store, (result >> 32) as usize, &mut bytes)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

impl Extension for Sandbox {
    fn handle(&self, event: &Input) -> Result<Output, String> {
        self.execute(event).map_err(|error| error.to_string())
    }
}
