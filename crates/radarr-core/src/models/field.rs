//! A generic settings field used to describe and hold one configuration
//! value for a provider (indexer, download client, import list, etc.).

use std::fmt;

use crate::models;
use serde::{Deserialize, Serialize};

/// One configuration field of a provider's dynamic settings form.
///
/// `Debug` hides the value unless [`privacy`](Self::privacy) is absent, `normal`
/// or `userName`, so logging a field never prints a password or API key.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// The field's display order within the form.
    pub order: Option<i32>,
    /// The field's internal name, used as the settings key.
    pub name: Option<String>,
    /// The field's display label.
    pub label: Option<String>,
    /// The unit shown alongside the field's value.
    pub unit: Option<String>,
    /// Help text describing the field.
    pub help_text: Option<String>,
    /// A warning shown alongside the field's help text.
    pub help_text_warning: Option<String>,
    /// A link to more information about the field.
    pub help_link: Option<String>,
    /// The field's current value.
    pub value: Option<serde_json::Value>,
    /// The field's input type (e.g. `textbox`, `select`, `password`).
    pub r#type: Option<String>,
    /// The field is only shown in the advanced settings view.
    pub advanced: Option<bool>,
    /// The choices offered when `type` is a select field.
    pub select_options: Option<Vec<models::SelectOption>>,
    /// The name of the provider action that populates [`select_options`](Self::select_options)
    /// dynamically.
    pub select_options_provider_action: Option<String>,
    /// The settings section this field is grouped under.
    pub section: Option<String>,
    /// Whether and how the field is hidden from the settings form.
    pub hidden: Option<String>,
    /// How sensitive the field's value is, for masking in the UI.
    pub privacy: Option<models::PrivacyLevel>,
    /// Placeholder text shown when the field has no value.
    pub placeholder: Option<String>,
    /// The field accepts floating-point number input.
    pub is_float: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            order,
            name,
            label,
            unit,
            help_text,
            help_text_warning,
            help_link,
            value,
            r#type,
            advanced,
            select_options,
            select_options_provider_action,
            section,
            hidden,
            privacy,
            placeholder,
            is_float,
            extra,
        } = self;
        let shown = matches!(
            privacy,
            None | Some(models::PrivacyLevel::Normal | models::PrivacyLevel::UserName)
        );
        let concealed = value.as_ref().map(|_| "[REDACTED]");
        f.debug_struct("Field")
            .field("order", order)
            .field("name", name)
            .field("label", label)
            .field("unit", unit)
            .field("help_text", help_text)
            .field("help_text_warning", help_text_warning)
            .field("help_link", help_link)
            .field("value", if shown { value } else { &concealed })
            .field("type", r#type)
            .field("advanced", advanced)
            .field("select_options", select_options)
            .field(
                "select_options_provider_action",
                select_options_provider_action,
            )
            .field("section", section)
            .field("hidden", hidden)
            .field("privacy", privacy)
            .field("placeholder", placeholder)
            .field("is_float", is_float)
            .field("extra", extra)
            .finish()
    }
}
