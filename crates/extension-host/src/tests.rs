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
            service_consumers: Default::default(),
            requires: Default::default(),
            addon_dependencies: Default::default(),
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

#[test]
fn resolves_required_and_optional_addons_in_dependency_order() {
    let mut dashboard = extension("dashboard", &["services"], Arc::new(TestExtension));
    dashboard.descriptor.addon_dependencies = serde_json::from_value(serde_json::json!({
        "optional": ["economy"]
    }))
    .unwrap();
    let mut economy = extension("economy", &["services"], Arc::new(TestExtension));
    economy
        .descriptor
        .provides
        .insert("economy.ledger".into(), 1);
    let mut standalone = vec![dashboard.clone()];
    services::order(&mut standalone).unwrap();
    assert!(
        Extensions {
            plugins: standalone
        }
        .service_versions("dashboard")
        .is_empty()
    );
    let mut plugins = vec![dashboard.clone(), economy.clone()];
    services::order(&mut plugins).unwrap();
    let resolved = Extensions { plugins };
    assert_eq!(
        resolved.names().collect::<Vec<_>>(),
        ["economy", "dashboard"]
    );
    assert_eq!(
        resolved.service_versions("dashboard").get("economy.ledger"),
        Some(&1)
    );
    assert!(resolved.service_versions("economy").is_empty());

    economy.descriptor.addon_dependencies = serde_json::from_value(serde_json::json!({
        "required": ["dashboard"]
    }))
    .unwrap();
    assert!(
        services::order(&mut vec![economy.clone()])
            .unwrap_err()
            .to_string()
            .contains("requires dashboard")
    );
    assert!(
        services::order(&mut vec![dashboard, economy])
            .unwrap_err()
            .to_string()
            .contains("cyclic")
    );
}

#[tokio::test]
async fn service_reads_enforce_consumer_access_and_forward_verified_permissions() {
    struct Ledger;
    impl Extension for Ledger {
        fn handle(&self, event: &Input) -> Result<Output, String> {
            assert!(matches!(event.event, Event::Service));
            assert_eq!(event.arguments["caller"], "dashboard");
            assert!(event.arguments.get("token").is_none());
            Ok(Output {
                reply: Some(serde_json::json!({"permissions": event.permissions})),
                ..Default::default()
            })
        }
    }
    let dashboard = extension("dashboard", &["services"], Arc::new(TestExtension));
    let mut economy = extension("economy", &["services"], Arc::new(Ledger));
    economy
        .descriptor
        .provides
        .insert("economy.ledger".into(), 1);
    economy
        .descriptor
        .service_consumers
        .insert("economy.ledger".into(), HashSet::from(["dashboard".into()]));
    let unrelated = extension("unrelated", &["services"], Arc::new(TestExtension));
    let extensions = Extensions {
        plugins: vec![economy, dashboard, unrelated],
    };
    let mut request = input(Event::WebRequest);
    request.permissions.push("harness.economy.audit".into());
    request.arguments = serde_json::json!({ "token": "test-session" });
    let call = harness_extension_api::Call {
        id: Uuid::nil(),
        service: "economy.ledger".into(),
        version: 1,
        method: "transactions".into(),
        data: serde_json::Value::Null,
    };
    assert!(
        extensions
            .read_service(request.clone(), "unrelated", call.clone())
            .await
            .is_err()
    );
    let reply = extensions
        .read_service(request, "dashboard", call)
        .await
        .unwrap();
    assert_eq!(
        reply,
        serde_json::json!({"permissions":["harness.economy.audit"]})
    );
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
