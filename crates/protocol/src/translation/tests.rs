use super::{Encoding, Flow, Phase, Registry, Target, identify, registry_id, translate};
use crate::packet::{Fields, varint};

#[test]
fn packet_identity_depends_on_phase_and_direction() -> anyhow::Result<()> {
    let (login, payload) = identify(Phase::Login, Flow::Clientbound, &[2, 91])?;
    assert_eq!(login.name, "success");
    assert_eq!(login.encoding, Encoding::Rewrite(2));
    assert_eq!(payload, [91]);

    let (configuration, _) = identify(Phase::Configuration, Flow::Clientbound, &[3])?;
    assert_eq!(configuration.name, "finish_configuration");
    assert_eq!(configuration.encoding, Encoding::Same(3));

    let (switch, _) = identify(Phase::Play, Flow::Clientbound, &[0x69])?;
    assert_eq!(switch.name, "start_configuration");
    assert_eq!(switch.encoding, Encoding::Same(0x6f));

    let (acknowledgement, _) = identify(Phase::Play, Flow::Serverbound, &[0x0f])?;
    assert_eq!(acknowledgement.name, "configuration_acknowledged");
    assert_eq!(acknowledgement.encoding, Encoding::Same(0x0c));
    assert_eq!(
        translate(Phase::Play, Flow::Clientbound, &[0x7a, 0])?,
        Some(vec![0x81, 1, 0])
    );
    Ok(())
}

#[test]
fn nested_schema_changes_and_new_packets_require_handling() -> anyhow::Result<()> {
    let (contents, _) = identify(Phase::Play, Flow::Clientbound, &[0x13])?;
    assert_eq!(contents.name, "window_items");
    assert!(matches!(contents.encoding, Encoding::Rewrite(_)));

    let (dialog, _) = identify(Phase::Play, Flow::Serverbound, &[0x41])?;
    assert_eq!(dialog.name, "custom_click_action");
    assert_eq!(dialog.encoding, Encoding::Unmapped);

    assert!(identify(Phase::Login, Flow::Clientbound, &[0x80, 0x01]).is_err());
    assert!(identify(Phase::Login, Flow::Clientbound, &[0x80]).is_err());
    Ok(())
}

#[test]
fn rewrites_login_and_configuration_fields() -> anyhow::Result<()> {
    let mut success = vec![2];
    success.extend([0; 16]);
    success.extend([1, b'A', 0]);
    let mut strict_success = success.clone();
    strict_success.push(1);
    assert_eq!(
        translate(Phase::Login, Flow::Clientbound, &strict_success)?,
        Some(success)
    );
    let mut settings = vec![0, 5];
    settings.extend_from_slice(b"en_us");
    settings.extend([8, 0, 1, 0, 1, 0, 1]);
    let mut particle_settings = settings.clone();
    particle_settings.push(2);
    assert_eq!(
        translate(Phase::Configuration, Flow::Serverbound, &particle_settings)?,
        Some(settings)
    );
    Ok(())
}

#[test]
fn preserves_ground_flags_and_locked_world_time() -> anyhow::Result<()> {
    assert_eq!(
        translate(Phase::Play, Flow::Serverbound, &[0x20, 2])?,
        Some(vec![0x1d, 0])
    );
    assert_eq!(
        translate(Phase::Play, Flow::Serverbound, &[0x20, 3])?,
        Some(vec![0x1d, 1])
    );
    assert_eq!(translate(Phase::Play, Flow::Serverbound, &[0x0c])?, None);

    let mut clock = vec![0x64];
    clock.extend_from_slice(&1_i64.to_be_bytes());
    clock.extend_from_slice(&(-8_000_i64).to_be_bytes());
    let mut locked = vec![0x6a];
    locked.extend_from_slice(&1_i64.to_be_bytes());
    locked.extend_from_slice(&8_000_i64.to_be_bytes());
    locked.push(0);
    assert_eq!(
        translate(Phase::Play, Flow::Clientbound, &clock)?,
        Some(locked)
    );
    Ok(())
}

#[test]
fn translates_block_properties_and_rejects_missing_registry_entries() -> anyhow::Result<()> {
    let water_level = registry_id(Registry::BlockState, Flow::Clientbound, 84);
    assert_eq!(water_level, Some(90));
    assert_eq!(
        registry_id(Registry::BlockState, Flow::Serverbound, 90),
        Some(84)
    );
    assert_eq!(registry_id(Registry::Entity, Flow::Serverbound, 0), None);

    let mut block = vec![0x09];
    block.extend([0; 8]);
    block.push(84);
    let mut translated = block.clone();
    translated[0] = 0x08;
    translated[9] = 90;
    assert_eq!(
        translate(Phase::Play, Flow::Clientbound, &block)?,
        Some(translated)
    );
    Ok(())
}

#[test]
fn translates_command_argument_types_without_changing_the_graph() -> anyhow::Result<()> {
    let mut tree = vec![0x11, 2, 0, 1, 1, 0x12, 0];
    crate::packet::string("player", &mut tree);
    tree.push(53); // 1.21.1 UUID parser.
    crate::packet::string("minecraft:ask_server", &mut tree);
    tree.push(0);
    let mut modern = tree.clone();
    modern[0] = 0x10;
    modern[14] = 56; // 1.21.6 UUID parser.
    assert_eq!(
        translate(Phase::Play, Flow::Clientbound, &tree)?,
        Some(modern)
    );
    Ok(())
}

#[test]
fn applies_the_next_registry_transition_to_window_items() -> anyhow::Result<()> {
    let mut frame = vec![0x13, 0, 1, 1, 1];
    varint(1328, &mut frame); // 1.21.1 trial key.
    frame.extend([0, 0, 0]);
    for (target, item) in [(Target::Java1216, 1411), (Target::Java1218, 1412)] {
        let translated = target
            .translate(Phase::Play, Flow::Clientbound, &frame)?
            .expect("window contents");
        let mut fields = Fields::new(&translated);
        assert_eq!(fields.take(5)?, [0x12, 0, 1, 1, 1]);
        assert_eq!(fields.int()?, item);
        assert_eq!(fields.rest(), [0, 0, 0]);
        assert_eq!(
            target.registry_id(Registry::Item, Flow::Serverbound, item),
            Some(1328)
        );
    }
    assert_eq!(
        Target::Java1218.registry_id(Registry::Item, Flow::Serverbound, 1256),
        None
    );
    Ok(())
}

#[test]
fn preserves_renamed_chain_item_and_block_states() {
    let target = Target::Java1219;
    assert_eq!(
        target.registry_id(Registry::Item, Flow::Clientbound, 356),
        Some(399)
    );
    assert_eq!(
        target.registry_id(Registry::Item, Flow::Serverbound, 399),
        Some(356)
    );
    assert_eq!(
        target.registry_id(Registry::BlockState, Flow::Clientbound, 6776),
        Some(8048)
    );
}

#[test]
fn shifts_item_component_ids_in_added_and_removed_components() -> anyhow::Result<()> {
    let target = Target::Java12111;
    let legacy = [0x13, 0, 1, 1, 1, 1, 1, 1, 5, 8, 0, 1, b'A', 13, 0];
    let output = target
        .translate(Phase::Play, Flow::Clientbound, &legacy)?
        .expect("contents");
    assert_eq!(&output[8..], &[6, 8, 0, 1, b'A', 17, 0]);
    Ok(())
}

#[test]
fn translates_teleport_id_and_relative_velocity() -> anyhow::Result<()> {
    let mut position = vec![0x40];
    for coordinate in [12.0f64, 70.0, -8.0] {
        position.extend(coordinate.to_be_bytes());
    }
    position.extend(90.0f32.to_be_bytes());
    position.extend(0.0f32.to_be_bytes());
    position.extend([5, 0xac, 2]);

    let modern = translate(Phase::Play, Flow::Clientbound, &position)?.unwrap();
    assert_eq!(&modern[..3], &[0x41, 0xac, 2]);
    assert_eq!(&modern[3..27], &position[1..25]);
    assert_eq!(&modern[27..51], &[0; 24]);
    assert_eq!(&modern[51..59], &position[25..33]);
    assert_eq!(&modern[59..], &0xa5u32.to_be_bytes());
    Ok(())
}
