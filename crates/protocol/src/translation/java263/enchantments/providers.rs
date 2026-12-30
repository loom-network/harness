use std::borrow::Cow;

use anyhow::Result;

use super::{Compound, Tag};

pub(super) fn block_state_schema(compound: &mut Compound<'_>) -> Result<()> {
    let kind = match kind(compound) {
        b"simple_state_provider" => b"minecraft:simple".as_slice(),
        b"weighted_state_provider" => b"minecraft:weighted",
        b"rotated_block_provider" => b"minecraft:rotated",
        b"randomized_int_state_provider" => b"minecraft:randomized_int",
        b"rule_based_state_provider" => b"minecraft:rule_based",
        b"noise_provider" => b"minecraft:noise",
        b"dual_noise_provider" => b"minecraft:dual_noise",
        b"noise_threshold_provider" => b"minecraft:noise_threshold",
        _ => {
            if compound
                .get(b"Name")
                .and_then(Tag::text)
                .is_some_and(|name| name.contains(&b':'))
            {
                compound.rename(b"Name", b"id");
                compound.rename(b"Properties", b"properties");
            }
            return Ok(());
        }
    };
    compound.set(b"type".as_slice(), Tag::string(kind)?);
    Ok(())
}

pub(super) fn rewrite_integer(compound: &mut Compound<'_>, key: &'static [u8]) -> Result<()> {
    if let Some(value) = compound.take(key) {
        compound.set(key, integer(value)?);
    }
    Ok(())
}

pub(super) fn rewrite_range(compound: &mut Compound<'_>, key: &[u8]) -> Result<()> {
    if let Some(Tag::Compound(range)) = compound.get_mut(key) {
        rewrite_integer(range, b"min")?;
        rewrite_integer(range, b"max")?;
    }
    Ok(())
}

pub(super) fn rewrite_float(compound: &mut Compound<'_>, key: &'static [u8]) -> Result<()> {
    if let Some(value) = compound.take(key) {
        compound.set(key, float(value)?);
    }
    Ok(())
}

fn integer(tag: Tag<'_>) -> Result<Tag<'_>> {
    if let Some(value) = number(&tag) {
        return Ok(Tag::Scalar(
            3,
            Cow::Owned(((value + 0.5).floor() as i32).to_be_bytes().to_vec()),
        ));
    }
    let Tag::Compound(mut object) = tag else {
        return Ok(tag);
    };
    match kind(&object) {
        b"binomial" => {
            rewrite_integer(&mut object, b"n")?;
            rewrite_float(&mut object, b"p")?;
            Ok(Tag::Compound(object))
        }
        b"score" if object.get(b"scale").and_then(number).unwrap_or(1.0) == 1.0 => {
            object.take(b"scale");
            Ok(Tag::Compound(object))
        }
        _ => unary(
            b"minecraft:from_float",
            unary(b"minecraft:round", float(Tag::Compound(object))?)?,
        ),
    }
}

fn float(tag: Tag<'_>) -> Result<Tag<'_>> {
    let Tag::Compound(mut object) = tag else {
        return Ok(tag);
    };
    match kind(&object) {
        b"uniform" | b"" => {
            object.set(b"type".as_slice(), Tag::string(b"minecraft:uniform")?);
            rewrite_float(&mut object, b"min")?;
            rewrite_float(&mut object, b"max")?;
        }
        b"binomial" => return unary(b"minecraft:from_int", integer(Tag::Compound(object))?),
        b"sum" => {
            if let Some(Tag::List(_, values)) = object.take(b"summands") {
                let entries = values
                    .into_iter()
                    .map(operand)
                    .collect::<Result<Vec<_>>>()?;
                object.set(b"inputs".as_slice(), Tag::List(10, entries));
            }
            object.set(b"type".as_slice(), Tag::string(b"minecraft:add")?);
        }
        b"score" => {
            let scale = object.take(b"scale");
            let converted = unary(b"minecraft:from_int", Tag::Compound(object))?;
            let Some(scale) = scale else {
                return Ok(converted);
            };
            object = typed(b"minecraft:mul")?;
            object.set(
                b"inputs".as_slice(),
                Tag::List(10, vec![converted, operand(scale)?]),
            );
        }
        _ => {}
    }
    Ok(Tag::Compound(object))
}

fn kind<'a>(object: &'a Compound<'_>) -> &'a [u8] {
    let name = object.get(b"type").and_then(Tag::text).unwrap_or_default();
    name.strip_prefix(b"minecraft:").unwrap_or(name)
}

fn number(tag: &Tag<'_>) -> Option<f64> {
    match tag {
        Tag::Scalar(1, data) => Some(f64::from(i8::from_be_bytes(data.as_ref().try_into().ok()?))),
        Tag::Scalar(2, data) => Some(f64::from(i16::from_be_bytes(
            data.as_ref().try_into().ok()?,
        ))),
        Tag::Scalar(3, data) => Some(f64::from(i32::from_be_bytes(
            data.as_ref().try_into().ok()?,
        ))),
        Tag::Scalar(4, data) => Some(i64::from_be_bytes(data.as_ref().try_into().ok()?) as f64),
        Tag::Scalar(5, data) => Some(f64::from(f32::from_be_bytes(
            data.as_ref().try_into().ok()?,
        ))),
        Tag::Scalar(6, data) => Some(f64::from_be_bytes(data.as_ref().try_into().ok()?)),
        _ => None,
    }
}

fn operand(tag: Tag<'_>) -> Result<Tag<'_>> {
    let result = float(tag)?;
    if matches!(result, Tag::Compound(_)) {
        return Ok(result);
    }
    let mut object = typed(b"minecraft:constant")?;
    object.set(b"value".as_slice(), result);
    Ok(Tag::Compound(object))
}

fn unary<'a>(kind: &[u8], input: Tag<'a>) -> Result<Tag<'a>> {
    let mut object = typed(kind)?;
    object.set(b"input".as_slice(), input);
    Ok(Tag::Compound(object))
}

fn typed<'a>(kind: &[u8]) -> Result<Compound<'a>> {
    let mut object = Compound::default();
    object.set(b"type".as_slice(), Tag::string(kind)?);
    Ok(object)
}
