use crate::project::Project;
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};
use v8::{Global, Local, Module, PinScope};

use crate::SDK;
type ModuleHandle = Global<Module>;

#[derive(Default)]
struct Imports(HashMap<(i32, String), ModuleHandle>);

fn resolve<'s>(
    context: Local<'s, v8::Context>,
    specifier: Local<'s, v8::String>,
    _: Local<'s, v8::FixedArray>,
    parent: Local<'s, Module>,
) -> Option<Local<'s, Module>> {
    v8::callback_scope!(unsafe scope, context);
    let imports = context.get_slot::<Imports>()?;
    let name = specifier.to_rust_string_lossy(scope);
    let module = imports.0.get(&(parent.get_identity_hash().get(), name))?;
    Some(Local::new(scope, module))
}

fn compile(scope: &mut PinScope, name: &str, text: &str) -> Result<ModuleHandle> {
    let resource = v8::String::new(scope, name).context("Invalid module name")?;
    let code = v8::String::new(scope, text).context("Module source too large")?;
    let origin = v8::ScriptOrigin::new(
        scope,
        resource.into(),
        0,
        0,
        false,
        0,
        None,
        false,
        false,
        true,
        None,
    );
    let mut source = v8::script_compiler::Source::new(code, Some(&origin));
    v8::tc_scope!(let caught, scope);
    let module = v8::script_compiler::compile_module(caught, &mut source)
        .with_context(|| crate::exception(caught, name))?;
    Ok(Global::new(caught, module))
}

fn load_sdk(scope: &mut PinScope, imports: &mut Imports) -> Result<ModuleHandle> {
    let modules = SDK
        .iter()
        .map(|(name, source)| Ok((format!("./{name}"), compile(scope, name, source)?)))
        .collect::<Result<HashMap<_, _>>>()?;
    for module in modules.values() {
        let local = Local::new(scope, module);
        let id = local.get_identity_hash().get();
        for (name, dependency) in &modules {
            imports.0.insert((id, name.clone()), dependency.clone());
        }
    }
    Ok(modules["./harness.js"].clone())
}

struct Graph<'a> {
    project: &'a Project,
    sdk: ModuleHandle,
    modules: HashMap<PathBuf, ModuleHandle>,
    imports: Imports,
    size: usize,
}

impl Graph<'_> {
    fn load(&mut self, scope: &mut PinScope, path: &Path) -> Result<ModuleHandle> {
        if let Some(module) = self.modules.get(path) {
            return Ok(module.clone());
        }
        ensure!(self.modules.len() < 128, "Too many addon modules");
        let source = self.project.read(path)?;
        self.size += source.len();
        ensure!(self.size <= 4 * 1024 * 1024, "Addon source exceeds 4 MiB");
        let name = path
            .strip_prefix(&self.project.root)?
            .to_string_lossy()
            .replace('\\', "/");
        let module = compile(scope, &name, &source)?;
        self.modules.insert(path.to_owned(), module.clone());
        let local = Local::new(scope, &module);
        let requests = local.get_module_requests();
        for index in 0..requests.length() {
            let request = requests
                .get(scope, index)
                .context("Invalid module request")?;
            let request = Local::<v8::ModuleRequest>::try_from(request)
                .map_err(|_| anyhow::anyhow!("Invalid module request"))?;
            ensure!(
                request.get_import_attributes().length() == 0,
                "Unsupported import attributes"
            );
            let specifier = request.get_specifier().to_rust_string_lossy(scope);
            let dependency = if specifier == "harness" {
                self.sdk.clone()
            } else {
                let child = self.project.resolve(path, &specifier)?;
                self.load(scope, &child)?
            };
            self.imports
                .0
                .insert((local.get_identity_hash().get(), specifier), dependency);
        }
        Ok(module)
    }
}

pub fn evaluate<'s>(
    scope: &mut PinScope<'s, '_>,
    project: &Project,
) -> Result<Local<'s, v8::Value>> {
    let mut imports = Imports::default();
    let sdk = load_sdk(scope, &mut imports)?;
    let mut graph = Graph {
        project,
        sdk,
        modules: HashMap::new(),
        imports,
        size: 0,
    };
    let entry = graph.load(scope, &project.entry)?;
    let bootstrap = compile(
        scope,
        "harness:startup",
        &format!(
            "import {{ initialize }} from 'harness'; import * as addon from './entry'; \
         export default await initialize(addon, {});",
            serde_json::to_string(&project.name)?
        ),
    )?;
    let root = Local::new(scope, &bootstrap);
    let id = root.get_identity_hash().get();
    graph
        .imports
        .0
        .insert((id, "harness".into()), graph.sdk.clone());
    graph.imports.0.insert((id, "./entry".into()), entry);
    let context = scope.get_current_context();
    context.set_slot(Rc::new(graph.imports));
    v8::tc_scope!(let caught, scope);
    root.instantiate_module(caught, resolve)
        .with_context(|| crate::exception(caught, "Linking addon"))?;
    let evaluation = root
        .evaluate(caught)
        .with_context(|| crate::exception(caught, "Evaluating addon"))?;
    crate::settle(caught, evaluation)?;
    let namespace = root
        .get_module_namespace()
        .to_object(caught)
        .context("Missing addon exports")?;
    let key = v8::String::new(caught, "default").unwrap();
    namespace
        .get(caught, key.into())
        .context("Missing initialized addon")
}
