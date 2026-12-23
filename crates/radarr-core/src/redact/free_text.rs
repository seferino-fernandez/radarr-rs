//! The sensitive-key rule and the masking of credentials in free text.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;

use super::json::mask_json_text;
use super::secrets::{REDACTION_MASK, Secrets};
use super::url::{mask_url_path_secrets, mask_url_userinfo};

/// The names that mark a key as sensitive, lower case and without separators.
///
/// A key is sensitive when one of its name parts, or a run of neighbouring
/// parts joined, is one of these: `apikey`, `api_key`, `apiKey`, `API_KEY`,
/// `api%5Fkey`, `proxyPassword`, `passwordConfirmation` and
/// `Proxy-Authorization` all are.
const SENSITIVE_KEYS: [&str; 8] = [
    "apikey",
    "apitoken",
    "authorization",
    "cookie",
    "passkey",
    "password",
    "secret",
    "token",
];

/// The length of the longest of the [`SENSITIVE_KEYS`].
const LONGEST_SENSITIVE_KEY: usize = 13;

/// Fragments at least one of which any maskable text holds, ignoring case.
///
/// Text holding none of them, apart from the configured API key, has nothing
/// to mask, so most strings skip the structural passes after one search.
const MASKABLE_FRAGMENTS: [&str; 7] = [
    "://",
    "authorization",
    "cookie",
    "key",
    "password",
    "secret",
    "token",
];

static MASKABLE: LazyLock<Option<AhoCorasick>> = LazyLock::new(|| {
    AhoCorasick::builder()
        .ascii_case_insensitive(true)
        .build(MASKABLE_FRAGMENTS)
        .ok()
});

/// Masks the credentials in free-text `input`.
///
/// They are the configured API key, URL userinfo,
/// values after a sensitive key and `=` or `:` (including `Authorization:`
/// and `Cookie:` headers and JSON members), the path segment after a
/// sensitive URL path segment, in every URL, and, when `input` is a JSON
/// document, every value under a sensitive key or named by a sensitive
/// setting name.
///
/// Text with nothing to mask is borrowed, not copied, and every other byte is
/// kept, so a JSON document keeps its layout. The work is linear in the
/// length of `input`.
#[must_use]
pub(crate) fn text<'a>(input: &'a str, secrets: &Secrets) -> Cow<'a, str> {
    let masked = secrets.mask_api_key(input);
    let maskable = MASKABLE
        .as_ref()
        .is_none_or(|fragments| fragments.is_match(masked.as_ref()));
    if !maskable {
        return masked;
    }
    let masked = apply(masked, mask_url_userinfo);
    let masked = apply(masked, mask_pairs);
    let masked = apply(masked, mask_url_path_secrets);
    apply(masked, mask_json_text)
}

/// Runs one masking `pass`, keeping `current` when the pass changes nothing.
fn apply(current: Cow<'_, str>, pass: fn(&str) -> Option<String>) -> Cow<'_, str> {
    match pass(&current) {
        Some(masked) => Cow::Owned(masked),
        None => current,
    }
}

/// True when `key` names a credential: percent-decoded and split into parts
/// at separators and lower-to-upper case changes, some run of neighbouring
/// parts, joined and lower-cased, is one of the [`SENSITIVE_KEYS`].
///
/// `notapikey` and `mytoken` are single parts, so they are not sensitive.
pub(super) fn is_sensitive_key(key: &str) -> bool {
    let decoded = percent_decode(key);
    let parts = name_parts(&decoded);
    let mut joined = String::with_capacity(LONGEST_SENSITIVE_KEY);
    (0..parts.len()).any(|first| {
        joined.clear();
        for part in parts.get(first..).unwrap_or_default() {
            joined.extend(part.chars().map(|character| character.to_ascii_lowercase()));
            if joined.len() > LONGEST_SENSITIVE_KEY {
                return false;
            }
            if SENSITIVE_KEYS.contains(&joined.as_str()) {
                return true;
            }
        }
        false
    })
}

/// Splits a key name into its parts: at every character that is not
/// alphanumeric, before an upper-case letter that follows a lower-case letter
/// or digit, and before the last upper-case letter of a run that a lower-case
/// letter follows (`APIKey` is `API` and `Key`).
fn name_parts(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = None;
    let mut previous: Option<char> = None;
    let mut characters = name.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if !character.is_alphanumeric() {
            if let Some(begin) = start.take() {
                parts.extend(name.get(begin..index));
            }
            previous = None;
            continue;
        }
        let next_is_lower = characters
            .peek()
            .is_some_and(|(_, next)| next.is_lowercase());
        let boundary = character.is_uppercase()
            && previous.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase() && next_is_lower)
            });
        match start {
            Some(begin) if boundary => {
                parts.extend(name.get(begin..index));
                start = Some(index);
            }
            Some(_) => {}
            None => start = Some(index),
        }
        previous = Some(character);
    }
    if let Some(begin) = start {
        parts.extend(name.get(begin..));
    }
    parts
}

/// Decodes `%XX` escapes in `text`, leaving malformed ones as they are.
fn percent_decode(text: &str) -> Cow<'_, str> {
    if !text.contains('%') {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let escaped = (byte == b'%')
            .then(|| bytes.get(index.saturating_add(1)..index.saturating_add(3)))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(escaped) = escaped {
            decoded.push(escaped);
            index = index.saturating_add(3);
        } else {
            decoded.push(byte);
            index = index.saturating_add(1);
        }
    }
    Cow::Owned(String::from_utf8_lossy(&decoded).into_owned())
}

/// True for a character that ends a URL component, a header value or a JSON
/// string.
pub(super) fn ends_value(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '&' | ';' | '#' | '"' | '\'' | '\\' | '<' | '>' | ',' | ')' | ']' | '}'
        )
}

/// True for a character that may appear in a key before `=` or `:`.
fn is_key_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '%' | '[' | ']')
}

/// Masks the value after every sensitive key followed by `=` or `:`, or
/// returns `None` when there is none.
fn mask_pairs(text: &str) -> Option<String> {
    let mut masked = String::new();
    let mut copied = 0;
    let mut position = 0;
    while let Some(offset) = text.get(position..).and_then(|rest| rest.find(['=', ':'])) {
        let separator = position.saturating_add(offset);
        position = separator.saturating_add(1);
        let Some(range) = pair_value(text, separator) else {
            continue;
        };
        if range.start < copied || text.get(range.clone()) == Some(REDACTION_MASK) {
            continue;
        }
        masked.push_str(text.get(copied..range.start)?);
        masked.push_str(REDACTION_MASK);
        copied = range.end;
        position = position.max(range.end);
    }
    if copied == 0 {
        return None;
    }
    masked.push_str(text.get(copied..)?);
    Some(masked)
}

/// The byte range of the value that the sensitive key before the `=` or `:`
/// at `separator` names, or `None` when the key is not sensitive or the value
/// is empty or not a string.
fn pair_value(text: &str, separator: usize) -> Option<Range<usize>> {
    let before = text.get(..separator)?;
    let quoted = before.ends_with('"');
    let key_part = if quoted {
        let unquoted = before.get(..before.len().saturating_sub(1))?;
        unquoted.strip_suffix('\\').unwrap_or(unquoted)
    } else {
        before
    };
    let key_start = key_part
        .char_indices()
        .rev()
        .take_while(|(_, character)| is_key_char(*character))
        .last()
        .map(|(index, _)| index)?;
    let key = key_part.get(key_start..)?;
    if quoted && !key_part.get(..key_start)?.ends_with('"') {
        return None;
    }
    if !is_sensitive_key(key) {
        return None;
    }
    let value_start = separator.saturating_add(1);
    let after = text.get(value_start..)?;
    let range = if text.as_bytes().get(separator) == Some(&b'=') {
        until_value_end(after)
    } else if quoted {
        json_string_content(after)?
    } else {
        header_value(key, after)?
    };
    let range = range.start.saturating_add(value_start)..range.end.saturating_add(value_start);
    (!range.is_empty()).then_some(range)
}

/// The value at the start of `rest`, up to the next [`ends_value`] character.
fn until_value_end(rest: &str) -> Range<usize> {
    0..rest.find(ends_value).unwrap_or(rest.len())
}

/// The content of the JSON string, or of the `\"`-escaped string inside a
/// JSON string, that starts `rest` after optional spaces.
fn json_string_content(rest: &str) -> Option<Range<usize>> {
    let skipped = rest.len().saturating_sub(rest.trim_start().len());
    let value = rest.get(skipped..)?;
    let (opener, escaped) = if value.starts_with("\\\"") {
        (2, true)
    } else if value.starts_with('"') {
        (1, false)
    } else {
        return None;
    };
    let content = value.get(opener..)?;
    let bytes = content.as_bytes();
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        match byte {
            b'\\' if escaped && bytes.get(index.saturating_add(1)) == Some(&b'"') => break,
            b'\\' => index = index.saturating_add(2),
            b'"' => break,
            _ => index = index.saturating_add(1),
        }
    }
    let start = skipped.saturating_add(opener);
    Some(start..start.saturating_add(index.min(content.len())))
}

/// The credential after a sensitive `key:` written as a header or in prose:
/// an `Authorization` value keeps its scheme word (`Bearer`, `Basic`), a
/// `Cookie` value runs to the end of the line, and any other value runs to the
/// next [`ends_value`] character. A `://` after the key is a URL, not a value.
fn header_value(key: &str, rest: &str) -> Option<Range<usize>> {
    if rest.starts_with('/') {
        return None;
    }
    let skipped = rest
        .len()
        .saturating_sub(rest.trim_start_matches([' ', '\t']).len());
    let value = rest.get(skipped..)?;
    let parts = name_parts(key);
    let last = parts.last()?.to_ascii_lowercase();
    let range = if last == "cookie" {
        0..value.find(['\r', '\n', '"', '\'']).unwrap_or(value.len())
    } else if last == "authorization" {
        let scheme = value
            .find(|character: char| !character.is_ascii_alphabetic())
            .filter(|&end| end > 0 && value.get(end..).is_some_and(|tail| tail.starts_with(' ')))
            .map_or(0, |end| end.saturating_add(1));
        let credential = value.get(scheme..)?;
        let credential_start = scheme.saturating_add(
            credential
                .len()
                .saturating_sub(credential.trim_start().len()),
        );
        let end = until_value_end(value.get(credential_start..)?).end;
        credential_start..credential_start.saturating_add(end)
    } else {
        until_value_end(value)
    };
    Some(range.start.saturating_add(skipped)..range.end.saturating_add(skipped))
}

#[cfg(test)]
mod tests {
    use super::{is_sensitive_key, text};
    use crate::redact::Secrets;
    use secrecy::SecretString;

    fn masked(input: &str) -> String {
        text(input, &Secrets::default()).into_owned()
    }

    #[test]
    fn sensitive_keys_match_in_any_case_and_spelling() {
        for key in [
            "apikey",
            "apiKey",
            "ApiKey",
            "API_KEY",
            "api_key",
            "api%5Fkey",
            "api%5fkey",
            "X-Api-Key",
            "apitoken",
            "password",
            "passwordConfirmation",
            "proxyPassword",
            "sslCertPassword",
            "oidcClientSecret",
            "passkey",
            "PassKey",
            "token",
            "accessToken",
            "secret",
            "Authorization",
            "Proxy-Authorization",
            "cookie",
            "Set-Cookie",
        ] {
            assert!(is_sensitive_key(key), "{key} should be sensitive");
        }
    }

    #[test]
    fn keys_without_a_sensitive_part_are_not_sensitive() {
        for key in [
            "notapikey",
            "mytoken",
            "key",
            "name",
            "username",
            "url",
            "",
            "tokens",
        ] {
            assert!(!is_sensitive_key(key), "{key} should not be sensitive");
        }
    }

    #[test]
    fn every_url_in_a_string_is_masked() {
        assert_eq!(
            masked("first http://h/a?apikey=k1&x=1, then https://h/b?apikey=k2"),
            "first http://h/a?apikey=********&x=1, then https://h/b?apikey=********"
        );
    }

    #[test]
    fn url_userinfo_is_masked() {
        assert_eq!(masked("http://u:p@h"), "http://********@h");
        assert_eq!(
            masked("a http://u:p@h/x and https://admin@h2:8080/"),
            "a http://********@h/x and https://********@h2:8080/"
        );
    }

    #[test]
    fn query_values_under_any_spelling_of_a_key_are_masked() {
        assert_eq!(
            masked("?apiKey=a&api%5Fkey=b&API_KEY=c&keep=d"),
            "?apiKey=********&api%5Fkey=********&API_KEY=********&keep=d"
        );
    }

    #[test]
    fn the_configured_key_is_masked_in_prose() {
        let secrets = Secrets::new(SecretString::from("0123456789abcdef"));
        assert_eq!(
            text("the key 0123456789abcdef was rejected", &secrets),
            "the key ******** was rejected"
        );
        assert_eq!(
            text("upper 0123456789ABCDEF too", &secrets),
            "upper ******** too"
        );
    }

    #[test]
    fn path_segments_after_a_sensitive_segment_are_masked_in_every_url() {
        assert_eq!(
            masked("https://t/passkey/abc/announce https://u/token/def"),
            "https://t/passkey/********/announce https://u/token/********"
        );
    }

    #[test]
    fn authorization_and_cookie_headers_are_masked() {
        assert_eq!(
            masked("Authorization: Bearer abc.def-ghi\nAccept: */*"),
            "Authorization: Bearer ********\nAccept: */*"
        );
        assert_eq!(masked("authorization: abc123"), "authorization: ********");
        assert_eq!(
            masked("Cookie: session=abc; theme=dark\nHost: h"),
            "Cookie: ********\nHost: h"
        );
    }

    #[test]
    fn sensitive_keys_in_prose_and_embedded_json_are_masked() {
        assert_eq!(
            masked("password: hunter2 rejected"),
            "password: ******** rejected"
        );
        assert_eq!(
            masked(r#"body {"apiKey": "k1", "name": "n"} trailing"#),
            r#"body {"apiKey": "********", "name": "n"} trailing"#
        );
        assert_eq!(
            masked(r#"{"message":"{\"token\":\"t1\"}"}"#),
            r#"{"message":"{\"token\":\"********\"}"}"#
        );
    }

    #[test]
    fn text_without_secrets_is_borrowed() {
        for input in ["plain text", "ratio 1:2 and a=b", "http://h/x?page=1"] {
            assert!(
                matches!(
                    text(input, &Secrets::default()),
                    std::borrow::Cow::Borrowed(_)
                ),
                "{input}"
            );
        }
    }

    #[test]
    fn a_url_scheme_after_a_sensitive_word_is_kept() {
        assert_eq!(masked("token://host/path"), "token://host/path");
    }
}
