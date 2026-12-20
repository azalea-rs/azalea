use std::{
    any::{self, Any},
    marker::PhantomData,
};

use crate::{
    Codec, Defaultable, Interchangeable, MapCodec, Ops,
    error::{ReadError, ReadResult, WriteResult},
};

/// Represents a string value that must be matched exactly when decoding this
/// codec.
///
/// This is useful for representing enums with tag fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct StringLiteral<const S: &'static str>;
impl<const S: &'static str> Codec for StringLiteral<S> {
    fn codec_read<O: Ops>(ops: &O) -> ReadResult<Self> {
        let s = ops.get_string()?;
        if s == S {
            Ok(Self)
        } else {
            Err(ReadError::mismatched_literal(s.into(), S))
        }
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        O::create_string(S)
    }
}
impl<const S: &'static str> Defaultable for StringLiteral<S> {
    fn is_default(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug)]
pub struct FromLiteral<const S: &'static str, T> {
    _unused: PhantomData<T>,
}
impl<const S: &'static str, T> Default for FromLiteral<S, T> {
    fn default() -> Self {
        Self {
            _unused: Default::default(),
        }
    }
}
impl<const S: &'static str, T: const ConstFromStr + Codec + PartialEq> Codec for FromLiteral<S, T> {
    fn codec_read<O: Ops>(ops: &O) -> ReadResult<Self> {
        let attempt = T::codec_read(ops)?;
        let solution = const { T::const_from_str(S).expect("invalid variant") };
        if attempt == solution {
            Ok(Self::default())
        } else if let Ok(attempt_as_string) = String::codec_read(ops) {
            Err(ReadError::mismatched_literal(attempt_as_string.into(), S))
        } else {
            Err(ReadError::custom(format!(
                "mismatching FromLiteral, does not match {S}"
            )))
        }
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        let ident = const { T::const_from_str(S).expect("invalid variant") };
        ident.codec_write()
    }
}
impl<const S: &'static str, T: const ConstFromStr + Codec + PartialEq> Defaultable
    for FromLiteral<S, T>
{
    fn is_default(&self) -> bool {
        true
    }
}

/// Types that can be converted from a `&'static str` at compile-time.
///
/// Used for compile-time validation of `#[codec(tag_as = ...)]` tags.
pub const trait ConstFromStr: Sized {
    fn const_from_str(s: &str) -> Option<Self>;
}

/// A codec that always matches everything and writes nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct Drain;
impl Codec for Drain {
    fn codec_read<O: Ops>(_ops: &O) -> ReadResult<Self> {
        Ok(Self)
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        O::empty()
    }
}
impl MapCodec for Drain {
    fn codec_read_map_item<O: Ops>(
        _incomplete: &mut <Self as crate::Codec>::Incomplete,
        _k: &O,
        _v: &O,
    ) {
    }
    fn codec_write_to_map<O: Ops>(&self, _map: &mut Vec<(O, O)>) -> WriteResult<()> {
        Ok(())
    }
    fn get_and_reset_result<O: Ops>(
        _incomplete: &mut <Self as Codec>::Incomplete,
    ) -> ReadResult<()> {
        Ok(())
    }
}

/// `#[codec(with = CompactListCodec::<_>)]`
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CompactListCodec<T>(pub T);
impl<T: IntoIterator<Item = V> + FromIterator<V> + Clone, V: Codec + Any> Codec
    for CompactListCodec<T>
{
    fn codec_read<O: Ops>(ops: &O) -> ReadResult<Self> {
        let mut errors = Vec::new();
        match V::codec_read(ops) {
            Ok(v) => {
                return Ok(Self(T::from_iter([v])));
            }
            Err(e) => errors.push((any::type_name::<V>(), e)),
        }
        match Vec::<V>::codec_read(ops) {
            Ok(v) => return Ok(Self(T::from_iter(v))),
            Err(e) => errors.push((any::type_name::<Vec<V>>(), e)),
        }
        Err(ReadError::no_variants_matched(errors))
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        let v = self.0.clone().into_iter().collect::<Vec<V>>();
        if v.len() == 1 {
            v[0].codec_write()
        } else {
            v.codec_write()
        }
    }
}
impl<T> From<Vec<T>> for CompactListCodec<Vec<T>> {
    fn from(value: Vec<T>) -> Self {
        Self(value)
    }
}

impl<T> Interchangeable<CompactListCodec<Vec<T>>> for Vec<T> {
    fn interchangeable_into(self) -> CompactListCodec<Vec<T>> {
        CompactListCodec(self)
    }
    fn interchangeable_from(other: CompactListCodec<Vec<T>>) -> Self {
        other.0
    }
}
