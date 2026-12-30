use super::*;

fn routes() -> Dispatcher {
    let mut tree = Dispatcher::default();
    tree.register(
        Node::literal("server")
            .runs()
            .then(Node::arg("id", Argument::Server).runs()),
    )
    .unwrap();
    tree.register(
        Node::literal("test").requires("ops").then(
            Node::arg(
                "amount",
                Argument::Integer {
                    min: Some(1),
                    max: Some(10),
                },
            )
            .then(Node::arg("reason", Argument::String).runs()),
        ),
    )
    .unwrap();
    tree
}

#[test]
fn parse_bounds_quotes_permissions_and_partial_completion() {
    let mut context = Context::default();
    let tree = routes();
    assert!(tree.parse("test 1 text", &context).is_err());
    assert!(!tree.suggest("/t", &context).values.contains(&"test".into()));
    context.permissions.insert("ops".into());
    assert!(tree.parse("test 0 text", &context).is_err());
    assert!(tree.parse("test 1", &context).is_err());
    assert!(tree.parse("test 1 \"unterminated", &context).is_err());
    let request = tree.parse("test 1 \"two words\"", &context).unwrap();
    assert_eq!(
        request.arguments["reason"],
        Value::String("two words".into())
    );
    context.servers.insert("survival".into());
    let result = tree.suggest("/server sur", &context);
    assert_eq!((result.start, result.length), (8, 3));
    assert_eq!(result.values, ["survival"]);
}

#[test]
fn resolve_players_and_redirect() {
    let mut tree = routes();
    tree.register(Node::literal("msg").then(
        Node::arg("player", Argument::Player).then(Node::arg("text", Argument::Greedy).runs()),
    ))
    .unwrap();
    let mut alias = Node::literal("tell");
    alias.redirect = Some("msg".into());
    tree.register(alias).unwrap();
    let mut context = Context::default();
    let id = Uuid::from_u128(1);
    context.players.insert("Test".into(), id);
    let result = tree.parse("tell test hello world", &context).unwrap();
    assert_eq!(result.command, "msg");
    assert_eq!(result.arguments["player"], Value::Player(id));
    assert_eq!(
        result.arguments["text"],
        Value::String("hello world".into())
    );
    assert_eq!(tree.suggest("/tell Te", &context).values, ["Test"]);
}

#[test]
fn merge_keeps_original_nodes_and_omits_denied_commands() {
    let data = [0x11, 2, 0, 1, 1, 5, 0, 3, b's', b'a', b'y', 0];
    let result = merge(&data, &routes(), &Context::default()).unwrap();
    assert!(result.windows(3).any(|w| w == b"say"));
    assert!(result.windows(6).any(|w| w == b"server"));
    assert!(!result.windows(4).any(|w| w == b"test"));
    assert!(merge(&result, &routes(), &Context::default()).is_ok());
    assert!(merge(&data[..4], &routes(), &Context::default()).is_err());
}

#[test]
fn player_fork_runs_once_per_distinct_target() {
    let mut tree = Dispatcher::default();
    tree.register(Node::literal("status").runs()).unwrap();
    let mut targets = Node::arg("targets", Argument::Players);
    targets.fork = true;
    targets.redirect = Some("status".into());
    tree.register(Node::literal("each").then(targets)).unwrap();
    let mut ctx = Context::default();
    ctx.players.insert("A".into(), Uuid::from_u128(1));
    ctx.players.insert("B".into(), Uuid::from_u128(2));
    let branches = tree.parse("each A,B,A", &ctx).unwrap().branches();
    assert_eq!(branches.len(), 2);
    assert_eq!(
        branches[0].arguments["targets"],
        Value::Player(Uuid::from_u128(1))
    );
    assert_eq!(branches[1].path, ["status"]);
}
