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

#[test]
fn replacement_proxy_recovers_only_committed_admissions() -> anyhow::Result<()> {
    let file = std::env::temp_dir().join(format!("harness-handoffs-{}.json", Uuid::new_v4()));
    let original = Identity {
        player: Uuid::new_v4(),
        session: Uuid::new_v4(),
        proxy: Uuid::new_v4(),
    };
    let replacement = Identity {
        session: Uuid::new_v4(),
        proxy: Uuid::new_v4(),
        ..original
    };
    let returning = Identity {
        session: Uuid::new_v4(),
        ..original
    };
    let claim = |id| Request::Claim {
        id,
        name: "Player".into(),
    };
    let handoff = |id, change| Request::Handoff { id, change };
    let endpoint = |id: Identity, server: &str| HandoffEndpoint {
        server: server.into(),
        address: "127.0.0.1:25566".parse().unwrap(),
        control: "127.0.0.1:25576".parse().unwrap(),
        boot: Uuid::new_v4(),
        ticket: Uuid::new_v4(),
        trace_id: Uuid::new_v4(),
        session: id.session,
        generation: 1,
    };
    let source = endpoint(original, "hub");
    let abandoned = endpoint(original, "mining");
    let target = endpoint(replacement, "survival");

    let mut state = Authority::open(&file)?;
    state.execute(claim(original), 1)?;
    state.execute(handoff(original, HandoffChange::Begin(source.clone())), 2)?;
    state.execute(handoff(original, HandoffChange::Commit(source.ticket)), 3)?;
    state.execute(
        handoff(original, HandoffChange::Begin(abandoned.clone())),
        4,
    )?;
    assert!(state.execute(claim(replacement), 8)?.denied.is_some());
    drop(state);

    let mut state = Authority::open(&file)?;
    let claimed = state.execute(claim(replacement), 30)?;
    assert_eq!(claimed.generation, 2);
    assert_eq!(claimed.destination.as_deref(), Some("hub"));
    let route = state
        .execute(handoff(replacement, HandoffChange::Read), 30)?
        .handoff
        .unwrap();
    assert_eq!(route.active, Some(source));
    assert_eq!(route.pending, Some(abandoned.clone()));
    for id in [original, replacement] {
        assert!(
            state
                .execute(handoff(id, HandoffChange::Commit(abandoned.ticket)), 31)
                .is_err()
        );
    }
    state.execute(
        handoff(replacement, HandoffChange::Cancel(abandoned.ticket)),
        32,
    )?;
    state.execute(
        handoff(replacement, HandoffChange::Begin(target.clone())),
        33,
    )?;
    state.execute(
        handoff(replacement, HandoffChange::Commit(target.ticket)),
        34,
    )?;
    state.execute(
        Request::Heartbeat {
            id: replacement,
            server: "hub".into(),
        },
        35,
    )?;
    drop(state);

    let mut state = Authority::open(&file)?;
    assert_eq!(
        state.execute(claim(returning), 70)?.destination.as_deref(),
        Some("survival")
    );
    let route = state
        .execute(handoff(returning, HandoffChange::Read), 70)?
        .handoff
        .unwrap();
    assert_eq!(route.active, Some(target));
    assert_eq!(route.pending, None);
    drop(state);
    std::fs::remove_file(&file)?;
    std::fs::remove_file(file.with_extension("lock"))?;
    Ok(())
}
