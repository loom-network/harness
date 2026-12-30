use super::{Authority, Identity, QueueChange, Request};
use uuid::Uuid;

#[test]
fn queue_keeps_tickets_and_order_after_proxy_and_coordinator_restart() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!("harness-queue-{}.json", Uuid::new_v4()));
    let mut authority = Authority::open(&path)?;
    let identity = || Identity {
        player: Uuid::new_v4(),
        proxy: Uuid::new_v4(),
        session: Uuid::new_v4(),
    };
    let first = identity();
    let second = identity();
    let claim = |id| Request::Claim {
        id,
        name: "Player".into(),
    };
    let enter = |id| Request::Queue {
        id,
        change: QueueChange::Enter {
            route: "survival".into(),
            source: "hub".into(),
            timeout_seconds: 90,
        },
    };
    authority.execute(claim(first), 1)?;
    authority.execute(claim(second), 1)?;
    let leader = authority.execute(enter(first), 2)?.waiting.unwrap();
    let follower = authority.execute(enter(second), 3)?.waiting.unwrap();
    assert_eq!((leader.position, follower.position), (1, 2));
    authority.execute(Request::Release { id: first }, 4)?;
    drop(authority);

    let mut authority = Authority::open(&path)?;
    let replacement = Identity {
        player: first.player,
        ..identity()
    };
    let resumed = authority.execute(claim(replacement), 5)?.waiting.unwrap();
    assert_eq!(resumed.ticket, leader.ticket);
    assert_eq!(resumed.deadline, leader.deadline);
    assert_eq!(resumed.position, 1);
    let leave = |id| Request::Queue {
        id,
        change: QueueChange::Leave {
            ticket: leader.ticket,
        },
    };
    assert!(authority.execute(leave(first), 6).is_err());
    assert!(authority.execute(leave(replacement), 6)?.waiting.is_none());
    let head = authority.execute(enter(second), 7)?.waiting.unwrap();
    assert_eq!(head.ticket, follower.ticket);
    assert_eq!(head.position, 1);

    drop(authority);
    std::fs::remove_file(&path)?;
    std::fs::remove_file(path.with_extension("lock"))?;
    Ok(())
}
