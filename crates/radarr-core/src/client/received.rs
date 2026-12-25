//! [`Received`], a decoded value together with the JSON it came from.

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, Range};

use serde::de::{DeserializeOwned, DeserializeSeed, Error as _, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

use super::transport::{decode, decode_seed};
use crate::error::DeserializationError;

/// A value Radarr sent, with the JSON it was decoded from.
///
/// It reads like the value itself, and [`into_inner`](Self::into_inner) takes
/// the value out, such as to edit it. A model leaves some details out: a
/// `null` field, an id of 0 and the exact text of a date or number.
/// [`json`](Self::json) and serializing keep them all.
///
/// # Examples
///
/// ```no_run
/// # async fn rename(client: &radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// for tag in client.tags().list().await? {
///     println!("{:?} was sent as {}", tag.label, tag.json());
///     if let Some(id) = tag.id {
///         let mut tag = tag.into_inner();
///         tag.label = Some("4k".to_owned());
///         client.tags().update(id, tag).await?;
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Received<T> {
    value: T,
    json: Box<RawValue>,
}

impl<T> Received<T> {
    /// Pairs `value` with the `json` it was decoded from.
    pub(crate) const fn new(value: T, json: Box<RawValue>) -> Self {
        Self { value, json }
    }

    /// Returns the JSON text, exactly as Radarr sent it.
    pub fn json(&self) -> &str {
        self.json.get()
    }

    /// Returns the decoded value, dropping the JSON.
    pub fn into_inner(self) -> T {
        self.value
    }

    /// The decoded value, for the client to complete with what Radarr says
    /// elsewhere; the JSON stays as it was received.
    pub(crate) const fn value_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T> Deref for Received<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

/// Shows the value alone.
impl<T: fmt::Debug> fmt::Debug for Received<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// Equal when both the decoded values and the JSON texts are.
impl<T: PartialEq> PartialEq for Received<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.json() == other.json()
    }
}

impl<T: Eq> Eq for Received<T> {}

/// Serializes the JSON Radarr sent. Only `serde_json` can write it as such;
/// for another format, serialize the value itself.
impl<T> Serialize for Received<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.json.serialize(serializer)
    }
}

/// Decodes a `T` and keeps its JSON, so that a raw
/// [`Request`](super::Request) can also ask for one. Only `serde_json` can
/// decode it.
impl<'de, T: DeserializeOwned> Deserialize<'de> for Received<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Box::<RawValue>::deserialize(deserializer)?;
        let value = serde_json::from_str(json.get()).map_err(|error| {
            // Its position counts from the start of this value, and the
            // deserializer adds its own.
            D::Error::custom(DeserializationError::from(error).message())
        })?;
        Ok(Self::new(value, json))
    }
}

/// Decodes a JSON response body from `endpoint` as one [`Received`] value.
pub(super) fn receive<T: DeserializeOwned>(
    body: &[u8],
    endpoint: &'static str,
) -> crate::Result<Received<T>> {
    // The value is decoded from the body, not from `json`, so that an error
    // names its position in the body.
    let value = decode(body, endpoint)?;
    let json = decode(body, endpoint)?;
    Ok(Received::new(value, json))
}

/// Decodes a JSON array from `endpoint`, each item keeping its own JSON.
pub(super) fn receive_list<T: DeserializeOwned>(
    body: &[u8],
    endpoint: &'static str,
) -> crate::Result<Vec<Received<T>>> {
    receive_range(body, endpoint, 0..usize::MAX).map(|(items, _total)| items)
}

/// Decodes the items at the positions in `range` of a JSON array from
/// `endpoint`, and returns them with the length of the whole array.
pub(super) fn receive_range<T: DeserializeOwned>(
    body: &[u8],
    endpoint: &'static str,
    range: Range<usize>,
) -> crate::Result<(Vec<Received<T>>, usize)> {
    let (values, total) =
        decode_seed::<RangeSeed<T>>(body, endpoint, RangeSeed(range.clone(), PhantomData))?;
    let (texts, _total) =
        decode_seed::<RangeSeed<&RawValue>>(body, endpoint, RangeSeed(range, PhantomData))?;
    let items = values
        .into_iter()
        .zip(texts)
        .map(|(value, json)| Received::new(value, json.to_owned()))
        .collect();
    Ok((items, total))
}

/// Decodes the items at these positions of a JSON array, skips the others and
/// counts them all.
struct RangeSeed<T>(Range<usize>, PhantomData<T>);

impl<'de, T: Deserialize<'de>> DeserializeSeed<'de> for RangeSeed<T> {
    type Value = (Vec<T>, usize);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for RangeSeed<T> {
    type Value = (Vec<T>, usize);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a sequence")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        let mut total = 0_usize;
        loop {
            if self.0.contains(&total) {
                let Some(value) = items.next_element()? else {
                    break;
                };
                values.push(value);
            } else if items.next_element::<IgnoredAny>()?.is_none() {
                break;
            }
            total = total.saturating_add(1);
        }
        Ok((values, total))
    }
}
