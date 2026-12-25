//! What a decoded model holds in its typed fields, and which JSON keys no field
//! took.
//!
//! A model whose field has the wrong wire name still decodes: the key lands in
//! the model's `extra` map, and equals the same JSON decoded again. The `Debug`
//! output shows it: it names every model, every field, and the keys of every
//! `extra`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use radarr_core::Received;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The fields of the models inside one decoded value.
#[derive(Debug, Default)]
pub(crate) struct DecodedFields {
    /// Each field, as `Model.field`, and whether any model holds a value in it.
    pub(crate) fields: BTreeMap<String, bool>,
    /// Each JSON key left in an `extra` map, as `Model.key`.
    pub(crate) leftover: Vec<String>,
}

/// Reads the fields of every model inside `decoded` from its pretty `Debug`
/// output, where a model's members sit one level below the line that opens it.
pub(crate) fn decoded_fields(decoded: &impl Debug) -> DecodedFields {
    let mut read = DecodedFields::default();
    // The indentation and name of each model the current line is inside.
    let mut models: Vec<(usize, String)> = Vec::new();
    let mut in_extra = false;
    for line in format!("{decoded:#?}").lines() {
        let text = line.trim_start();
        let indent = line.len().saturating_sub(text.len());
        models.retain(|(opened_at, _)| *opened_at < indent);
        let inside = models.last().cloned();
        let member_of = inside
            .as_ref()
            .filter(|(opened_at, _)| indent == opened_at.saturating_add(4))
            .map(|(_, name)| name);
        if let Some(model) = member_of {
            in_extra = text.ends_with("UnknownFields(");
            if let Some((field, value)) = text.split_once(": ")
                && !in_extra
            {
                let field = field.trim_matches('"');
                *read.fields.entry(format!("{model}.{field}")).or_default() |= value != "None,";
            }
        } else if let Some((_, model)) = &inside
            && in_extra
            && let Some(key) = text.strip_prefix('"').and_then(|key| key.split('"').next())
        {
            read.leftover.push(format!("{model}.{key}"));
        }
        if text == "Object {" {
            // `HostConfigResource` prints its settings as one JSON object, whose
            // entries are its fields. Any other object is a field's value.
            models.extend(member_of.map(|name| (indent, name.clone())));
        } else if let Some(opened) = text.strip_suffix(" {").or_else(|| {
            text.strip_suffix('(')
                .filter(|name| name.ends_with("Resource"))
        }) {
            let name = opened.rsplit(": ").next().unwrap_or(opened);
            models.push((indent, name.to_owned()));
        }
    }
    read
}

/// The decoded values of `items`, without their JSON.
pub(crate) fn values<T>(items: Vec<Received<T>>) -> Vec<T> {
    items.into_iter().map(Received::into_inner).collect()
}

/// Asserts that `decoded` is `body` decoded, with every key in a field of its
/// model.
#[track_caller]
pub(crate) fn assert_decoded<T>(decoded: &T, body: &Value)
where
    T: Debug + DeserializeOwned + PartialEq,
{
    assert_decoded_except(decoded, body, &[]);
}

/// Like [`assert_decoded`], for a `body` that holds the `unknown` keys on
/// purpose.
#[expect(clippy::expect_used, reason = "a body its model cannot read is broken")]
#[track_caller]
pub(crate) fn assert_decoded_except<T>(decoded: &T, body: &Value, unknown: &[&str])
where
    T: Debug + DeserializeOwned + PartialEq,
{
    let expected: T = serde_json::from_value(body.clone()).expect("the body is its model");
    assert_eq!(*decoded, expected);
    let leftover = decoded_fields(decoded).leftover;
    let keys: BTreeSet<&str> = leftover
        .iter()
        .filter_map(|key| key.split_once('.'))
        .map(|(_, key)| key)
        .collect();
    let unknown: BTreeSet<&str> = unknown.iter().copied().collect();
    assert_eq!(keys, unknown, "keys no model field takes: {leftover:?}");
}
