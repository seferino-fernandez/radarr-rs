//! Checks and decodes a tool call's arguments. Error text names argument keys,
//! field paths and expected types, never a submitted value, because a value
//! may be a credential.

use rmcp::model::JsonObject;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The serde error kinds whose message quotes the submitted value before
/// `, expected ...`.
const VALUE_QUOTING_KINDS: [&str; 5] = [
    "invalid type",
    "invalid value",
    "invalid length",
    "unknown variant",
    "unknown field",
];

/// The starts of the other messages that hold no submitted value: serde's
/// own, and those of the paging arguments.
const VALUE_FREE_STARTS: [&str; 4] = [
    "missing field ",
    "duplicate field ",
    "page starts ",
    "page_size must ",
];

/// How the message of an id that is not positive ends, after the id.
const NOT_AN_ID: &str = "not a positive identifier";

/// The refusal of the argument keys `declared` does not name, listing them
/// and the accepted ones.
pub(super) fn undeclared_keys(arguments: &JsonObject, declared: &[Box<str>]) -> Option<String> {
    let unknown: Vec<String> = arguments
        .keys()
        .filter(|key| !declared.iter().any(|name| **name == ***key))
        .map(|key| format!("`{key}`"))
        .collect();
    let noun = match unknown.len() {
        0 => return None,
        1 => "field",
        _ => "fields",
    };
    let accepted = if declared.is_empty() {
        "this tool takes no arguments".to_owned()
    } else {
        let declared: Vec<String> = declared.iter().map(|key| format!("`{key}`")).collect();
        format!("accepted: {}", declared.join(", "))
    };
    Some(format!(
        "invalid_arguments: unknown {noun} {}; {accepted}",
        unknown.join(", ")
    ))
}

/// Decodes `arguments` into a tool's argument type `A`.
///
/// # Errors
///
/// Returns an `invalid_arguments` message naming the failing field path.
pub(super) fn decode<A: DeserializeOwned>(arguments: &JsonObject) -> Result<A, String> {
    serde_path_to_error::deserialize::<_, A>(Value::Object(arguments.clone())).map_err(|error| {
        match located(&error) {
            Some(path) => format!("invalid_arguments: {path}: {}", reason(error.inner())),
            None => format!("invalid_arguments: {}", reason(error.inner())),
        }
    })
}

/// The path of the field that failed, or `None` at the root.
fn located(error: &serde_path_to_error::Error<serde_json::Error>) -> Option<String> {
    let path = error.path().to_string();
    (path != ".").then_some(path)
}

/// `error`'s message without any submitted value: a message that may quote one
/// is cut to its kind, or replaced.
pub(super) fn reason(error: &serde_json::Error) -> String {
    let message = error.to_string();
    let kind = VALUE_QUOTING_KINDS
        .into_iter()
        .find(|kind| message.starts_with(kind));
    match (kind, message.rsplit_once(", expected ")) {
        (Some(kind), Some((_value, expected))) => format!("{kind}; expected {expected}"),
        (Some(kind), None) => kind.to_owned(),
        (None, _)
            if VALUE_FREE_STARTS
                .iter()
                .any(|start| message.starts_with(start)) =>
        {
            message
        }
        (None, _) if message.ends_with(NOT_AN_ID) => NOT_AN_ID.to_owned(),
        (None, _) => "invalid value".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::{decode, undeclared_keys};

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        id: u32,
        name: Option<String>,
        order: Option<Order>,
    }

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Order {
        Ascending,
    }

    fn object(value: serde_json::Value) -> rmcp::model::JsonObject {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_decode_error_names_the_field_and_never_the_value() {
        for (arguments, expected) in [
            (
                json!({"id": "SENTINEL"}),
                "invalid_arguments: id: invalid type; expected u32",
            ),
            (
                json!({"id": 1, "order": "SENTINEL"}),
                "invalid_arguments: order: unknown variant; expected `ascending`",
            ),
            (
                json!({"id": "x, expected SENTINEL"}),
                "invalid_arguments: id: invalid type; expected u32",
            ),
            (
                json!({"id": 1, "order": "x`, expected SENTINEL"}),
                "invalid_arguments: order: unknown variant; expected `ascending`",
            ),
            (json!({}), "invalid_arguments: missing field `id`"),
            (
                json!({"id": -4}),
                "invalid_arguments: id: invalid value; expected u32",
            ),
        ] {
            assert_eq!(decode::<Params>(&object(arguments)).unwrap_err(), expected);
        }
        assert_eq!(
            decode::<Params>(&object(json!({"id": 1, "name": "x"})))
                .unwrap()
                .id,
            1
        );
    }

    /// A type whose error quotes the value outside serde's own wording, as a
    /// timestamp's does.
    #[derive(Debug, Deserialize)]
    #[serde(try_from = "String")]
    struct Picky;

    impl TryFrom<String> for Picky {
        type Error = String;

        fn try_from(value: String) -> Result<Self, String> {
            Err(format!("failed to parse {value:?}"))
        }
    }

    #[derive(Debug, Deserialize)]
    struct Holder {
        #[expect(dead_code, reason = "decoding it always fails")]
        when: Picky,
    }

    #[test]
    fn a_custom_decode_error_never_quotes_the_value() {
        assert_eq!(
            decode::<Holder>(&object(json!({"when": "SENTINEL"}))).unwrap_err(),
            "invalid_arguments: when: invalid value"
        );
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Batch {
        items: Vec<Params>,
    }

    #[test]
    fn a_nested_decode_error_names_the_path_and_never_the_value() {
        let error = decode::<Batch>(&object(json!({"items": [{"id": 1}, {"id": "SENTINEL"}]})))
            .unwrap_err();
        assert_eq!(
            error,
            "invalid_arguments: items[1].id: invalid type; expected u32"
        );
        let root = decode::<Batch>(&object(json!({"items": "SENTINEL"}))).unwrap_err();
        assert!(!root.contains("SENTINEL"), "{root}");
        assert!(
            root.starts_with("invalid_arguments: items: invalid type; expected"),
            "{root}"
        );
    }

    #[test]
    fn arguments_that_decode_are_returned() {
        let params: Params =
            decode(&object(json!({"id": 1, "name": "x", "order": "ascending"}))).unwrap();
        assert_eq!(params.id, 1);
        assert_eq!(params.name.as_deref(), Some("x"));
        assert_eq!(params.order, Some(Order::Ascending));
        let batch: Batch = decode(&object(json!({"items": [{"id": 3}]}))).unwrap();
        assert_eq!(batch.items[0].id, 3);
    }

    #[test]
    fn undeclared_keys_are_listed_with_the_accepted_ones() {
        let declared: Vec<Box<str>> = vec!["id".into(), "name".into()];
        assert_eq!(undeclared_keys(&object(json!({"id": 1})), &declared), None);
        assert_eq!(
            undeclared_keys(&object(json!({"id": 1, "SENTINEL": 2})), &declared).unwrap(),
            "invalid_arguments: unknown field `SENTINEL`; accepted: `id`, `name`"
        );
        assert_eq!(
            undeclared_keys(&object(json!({"a": 1, "b": 2})), &[]).unwrap(),
            "invalid_arguments: unknown fields `a`, `b`; this tool takes no arguments"
        );
    }
}
