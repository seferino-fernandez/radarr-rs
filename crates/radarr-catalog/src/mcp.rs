//! The MCP face of an operation: its JSON parameters, how they become the
//! operation's parameters, and the shape of its tool result.

use std::borrow::Cow;
use std::future::Future;

use radarr_core::RadarrClient;
use radarr_core::client::Paging;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::operation::to_json;
use crate::{Failure, Operation};

/// An operation the `radarr-mcp` server exposes as a tool.
pub trait McpOperation: Operation {
    /// The tool's JSON arguments; [`NoArgs`] for a tool without input.
    type Args: DeserializeOwned + JsonSchema + Send + 'static;
    /// Tool-only input that shapes the result, such as `verbose`.
    type Shape: Send;
    /// The structured tool result.
    type Result: Serialize + JsonSchema + 'static;

    /// Validates the arguments and splits them into parameters and shape.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when an argument is refused, such as a body
    /// that is not the expected JSON shape, and [`Failure::Serialize`] when a
    /// body does not decode.
    fn params(args: Self::Args) -> Result<(Self::Params, Self::Shape), Failure>;

    /// Shapes the output into the tool result.
    fn result(output: Self::Output, shape: Self::Shape) -> Self::Result;

    /// Runs the tool and returns its shaped result as JSON.
    ///
    /// # Errors
    ///
    /// Returns the error of [`Operation::call`], or
    /// [`radarr_core::Error::Deserialization`] naming the operation when the
    /// result cannot be represented as JSON.
    fn handle_tool(
        client: &RadarrClient,
        params: Self::Params,
        shape: Self::Shape,
    ) -> impl Future<Output = radarr_core::Result<serde_json::Value>> + Send {
        async move {
            let output = Self::call(client, params).await?;
            to_json(Self::SPEC.name, &Self::result(output, shape))
        }
    }
}

/// Arguments of a tool without input.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

/// A 1-based page number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u32")]
pub struct PageNumber(u32);

impl PageNumber {
    /// Returns the page number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for PageNumber {
    fn default() -> Self {
        Self(1)
    }
}

impl TryFrom<u32> for PageNumber {
    type Error = String;

    fn try_from(page: u32) -> Result<Self, String> {
        if page == 0 {
            Err("page starts at 1".to_owned())
        } else {
            Ok(Self(page))
        }
    }
}

impl JsonSchema for PageNumber {
    fn schema_name() -> Cow<'static, str> {
        "PageNumber".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "minimum": 1,
            "default": 1,
            "description": "Page to return, starting at 1."
        })
    }
}

/// Records per page: 1 to [`PageSize::MAX`], [`PageSize::DEFAULT`] when
/// omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u32")]
pub struct PageSize(u32);

impl PageSize {
    /// The page size of a request that names none.
    pub const DEFAULT: u32 = 25;
    /// The largest page size a tool accepts.
    pub const MAX: u32 = 100;

    /// Returns the page size.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for PageSize {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

impl TryFrom<u32> for PageSize {
    type Error = String;

    fn try_from(size: u32) -> Result<Self, String> {
        if (1..=Self::MAX).contains(&size) {
            Ok(Self(size))
        } else {
            Err(format!("page_size must be between 1 and {}", Self::MAX))
        }
    }
}

impl JsonSchema for PageSize {
    fn schema_name() -> Cow<'static, str> {
        "PageSize".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "minimum": 1,
            "maximum": Self::MAX,
            "default": Self::DEFAULT,
            "description": "Records per page."
        })
    }
}

/// Builds the paging a tool sends upstream, without sorting.
#[must_use]
pub fn paging(page: PageNumber, page_size: PageSize) -> Paging {
    Paging {
        page: Some(page.get()),
        page_size: Some(page_size.get()),
        ..Paging::default()
    }
}

/// One list item: its compact view, or the whole resource when the caller
/// asked for `verbose` output.
///
/// The advertised schema is the compact view's. Every compact field has the
/// name and type of the resource field it copies, so a whole resource also
/// matches it.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Shown<S, T> {
    /// The compact view.
    Compact(S),
    /// The whole resource.
    Full(T),
}

impl<S: From<T>, T> Shown<S, T> {
    /// Returns the compact view of `resource`, or `resource` itself when
    /// `verbose`.
    #[must_use]
    pub fn of(resource: T, verbose: bool) -> Self {
        if verbose {
            Self::Full(resource)
        } else {
            Self::Compact(S::from(resource))
        }
    }
}

impl<S: JsonSchema, T> JsonSchema for Shown<S, T> {
    fn schema_name() -> Cow<'static, str> {
        S::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        S::schema_id()
    }

    fn inline_schema() -> bool {
        S::inline_schema()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        S::json_schema(generator)
    }
}

/// A whole Radarr resource, advertised as an open object.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Full<T>(pub T);

impl<T> JsonSchema for Full<T> {
    fn schema_name() -> Cow<'static, str> {
        "Resource".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": "The Radarr resource, as Radarr returns it."
        })
    }
}

/// Decodes a tool's JSON `field` that must be one object.
///
/// # Errors
///
/// Returns [`Failure::Core`] when the value is not an object and
/// [`Failure::Serialize`] when it does not decode; neither quotes the value.
pub fn decode_object<T: DeserializeOwned>(
    field: &'static str,
    value: serde_json::Value,
) -> Result<T, Failure> {
    if !value.is_object() {
        return Err(not_shaped(field, "a JSON object"));
    }
    serde_json::from_value(value).map_err(|source| Failure::Serialize { field, source })
}

/// Decodes a tool's JSON `field` that must be a non-empty array of objects.
///
/// # Errors
///
/// Returns [`Failure::Core`] when the value is not such an array and
/// [`Failure::Serialize`] when it does not decode; neither quotes the value.
pub fn decode_objects<T: DeserializeOwned>(
    field: &'static str,
    value: serde_json::Value,
) -> Result<Vec<T>, Failure> {
    let shaped = value
        .as_array()
        .is_some_and(|items| !items.is_empty() && items.iter().all(serde_json::Value::is_object));
    if !shaped {
        return Err(not_shaped(field, "a non-empty JSON array of objects"));
    }
    serde_json::from_value(value).map_err(|source| Failure::Serialize { field, source })
}

fn not_shaped(field: &'static str, expected: &str) -> Failure {
    Failure::Core(radarr_core::Error::InvalidInput {
        field,
        message: format!("must be {expected}"),
    })
}

#[cfg(test)]
mod tests {
    use radarr_core::models::TagResource;
    use serde_json::json;

    use super::{Full, NoArgs, PageNumber, PageSize, Shown, decode_object, decode_objects, paging};
    use crate::Failure;

    #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Pages {
        #[serde(default)]
        page: PageNumber,
        #[serde(default)]
        page_size: PageSize,
    }

    #[derive(serde::Serialize, schemars::JsonSchema)]
    struct Label {
        label: Option<String>,
    }

    impl From<TagResource> for Label {
        fn from(tag: TagResource) -> Self {
            Self { label: tag.label }
        }
    }

    #[test]
    fn omitted_paging_reads_the_first_page_of_twenty_five() {
        let pages: Pages = serde_json::from_value(json!({})).unwrap();
        let paging = paging(pages.page, pages.page_size);
        assert_eq!((paging.page, paging.page_size), (Some(1), Some(25)));
    }

    #[test]
    fn a_page_size_up_to_a_hundred_decodes() {
        let pages: Pages = serde_json::from_value(json!({ "page": 2, "page_size": 100 })).unwrap();
        assert_eq!((pages.page.get(), pages.page_size.get()), (2, 100));
    }

    #[test]
    fn out_of_range_paging_is_a_decode_error() {
        for args in [
            json!({ "page": 0 }),
            json!({ "page": -1 }),
            json!({ "page_size": 0 }),
            json!({ "page_size": 101 }),
        ] {
            serde_json::from_value::<Pages>(args).unwrap_err();
        }
    }

    #[test]
    fn paging_schemas_carry_their_bounds() {
        let schema = serde_json::to_value(schemars::schema_for!(Pages)).unwrap();
        let size = &schema["properties"]["page_size"];
        assert_eq!(
            (&size["minimum"], &size["maximum"], &size["default"]),
            (&json!(1), &json!(100), &json!(25))
        );
        assert_eq!(schema["properties"]["page"]["minimum"], 1);
        assert_eq!(schema["additionalProperties"], false);
    }

    #[test]
    fn no_args_is_a_closed_empty_object() {
        serde_json::from_value::<NoArgs>(json!({})).unwrap();
        serde_json::from_value::<NoArgs>(json!({ "x": 1 })).unwrap_err();
        let schema = serde_json::to_value(schemars::schema_for!(NoArgs)).unwrap();
        assert_eq!(schema["additionalProperties"], false);
    }

    #[test]
    fn shown_is_compact_unless_verbose() {
        let tag: TagResource = serde_json::from_value(json!({ "id": 1, "label": "a" })).unwrap();
        let compact = Shown::<Label, _>::of(tag.clone(), false);
        assert_eq!(
            serde_json::to_value(compact).unwrap(),
            json!({ "label": "a" })
        );
        let full = Shown::<Label, _>::of(tag, true);
        assert_eq!(
            serde_json::to_value(full).unwrap(),
            json!({ "id": 1, "label": "a" })
        );
    }

    #[test]
    fn shown_advertises_the_compact_schema() {
        let shown = serde_json::to_value(schemars::schema_for!(Shown<Label, TagResource>)).unwrap();
        let label = serde_json::to_value(schemars::schema_for!(Label)).unwrap();
        assert_eq!(shown, label);
    }

    #[test]
    fn full_advertises_an_object() {
        let schema = serde_json::to_value(schemars::schema_for!(Full<TagResource>)).unwrap();
        assert_eq!(schema["type"], "object");
    }

    #[test]
    fn decode_object_refuses_anything_but_an_object() {
        let Err(Failure::Core(error)) = decode_object::<TagResource>("resource", json!([1])) else {
            panic!("an array is not an object");
        };
        assert!(
            error
                .to_string()
                .contains("resource: must be a JSON object"),
            "{error}"
        );
        let tag: TagResource = decode_object("resource", json!({ "label": "a" })).unwrap();
        assert_eq!(tag.label.as_deref(), Some("a"));
        assert!(matches!(
            decode_object::<TagResource>("resource", json!({ "label": 1 })),
            Err(Failure::Serialize { .. })
        ));
    }

    #[test]
    fn decode_objects_needs_a_non_empty_array_of_objects() {
        for value in [json!([]), json!({}), json!([1])] {
            assert!(
                matches!(
                    decode_objects::<TagResource>("files", value.clone()),
                    Err(Failure::Core(_))
                ),
                "{value}"
            );
        }
        let tags: Vec<TagResource> = decode_objects("files", json!([{ "label": "a" }])).unwrap();
        assert_eq!(tags.len(), 1);
    }
}
