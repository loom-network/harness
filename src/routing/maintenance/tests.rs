use super::{Destination, Move, Queue};
use crate::routing::control::Admission;
use uuid::Uuid;

fn admission() -> Admission {
    Admission {
        boot: Uuid::new_v4(),
        ticket: Uuid::new_v4(),
        session: Uuid::new_v4(),
        generation: 1,
        player: Uuid::new_v4(),
        name: "Player".into(),
        properties: Vec::new(),
        spawn: None,
        region: -1,
    }
}

#[test]
fn queue_requires_same_backend_boot_and_login_ticket() {
    let queue = Queue::default();
    let login = admission();
    let target = Destination {
        name: "prisons".into(),
        boot: Uuid::new_v4(),
    };
    queue.manual("hub", login.boot);
    queue
        .0
        .lock()
        .unwrap()
        .holds
        .get_mut("hub")
        .unwrap()
        .pending
        .insert(login.ticket, target.clone());

    let mut replacement = login.clone();
    replacement.ticket = Uuid::new_v4();
    assert!(matches!(queue.next("hub", &replacement), Move::Hold));
    replacement.boot = Uuid::new_v4();
    assert!(matches!(queue.next("hub", &replacement), Move::Automatic));
    assert_eq!(queue.0.lock().unwrap().reserved(&target), 1);

    let Move::Target(claim) = queue.next("hub", &login) else {
        panic!("Missing queued transfer")
    };
    assert_eq!(queue.0.lock().unwrap().reserved(&target), 1);
    assert!(matches!(queue.next("hub", &login), Move::Hold));
    queue.clear("hub");
    assert_eq!(queue.0.lock().unwrap().reserved(&target), 1);
    drop(claim);
    assert_eq!(queue.0.lock().unwrap().reserved(&target), 0);
}
