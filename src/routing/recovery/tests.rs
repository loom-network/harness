use super::Journal;
use anyhow::Result;
use harness_coordination::{HandoffChange, HandoffEndpoint};
use uuid::Uuid;

fn seat(server: &str) -> HandoffEndpoint {
    HandoffEndpoint {
        server: server.into(),
        address: "127.0.0.1:25566".parse().unwrap(),
        control: "127.0.0.1:25576".parse().unwrap(),
        boot: Uuid::new_v4(),
        ticket: Uuid::new_v4(),
        trace_id: Uuid::new_v4(),
        session: Uuid::new_v4(),
        generation: 1,
    }
}

#[tokio::test]
async fn replacement_owner_is_published_only_after_commit() -> Result<()> {
    let directory = std::env::temp_dir().join(format!("harness-handoff-{}", Uuid::new_v4()));
    let source = seat("hub");
    let target = seat("survival");
    let player = Uuid::new_v4();
    let journal = Journal::open(directory.clone())?;
    assert!(Journal::open(directory.clone()).is_err());
    journal
        .update(player, HandoffChange::Begin(source.clone()))
        .await?;
    journal
        .update(player, HandoffChange::Commit(source.ticket))
        .await?;
    let replayed = journal
        .update(player, HandoffChange::Begin(source.clone()))
        .await?;
    assert!(replayed.is_settled_at(source.ticket));
    journal
        .update(player, HandoffChange::Begin(target.clone()))
        .await?;
    assert!(
        journal
            .update(player, HandoffChange::Begin(seat("other")))
            .await
            .is_err()
    );
    drop(journal);

    let journal = Journal::open(directory.clone())?;
    let record = journal.update(player, HandoffChange::Read).await?;
    assert_eq!(record.active, Some(source.clone()));
    assert_eq!(record.pending, Some(target.clone()));
    assert!(
        journal
            .update(player, HandoffChange::Commit(Uuid::new_v4()))
            .await
            .is_err()
    );
    journal
        .update(player, HandoffChange::Forget(source.ticket))
        .await?;
    journal
        .update(player, HandoffChange::Commit(target.ticket))
        .await?;
    journal
        .update(player, HandoffChange::Commit(target.ticket))
        .await?;
    drop(journal);

    let journal = Journal::open(directory.clone())?;
    journal
        .update(player, HandoffChange::Cancel(target.ticket))
        .await?;
    journal
        .update(player, HandoffChange::Forget(source.ticket))
        .await?;
    let record = journal.update(player, HandoffChange::Read).await?;
    assert_eq!(record.active, Some(target.clone()));
    assert_eq!(record.pending, None);
    journal
        .update(player, HandoffChange::Forget(target.ticket))
        .await?;
    assert_eq!(
        journal.update(player, HandoffChange::Read).await?.active,
        None
    );
    drop(journal);
    std::fs::remove_file(directory.join("proxy.lock"))?;
    std::fs::remove_dir(directory)?;
    Ok(())
}
