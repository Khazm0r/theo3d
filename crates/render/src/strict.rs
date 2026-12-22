//! Serde accepts positional arrays for structs by default. Look files are
//! a named interface, including nested settings and array elements.
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{fmt, marker::PhantomData};

pub(crate) struct Object<T>(pub T);
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        object(d).map(Self)
    }
}
pub(crate) fn object<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct Named<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Named<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Named(PhantomData))
}

pub(crate) fn optional<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Ok(Option::<Object<T>>::deserialize(d)?.map(|v| v.0))
}
/// Stop while parsing, before a long array of tiny objects can be expanded
/// into a large vector of default-filled materials or lights.
struct Bounded<T, const N: usize>(Vec<T>);
impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Bounded<T, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Items<T, const N: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for Items<T, N> {
            type Value = Bounded<T, N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "at most {N} items")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut values = vec![];
                while let Some(value) = seq.next_element()? {
                    if values.len() == N {
                        return Err(serde::de::Error::invalid_length(N + 1, &self));
                    }
                    values.push(value);
                }
                Ok(Bounded(values))
            }
        }
        d.deserialize_seq(Items(PhantomData))
    }
}
pub(crate) fn materials<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<crate::MaterialSpec>, D::Error> {
    let items = Bounded::<Object<_>, { theo_io::MAX_PARTS + 1 }>::deserialize(d)?;
    Ok(items.0.into_iter().map(|v| v.0).collect())
}
pub(crate) fn lights<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<crate::LightSpec>, D::Error> {
    let max = crate::world::MAX_LIGHTS;
    let items =
        Bounded::<Object<_>, { crate::world::MAX_LIGHTS }>::deserialize(d).map_err(|e| {
            let e = e.to_string();
            // Serde only counts items here. Name what to do instead.
            if e.starts_with("invalid length") {
                return serde::de::Error::custom(format!(
                    "at most {max} lights, join lamps that stand close together"
                ));
            }
            serde::de::Error::custom(e)
        })?;
    Ok(items.0.into_iter().map(|v| v.0).collect())
}
pub(crate) fn selectors<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    let items = Option::<Bounded<String, { theo_io::MAX_PARTS }>>::deserialize(d)?;
    Ok(items.map(|v| v.0))
}
