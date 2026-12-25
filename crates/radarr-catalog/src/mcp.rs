//! The MCP face of an operation: its JSON parameters, how they become the
//! operation's parameters, and the shape of its tool result.

use std::borrow::Cow;
use std::future::Future;

use radarr_core::client::Paging;
use radarr_core::models::Page;
use radarr_core::{RadarrClient, Received};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::DeserializeOwned;
use serde::ser::{Error as _, SerializeMap};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::operation::{refused, to_json};
use crate::{CutPage, Failure, Listing, Operation};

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
    ) -> impl Future<Output = radarr_core::Result<Value>> + Send {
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
/// The advertised schema is the compact view's, with no field required. Every
/// compact field has the name and type of the resource field it copies, so a
/// whole resource also matches it.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Shown<S, T> {
    /// The compact view.
    Compact(Compact<S>),
    /// The whole resource, as Radarr sent it.
    Full(Received<T>),
}

impl<S: From<T>, T> Shown<S, T> {
    /// Returns the compact view of `resource`, or `resource` itself when
    /// `verbose`.
    #[must_use]
    pub fn of(resource: Received<T>, verbose: bool) -> Self {
        if verbose {
            Self::Full(resource)
        } else {
            Self::Compact(Compact::of(resource))
        }
    }
}

/// The compact view `S` of a resource: the fields `S` names, each as Radarr
/// sent it, and those `S` computes, such as the name of a quality.
#[derive(Clone, Debug)]
pub struct Compact<S> {
    view: S,
    sent: Map<String, Value>,
}

impl<S> Compact<S> {
    fn of<T>(resource: Received<T>) -> Self
    where
        S: From<T>,
    {
        Self {
            // A resource is an object, so this always decodes.
            sent: serde_json::from_str(resource.json()).unwrap_or_default(),
            view: S::from(resource.into_inner()),
        }
    }
}

impl<S: Serialize> Serialize for Compact<S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        let view = serde_json::to_value(&self.view).map_err(Z::Error::custom)?;
        let fields = view.as_object().into_iter().flatten();
        serializer.collect_map(fields.filter_map(|(key, computed)| {
            let sent = self.sent.get(key);
            // A null Radarr did not send stands for a field it left out.
            sent.or_else(|| (!computed.is_null()).then_some(computed))
                .map(|value| (key, value))
        }))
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
        let mut schema = S::json_schema(generator);
        schema.remove("required");
        schema
    }
}

/// A whole Radarr resource as Radarr sent it, advertised as an open object.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Full<T>(pub Received<T>);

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
            "description": "The whole Radarr resource, as Radarr sent it."
        })
    }
}

/// The result of a tool that pages: Radarr's page object, holding compact
/// views, or the records as Radarr sent them when the caller asked for
/// `verbose` output.
///
/// A list read whole is one page of everything. The advertised schema is that
/// of a page of `S`.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum ShownPage<S, T> {
    /// Radarr's page object with compact records.
    Compact(CompactPage<S>),
    /// A page put together here, with compact records.
    CompactCut(CutPage<Compact<S>>),
    /// The page with whole records.
    Full(Listing<T>),
}

impl<S, T> ShownPage<S, T> {
    /// Returns every record of `listing` whole.
    #[must_use]
    pub fn full(listing: impl Into<Listing<T>>) -> Self {
        Self::Full(match listing.into() {
            Listing::Whole(records) => Listing::Cut(CutPage::whole(records)),
            page @ (Listing::Page(_) | Listing::Cut(_)) => page,
        })
    }

    /// Returns the compact views of `listing`'s records, or the records
    /// themselves when `verbose`.
    #[must_use]
    pub fn of(listing: impl Into<Listing<T>>, verbose: bool) -> Self
    where
        S: From<T>,
    {
        if verbose {
            return Self::full(listing);
        }
        match listing.into() {
            Listing::Whole(records) => Self::CompactCut(CutPage::whole(records).map(Compact::of)),
            Listing::Page(page) => Self::Compact(CompactPage::of(page)),
            Listing::Cut(page) => Self::CompactCut(page.map(Compact::of)),
        }
    }
}

/// The page object Radarr sent, with the compact view `S` of each record.
#[derive(Clone, Debug)]
pub struct CompactPage<S> {
    page: Map<String, Value>,
    records: Vec<Compact<S>>,
}

impl<S> CompactPage<S> {
    fn of<T>(page: Received<Page<T>>) -> Self
    where
        S: From<T>,
    {
        // A page and its records are objects, so both always decode.
        let mut fields: Map<String, Value> = serde_json::from_str(page.json()).unwrap_or_default();
        let sent = fields
            .get_mut("records")
            .and_then(Value::as_array_mut)
            .map_or_default(std::mem::take);
        let records = page.into_inner().records.into_iter().zip(sent);
        Self {
            page: fields,
            records: records
                .map(|(record, object)| Compact {
                    view: S::from(record),
                    sent: serde_json::from_value(object).unwrap_or_default(),
                })
                .collect(),
        }
    }
}

impl<S: Serialize> Serialize for CompactPage<S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        let mut page = serializer.serialize_map(Some(self.page.len()))?;
        for (key, value) in &self.page {
            if key == "records" && value.is_array() {
                page.serialize_entry(key, &self.records)?;
            } else {
                page.serialize_entry(key, value)?;
            }
        }
        page.end()
    }
}

/// What [`ShownPage`] advertises.
#[derive(JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(dead_code, reason = "only its schema is used")]
struct PageSchema<S> {
    /// 1-based page number.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<i32>,
    /// Records per page.
    #[serde(skip_serializing_if = "Option::is_none")]
    page_size: Option<i32>,
    /// Field the records are sorted by.
    #[serde(skip_serializing_if = "Option::is_none")]
    sort_key: Option<String>,
    /// Direction the records are sorted in.
    #[serde(skip_serializing_if = "Option::is_none")]
    sort_direction: Option<String>,
    /// Records across every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    total_records: Option<i32>,
    /// The records on this page.
    #[serde(skip_serializing_if = "Option::is_none")]
    records: Option<Vec<S>>,
}

impl<S: JsonSchema, T> JsonSchema for ShownPage<S, T> {
    fn schema_name() -> Cow<'static, str> {
        PageSchema::<Shown<S, T>>::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        PageSchema::<Shown<S, T>>::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        PageSchema::<Shown<S, T>>::json_schema(generator)
    }
}

/// Decodes a tool's JSON `field` that must be one object.
///
/// # Errors
///
/// Returns [`Failure::Core`] when the value is not an object and
/// [`Failure::Serialize`] when it does not decode; neither quotes the value.
pub fn decode_object<T: DeserializeOwned>(field: &'static str, value: Value) -> Result<T, Failure> {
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
    value: Value,
) -> Result<Vec<T>, Failure> {
    let shaped = value
        .as_array()
        .is_some_and(|items| !items.is_empty() && items.iter().all(Value::is_object));
    if !shaped {
        return Err(not_shaped(field, "a non-empty JSON array of objects"));
    }
    serde_json::from_value(value).map_err(|source| Failure::Serialize { field, source })
}

fn not_shaped(field: &'static str, expected: &str) -> Failure {
    refused(field, format!("must be {expected}")).into()
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use radarr_core::models::{SortDirection, TagResource};
    use serde_json::json;

    use super::{
        CutPage, Full, Listing, NoArgs, Page, PageNumber, PageSize, Received, Shown, ShownPage,
        decode_object, decode_objects, paging,
    };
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
        for (sent, expected) in [
            (r#"{"label":"a","color":null,"id":0}"#, r#"{"label":"a"}"#),
            (r#"{"label":null,"id":0}"#, r#"{"label":null}"#),
            (r#"{"id":0}"#, "{}"),
        ] {
            let tag: Received<TagResource> = serde_json::from_str(sent).unwrap();
            let compact = Shown::<Label, _>::of(tag.clone(), false);
            assert_eq!(serde_json::to_string(&compact).unwrap(), expected);
            let full = Shown::<Label, _>::of(tag.clone(), true);
            assert_eq!(serde_json::to_string(&full).unwrap(), sent);
            assert_eq!(serde_json::to_string(&Full(tag)).unwrap(), sent);
        }
    }

    #[test]
    fn a_shown_page_is_radarrs_page_object_with_compact_records_unless_verbose() {
        for (sent, expected) in [
            (
                r#"{"records":[{"label":null,"id":0}],"page":1,"sortKey":null,"new":{}}"#,
                r#"{"records":[{"label":null}],"page":1,"sortKey":null,"new":{}}"#,
            ),
            (
                r#"{"page":1,"records":null}"#,
                r#"{"page":1,"records":null}"#,
            ),
            (r#"{"page":1}"#, r#"{"page":1}"#),
        ] {
            let page: Received<Page<TagResource>> = serde_json::from_str(sent).unwrap();
            let compact = ShownPage::<Label, _>::of(page.clone(), false);
            assert_eq!(serde_json::to_string(&compact).unwrap(), expected);
            let full = ShownPage::<Label, _>::of(page, true);
            assert_eq!(serde_json::to_string(&full).unwrap(), sent);
        }
    }

    #[test]
    fn a_whole_list_is_shown_as_one_page_of_everything() {
        let tags: Vec<Received<TagResource>> =
            serde_json::from_str(r#"[{"label":"a","id":0},{"label":"b","id":2}]"#).unwrap();
        let whole = Listing::Whole(tags);
        let compact = ShownPage::<Label, _>::of(whole.clone(), false);
        assert_eq!(
            serde_json::to_value(compact).unwrap(),
            json!({ "totalRecords": 2, "records": [{ "label": "a" }, { "label": "b" }] })
        );
        let full = ShownPage::<Label, _>::of(whole, true);
        assert_eq!(
            serde_json::to_string(&full).unwrap(),
            r#"{"totalRecords":2,"records":[{"label":"a","id":0},{"label":"b","id":2}]}"#
        );
    }

    #[test]
    fn a_shown_page_advertises_a_page_of_the_compact_schema() {
        type Page = ShownPage<Label, TagResource>;
        let schema = serde_json::to_value(schemars::schema_for!(Page)).unwrap();
        assert_eq!(schema.get("required"), None);
        // Radarr can send any of its fields as null.
        assert_eq!(
            schema["properties"]["records"]["type"],
            json!(["array", "null"])
        );
    }

    #[test]
    fn a_shown_page_advertises_the_keys_of_both_kinds_of_page() {
        let schema = serde_json::to_value(schemars::schema_for!(ShownPage<Label, TagResource>));
        let advertised = |key: &String| schema.as_ref().unwrap()["properties"].get(key).is_some();
        let sent = serde_json::to_value(Page::<TagResource> {
            page: Some(1),
            page_size: Some(1),
            sort_key: Some("id".to_owned()),
            sort_direction: Some(SortDirection::Ascending),
            total_records: Some(1),
            ..Page::default()
        });
        let cut = serde_json::to_value(CutPage {
            page: Some(1),
            page_size: Some(1),
            total_records: 1,
            records: [0].to_vec(),
        });
        for page in [sent.unwrap(), cut.unwrap()] {
            let keys = page.as_object().unwrap();
            assert!(keys.keys().all(advertised), "{keys:?}");
        }
    }

    #[test]
    fn shown_advertises_the_compact_schema_with_nothing_required() {
        let schema_of = |schema| serde_json::to_value::<schemars::Schema>(schema).unwrap();
        let shown = schemars::generate::SchemaSettings::draft2020_12()
            .for_serialize()
            .into_generator()
            .into_root_schema_for::<Shown<Label, TagResource>>();
        assert_eq!(
            schema_of(shown),
            schema_of(schemars::schema_for!(Label)),
            "the schema of what decodes requires no optional field"
        );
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
        assert_matches!(
            decode_object::<TagResource>("resource", json!({ "label": 1 })),
            Err(Failure::Serialize { .. })
        );
    }

    #[test]
    fn decode_objects_needs_a_non_empty_array_of_objects() {
        for value in [json!([]), json!({}), json!([1])] {
            assert_matches!(
                decode_objects::<TagResource>("files", value.clone()),
                Err(Failure::Core(_)),
                "{value}"
            );
        }
        let tags: Vec<TagResource> = decode_objects("files", json!([{ "label": "a" }])).unwrap();
        assert_eq!(tags.len(), 1);
    }
}
