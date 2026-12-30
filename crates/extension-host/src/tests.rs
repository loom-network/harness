use super::*;
use harness_extension_api::Event;
use uuid::Uuid;

fn input(event: Event) -> Input {
    Input {
        path: Vec::new(),
        version: VERSION,
        now: 123,
        event_id: Uuid::new_v4(),
        state: None,
        config: None,
        locale: None,
        lang: Default::default(),
        store: Default::default(),
        event,
        player: Uuid::new_v4(),
        session: Uuid::new_v4(),
        name: "Tester".into(),
        server: "hub".into(),
        argument: "welcome".into(),
        arguments: serde_json::Value::Null,
        permissions: Vec::new(),
        targets: Vec::new(),
        network: None,
        interaction: None,
    }
}

fn module(version: u8, code: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module
        (memory (export "memory") 2)
        (func (export "harness_version") (result i32) i32.const {version})
        (func (export "harness_handle") (param i32 i32) (result i64) {code})
    )"#
    ))
    .unwrap()
}

#[test]
fn sandbox_limits_and_versions() {
    assert!(sandbox::Sandbox::compile(&module(2, "i64.const 0")).is_err());
    for code in [
        "unreachable",
        "loop br 0 end i64.const 0",
        "i64.const 65537",
    ] {
        let sandbox = sandbox::Sandbox::compile(&module(1, code)).unwrap();
        assert!(sandbox.handle(&input(Event::Login)).is_err());
    }
    let binary = wat::parse_str(r#"(module (import "host" "read" (func)))"#).unwrap();
    assert!(sandbox::Sandbox::compile(&binary).is_err());
}

struct TestExtension;
impl Extension for TestExtension {
    fn handle(&self, event: &Input) -> Result<Output, String> {
        Ok(Output {
            notice: Some(harness_ui::Text::Plain(format!("Welcome {}", event.name))),
            route: Some("hub".into()),
            ..Default::default()
        })
    }
}

fn extension(name: &str, capabilities: &[&str], handler: Arc<dyn Extension>) -> Plugin {
    Plugin {
        metrics: Default::default(),
        transaction: Default::default(),
        descriptor: Descriptor {
            name: name.into(),
            version: VERSION,
            subscriptions: Default::default(),
            jobs: Vec::new(),
            provides: Default::default(),
            requires: Default::default(),
            assets: None,
            web: None,
            pages: vec![],
            project: None,
            settings: None,
            lang: Default::default(),
            catalog: Default::default(),
            config: None,
            module: None,
            java_host: None,
            state: None,
            store: None,
            commands: vec!["welcome".into()],
            command_tree: Vec::new(),
            capabilities: capabilities.iter().map(|s| s.to_string()).collect(),
        },
        handler,
    }
}

#[tokio::test]
async fn isolated_extensions_and_capabilities() {
    let failed = sandbox::Sandbox::compile(&module(1, "unreachable")).unwrap();
    let plugins = Extensions {
        plugins: vec![
            extension("failing", &["events"], Arc::new(failed)),
            extension("welcome", &["routing"], Arc::new(TestExtension)),
        ],
    };
    assert_eq!(
        plugins.dispatch(input(Event::Login)).await.route.as_deref(),
        Some("hub")
    );
    let command = plugins.dispatch(input(Event::Command)).await;
    assert_eq!(
        command.notice,
        Some(harness_ui::Text::Plain("Welcome Tester".into()))
    );
    let restricted = Extensions {
        plugins: vec![extension("restricted", &[], Arc::new(TestExtension))],
    };
    assert!(
        restricted
            .dispatch(input(Event::Command))
            .await
            .route
            .is_none()
    );
}

#[tokio::test]
async fn wasm_routes_and_commands_use_distinct_capabilities() {
    fn plugin(name: &str, caps: &[&str], json: &str) -> Plugin {
        let escaped = json.replace('"', "\\22");
        let output = (32768_u64 << 32) | json.len() as u64;
        let bytes = wat::parse_str(format!(
            r#"(module
              (memory (export "memory") 1)
              (data (i32.const 32768) "{escaped}")
              (func (export "harness_version") (result i32) i32.const 1)
              (func (export "harness_handle") (param i32 i32) (result i64) i64.const {output})
            )"#
        ))
        .unwrap();
        let module = sandbox::Sandbox::compile(&bytes).unwrap();
        extension(name, caps, Arc::new(module))
    }
    let mut router = plugin("router", &["routing"], r#"{"route":"hub"}"#);
    router.descriptor.commands.clear();
    let commands = plugin(
        "commands",
        &[],
        r#"{"result":7,"notice":"Done","route":"other"}"#,
    );
    let plugins = Extensions {
        plugins: vec![router, commands],
    };
    let login = plugins.dispatch(input(Event::Login)).await;
    assert_eq!(login.route.as_deref(), Some("hub"));
    let result = plugins.dispatch(input(Event::Command)).await;
    assert_eq!(result.result, Some(7));
    assert_eq!(result.notice, Some(harness_ui::Text::Plain("Done".into())));
    assert!(result.route.is_none());
}
