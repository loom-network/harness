use std::borrow::Cow;

use anyhow::{Result, ensure};

use super::{MAX_DEPTH, child, length, name};
use crate::packet::Fields;

pub(in crate::translation) enum Tag<'a> {
    Scalar(u8, Cow<'a, [u8]>),
    List(u8, Vec<Tag<'a>>),
    Compound(Compound<'a>),
}

#[derive(Default)]
pub(in crate::translation) struct Compound<'a>(Vec<(Cow<'a, [u8]>, Tag<'a>)>);

impl<'a> Tag<'a> {
    pub(in crate::translation) fn read(fields: &mut Fields<'a>) -> Result<Self> {
        let kind = fields.byte()?;
        Self::payload(fields, kind, 0)
    }

    fn payload(fields: &mut Fields<'a>, kind: u8, depth: usize) -> Result<Self> {
        ensure!(depth < MAX_DEPTH, "NBT depth limit exceeded");
        match kind {
            10 => {
                let mut compound = Compound::default();
                loop {
                    let kind = fields.byte()?;
                    if kind == 0 {
                        break;
                    }
                    let key = name(fields)?;
                    let tag = Self::payload(fields, kind, depth + 1)?;
                    compound.0.push((Cow::Borrowed(key), tag));
                }
                Ok(Self::Compound(compound))
            }
            9 => {
                let inner = fields.byte()?;
                let count = length(fields)?;
                ensure!(count <= fields.rest().len(), "Invalid NBT list length");
                let mut entries = Vec::new();
                for _ in 0..count {
                    entries.push(Self::payload(fields, inner, depth + 1)?);
                }
                Ok(Self::List(inner, entries))
            }
            kind => Ok(Self::Scalar(kind, Cow::Borrowed(child(fields, kind)?))),
        }
    }

    pub(in crate::translation) fn write(self, output: &mut Vec<u8>) -> Result<()> {
        output.push(self.kind());
        self.write_payload(output)
    }

    fn write_payload(self, output: &mut Vec<u8>) -> Result<()> {
        match self {
            Self::Scalar(_, bytes) => output.extend_from_slice(&bytes),
            Self::List(kind, values) => {
                output.push(kind);
                output.extend((values.len() as i32).to_be_bytes());
                for value in values {
                    ensure!(value.kind() == kind, "Invalid NBT list element type");
                    value.write_payload(output)?;
                }
            }
            Self::Compound(compound) => {
                for (name, tag) in compound.0 {
                    output.push(tag.kind());
                    write_string(&name, output)?;
                    tag.write_payload(output)?;
                }
                output.push(0);
            }
        }
        Ok(())
    }

    fn kind(&self) -> u8 {
        match self {
            Self::Scalar(kind, _) => *kind,
            Self::List(_, _) => 9,
            Self::Compound(_) => 10,
        }
    }

    pub(in crate::translation) fn string(value: &[u8]) -> Result<Self> {
        let mut encoded = Vec::with_capacity(value.len() + 2);
        write_string(value, &mut encoded)?;
        Ok(Self::Scalar(8, Cow::Owned(encoded)))
    }

    pub(in crate::translation) fn text(&self) -> Option<&[u8]> {
        match self {
            Self::Scalar(8, data) => data.get(2..),
            _ => None,
        }
    }
}

impl<'a> Compound<'a> {
    pub(in crate::translation) fn get(&self, key: &[u8]) -> Option<&Tag<'a>> {
        self.0
            .iter()
            .find(|(name, _)| name.as_ref() == key)
            .map(|(_, tag)| tag)
    }

    pub(in crate::translation) fn get_mut(&mut self, key: &[u8]) -> Option<&mut Tag<'a>> {
        self.0
            .iter_mut()
            .find(|(name, _)| name.as_ref() == key)
            .map(|(_, tag)| tag)
    }

    pub(in crate::translation) fn take(&mut self, key: &[u8]) -> Option<Tag<'a>> {
        let index = self.0.iter().position(|(name, _)| name.as_ref() == key)?;
        Some(self.0.remove(index).1)
    }

    pub(in crate::translation) fn set(&mut self, key: impl Into<Cow<'a, [u8]>>, value: Tag<'a>) {
        let key = key.into();
        if let Some(previous) = self.get_mut(&key) {
            *previous = value;
        } else {
            self.0.push((key, value));
        }
    }

    pub(in crate::translation) fn rename(&mut self, from: &[u8], to: &'a [u8]) {
        if let Some(value) = self.take(from) {
            self.set(to, value);
        }
    }

    pub(in crate::translation) fn values_mut(&mut self) -> impl Iterator<Item = &mut Tag<'a>> {
        self.0.iter_mut().map(|(_, tag)| tag)
    }
}

fn write_string(value: &[u8], output: &mut Vec<u8>) -> Result<()> {
    output.extend(u16::try_from(value.len())?.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}
