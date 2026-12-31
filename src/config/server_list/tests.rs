use super::*;

#[test]
fn renders_configured_status_with_live_variables_and_colored_hover() -> Result<()> {
    let listing: ServerList = serde_json::from_value(json!({
        "online": 17, "max": 37,
        "motd": [
            { "left": "<red>Hi</red>", "center": "{total_players}/{capacity}", "right": "{route}" },
            { "center": "{version} · {ready_servers}" }
        ],
        "playerList": [{ "left": "<gold>Players</gold>", "right": "{online}/{max}" }]
    }))?;
    listing.validate()?;
    let response = listing.render(Status {
        route: "hub",
        version: "1.21.1",
        protocol: 767,
        online: 3,
        capacity: 128,
        ready: 2,
    })?;
    let parts = response["description"]["extra"].as_array().unwrap();
    assert!(
        parts
            .iter()
            .any(|part| part["text"] == "Hi" && part["color"] == "red")
    );
    assert!(parts.iter().any(|part| part["text"] == "3/128"));
    assert!(parts.iter().any(|part| part["text"] == "hub"));
    assert_eq!(parts.iter().filter(|part| part["text"] == "\n").count(), 1);
    assert_eq!(response["players"]["online"], 17);
    assert_eq!(response["players"]["max"], 37);
    let hover = response["players"]["sample"][0]["name"].as_str().unwrap();
    assert!(hover.contains("§6Players"));
    assert!(hover.ends_with("17/37"));
    Ok(())
}

#[test]
fn saves_optional_overrides_and_can_replace_them() -> Result<()> {
    let directory = std::env::temp_dir().join(format!("harness-listing-{}", Uuid::new_v4()));
    fs::create_dir(&directory)?;
    let result = (|| -> Result<()> {
        let listing: ServerList =
            serde_json::from_value(json!({"online": 17, "motd": [{"center":"Test"}]}))?;
        listing.save(&directory)?;
        let stored = ServerList::load(&directory)?;
        assert_eq!(stored.online, Some(17));
        assert_eq!(stored.max, None);
        assert_eq!(stored.motd[0].center, "Test");
        ServerList::default().save(&directory)?;
        assert!(ServerList::load(&directory)?.motd.is_empty());
        Ok(())
    })();
    let _ = fs::remove_file(directory.join(FILE));
    let _ = fs::remove_dir(directory);
    result
}
