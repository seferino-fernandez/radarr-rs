//! Masks credentials in JSON: a parsed value in one walk, and a JSON document
//! held as text without changing its layout.

use std::borrow::Cow;
use std::ops::Range;

use serde::de::IgnoredAny;
use serde_json::Value;

use super::free_text::{is_sensitive_key, text};
use super::secrets::{REDACTION_MASK, Secrets};

/// Object members naming a setting and holding its value, as Radarr writes
/// provider fields (`name`/`value`) and validation failures
/// (`propertyName`/`attemptedValue`). Only JSON text uses them: in a value
/// being shown, a normal-privacy provider field keeps its value.
const NAMED_VALUE_PAIRS: [(&str, &str); 2] =
    [("name", "value"), ("propertyName", "attemptedValue")];

/// True when a provider field's `privacy` marks its value as a credential:
/// `password`, `apiKey`, or a level this client does not know.
fn is_secret_privacy(privacy: &str) -> bool {
    !(privacy.eq_ignore_ascii_case("normal") || privacy.eq_ignore_ascii_case("userName"))
}

/// Masks `value` in place and returns the number of JSON values visited, which
/// is the number of values in `value`: every node is visited once.
///
/// A value under a sensitive key, or the `value` of an object whose `privacy`
/// marks a credential, keeps its object and array structure, and each string,
/// number and boolean in it becomes [`REDACTION_MASK`]; `null` stays `null`.
/// Every other string is masked as free text.
pub(super) fn redact_value(value: &mut Value, secrets: &Secrets) -> usize {
    let mut visited = 0;
    walk(value, secrets, &mut visited);
    visited
}

fn walk(value: &mut Value, secrets: &Secrets, visited: &mut usize) {
    *visited = visited.saturating_add(1);
    match value {
        Value::String(string) => {
            if let Cow::Owned(masked) = text(string, secrets) {
                *string = masked;
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, secrets, visited);
            }
        }
        Value::Object(object) => {
            let secret_field = object
                .get("privacy")
                .and_then(Value::as_str)
                .is_some_and(is_secret_privacy);
            for (key, member) in object.iter_mut() {
                if is_sensitive_key(key) || (secret_field && key == "value") {
                    mask_leaves(member, visited);
                } else {
                    walk(member, secrets, visited);
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn mask_leaves(value: &mut Value, visited: &mut usize) {
    *visited = visited.saturating_add(1);
    match value {
        Value::Null => {}
        Value::Array(items) => {
            for item in items {
                mask_leaves(item, visited);
            }
        }
        Value::Object(object) => {
            for member in object.values_mut() {
                mask_leaves(member, visited);
            }
        }
        Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            *value = Value::String(REDACTION_MASK.to_owned());
        }
    }
}

/// Writes `value` as `name(<JSON>)` with the [`redact_value`] rules applied,
/// so a secret-bearing model's `Debug` never prints a credential.
pub(crate) fn fmt_redacted<T: serde::Serialize>(
    name: &str,
    value: &T,
    formatter: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
    let mut tuple = formatter.debug_tuple(name);
    match serde_json::to_value(value) {
        Ok(mut json) => {
            redact_value(&mut json, &Secrets::default());
            tuple.field(&json)
        }
        Err(_) => tuple.field(&REDACTION_MASK),
    }
    .finish()
}

/// Masks, at any depth of the JSON document `json`, the values under
/// sensitive keys, the `value` of provider fields whose `privacy` marks a
/// credential and the values of [`NAMED_VALUE_PAIRS`] whose name is
/// sensitive, or returns `None` when `json` is not a JSON object or array or
/// nothing needs masking.
///
/// Every byte outside a masked value is kept, so the member order and layout
/// Radarr sent survive.
pub(super) fn mask_json_text(json: &str) -> Option<String> {
    if !json.trim_start().starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<IgnoredAny>(json).ok()?;
    let mut scanner = JsonScanner {
        text: json,
        position: 0,
        masks: Vec::new(),
    };
    scanner.value()?;
    let mut masks = scanner.masks;
    if masks.is_empty() {
        return None;
    }
    // Outer ranges sort before the ranges they contain, which are skipped.
    masks.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut masked = String::with_capacity(json.len());
    let mut copied = 0;
    for range in masks {
        if range.start < copied {
            continue;
        }
        masked.push_str(json.get(copied..range.start)?);
        masked.push('"');
        masked.push_str(REDACTION_MASK);
        masked.push('"');
        copied = range.end;
    }
    masked.push_str(json.get(copied..)?);
    Some(masked)
}

/// One object member: its decoded key and its value's byte range.
struct Member {
    key: String,
    value: Range<usize>,
}

/// Walks a JSON document already known to be valid, recording the byte
/// ranges of the values to mask.
struct JsonScanner<'a> {
    text: &'a str,
    position: usize,
    masks: Vec<Range<usize>>,
}

impl JsonScanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.position).copied()
    }

    fn advance(&mut self, bytes: usize) {
        self.position = self.position.saturating_add(bytes);
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.advance(1);
        }
    }

    /// Scans one value, returning its byte range.
    fn value(&mut self) -> Option<Range<usize>> {
        self.skip_whitespace();
        let start = self.position;
        match self.peek()? {
            b'{' => self.object()?,
            b'[' => self.array()?,
            b'"' => self.string()?,
            _ => {
                while self.peek().is_some_and(|byte| {
                    !matches!(byte, b',' | b']' | b'}') && !byte.is_ascii_whitespace()
                }) {
                    self.advance(1);
                }
            }
        }
        Some(start..self.position)
    }

    fn string(&mut self) -> Option<()> {
        self.advance(1);
        loop {
            match self.peek()? {
                b'\\' => self.advance(2),
                b'"' => {
                    self.advance(1);
                    return Some(());
                }
                _ => self.advance(1),
            }
        }
    }

    fn array(&mut self) -> Option<()> {
        self.advance(1);
        self.skip_whitespace();
        if self.peek()? == b']' {
            self.advance(1);
            return Some(());
        }
        loop {
            self.value()?;
            self.skip_whitespace();
            let separator = self.peek()?;
            self.advance(1);
            if separator == b']' {
                return Some(());
            }
        }
    }

    fn object(&mut self) -> Option<()> {
        self.advance(1);
        self.skip_whitespace();
        if self.peek()? == b'}' {
            self.advance(1);
            return Some(());
        }
        let mut members = Vec::new();
        loop {
            let key = self.value()?;
            let key = serde_json::from_str::<String>(self.text.get(key)?).ok()?;
            self.skip_whitespace();
            self.advance(1);
            let value = self.value()?;
            members.push(Member { key, value });
            self.skip_whitespace();
            let separator = self.peek()?;
            self.advance(1);
            if separator == b'}' {
                break;
            }
        }
        self.mask_members(&members);
        Some(())
    }

    /// The decoded string `member_key` holds in `members`, if any.
    fn string_member(&self, members: &[Member], member_key: &str) -> Option<String> {
        members
            .iter()
            .find(|member| member.key == member_key)
            .and_then(|member| self.text.get(member.value.clone()))
            .and_then(|value| serde_json::from_str::<String>(value).ok())
    }

    /// Masks the members of one object that hold secrets.
    fn mask_members(&mut self, members: &[Member]) {
        for member in members {
            if is_sensitive_key(&member.key) {
                self.mask(member.value.clone());
            }
        }
        let secret_field = self
            .string_member(members, "privacy")
            .is_some_and(|privacy| is_secret_privacy(&privacy));
        for (name_key, value_key) in NAMED_VALUE_PAIRS {
            let named_secret = self
                .string_member(members, name_key)
                .is_some_and(|name| is_sensitive_key(&name));
            let secret = named_secret || (secret_field && value_key == "value");
            let value = members.iter().find(|member| member.key == value_key);
            if secret && let Some(value) = value {
                self.mask(value.value.clone());
            }
        }
    }

    /// Records `range` for masking unless it holds `null` or the mask already.
    fn mask(&mut self, range: Range<usize>) {
        let current = self.text.get(range.clone()).unwrap_or_default();
        let already_masked = current
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            == Some(REDACTION_MASK);
        if current == "null" || already_masked {
            return;
        }
        self.masks.push(range);
    }
}
