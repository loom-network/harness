use super::*;

#[test]
fn lease_recovery_and_moderation() {
    let file = std::env::temp_dir().join(format!("harness-{}.json", Uuid::new_v4()));
    let mut state = Authority::open(&file).unwrap();
    let a = Identity {
        player: Uuid::new_v4(),
        session: Uuid::new_v4(),
        proxy: Uuid::new_v4(),
    };
    let b = Identity {
        session: Uuid::new_v4(),
        proxy: Uuid::new_v4(),
        ..a
    };
    let claim = |id| Request::Claim {
        id,
        name: "Player".into(),
    };
    assert_eq!(state.execute(claim(a), 1).unwrap().generation, 1);
    assert!(state.execute(claim(b), 2).unwrap().denied.is_some());
    state
        .execute(
            Request::Heartbeat {
                id: a,
                server: "hub".into(),
            },
            3,
        )
        .unwrap();
    drop(state);
    let mut state = Authority::open(&file).unwrap();
    let reply = state.execute(claim(b), 19).unwrap();
    assert_eq!(reply.generation, 2);
    assert_eq!(reply.destination.as_deref(), Some("hub"));
    state.execute(Request::Release { id: a }, 20).unwrap();
    let apply = |cmd: &str| Request::Moderate {
        operator: "operator".into(),
        player: b.player,
        command: cmd.into(),
        argument: "vip".into(),
        seconds: 3,
    };
    state.execute(apply("mute"), 21).unwrap();
    assert!(state.execute(apply("grant"), 21).is_err());
    let heartbeat = || Request::Heartbeat {
        id: b,
        server: "hub".into(),
    };
    let reply = state.execute(heartbeat(), 22).unwrap();
    assert!(reply.muted);
    assert!(!state.execute(heartbeat(), 25).unwrap().muted);
    state.execute(apply("kick"), 26).unwrap();
    assert!(state.execute(heartbeat(), 27).unwrap().denied.is_some());
    drop(state);
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_file(file.with_extension("lock")).unwrap();
}
