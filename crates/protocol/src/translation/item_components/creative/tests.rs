use super::*;
use crate::translation::Phase;

#[test]
fn translates_remapped_items_and_bounded_names_through_the_front_codec() -> Result<()> {
    for (target, wire_id) in [
        (Target::Java1213, 0x34),
        (Target::Java1214, 0x36),
        (Target::Java1215, 0x36),
        (Target::Java1216, 0x37),
        (Target::Java1218, 0x37),
        (Target::Java1219, 0x37),
        (Target::Java12111, 0x37),
        (Target::Java261, 0x38),
        (Target::Java262, 0x38),
        (Target::Java263, 0x39),
        (Target::Java264, 0x39),
        (Target::Java2641, 0x39),
    ] {
        let legacy = 800;
        let modern = target
            .registry_id(Registry::Item, Flow::Clientbound, legacy)
            .unwrap();
        let name = [8, 0, 4, b'T', b'e', b's', b't'];
        let mut packet = vec![wire_id, 0, 36, 7];
        varint(modern, &mut packet);
        packet.extend([1, 0]);
        varint(
            component_id(mapped(5, target)?.unwrap(), target)?,
            &mut packet,
        );
        if target >= Target::Java1215 {
            varint(name.len(), &mut packet);
        }
        packet.extend(name);
        let packet = target.read_front(Phase::Play, packet, false)?.unwrap();
        let mut expected = vec![0x32, 0, 36, 7];
        varint(legacy, &mut expected);
        expected.extend([1, 0, 5]);
        expected.extend(name);
        assert_eq!(
            target.translate(Phase::Play, Flow::Serverbound, &packet)?,
            Some(expected),
            "{target:?}"
        );
    }
    Ok(())
}

#[test]
fn clears_slots_and_rejects_unsupported_or_malformed_components() -> Result<()> {
    let target = Target::Java1216;
    assert_eq!(
        rewrite(0x32, &[0, 36, 0], target)?,
        Some(vec![0x32, 0, 36, 0])
    );
    assert_eq!(rewrite(0x32, &[0, 36, 1, 1, 1, 0, 0x7f, 0], target)?, None);
    assert!(rewrite(0x32, &[0, 36, 1, 1, 1, 0, 5, 4, 8], target).is_err());
    assert!(rewrite(0x32, &[0, 36, 1, 1, 1, 1, 5, 4, 8, 0, 1, b'A', 5], target).is_err());
    Ok(())
}
