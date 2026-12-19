//! JSON-specific decoding. Serde's default struct visitor also accepts
//! positional arrays, which would silently couple JSON to Rust field order.
use crate::model::real;
use serde::de::{Error, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::fmt;
use std::marker::PhantomData;
use theo_geom::Vec3;

#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct Object<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        d.deserialize_map(ObjectVisitor(PhantomData))
    }
}

#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
pub(crate) struct Real(pub f64);

impl<'de> Deserialize<'de> for Real {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Borrow the validated JSON literal. Deserializing directly to f64
        // would already have lost the distinction between 0 and underflow.
        let raw = <&RawValue>::deserialize(d)?;
        real(raw.get())
            .map(Self)
            .ok_or_else(|| D::Error::custom("expected a representable number"))
    }
}

pub(super) struct Triple(pub Vec3);

impl<'de> Deserialize<'de> for Triple {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = <[Real; 3]>::deserialize(d)?;
        Ok(Self(Vec3::from_array(v.map(|n| n.0))))
    }
}
