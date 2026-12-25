//! The question that confirms a destructive operation, and the wording its
//! targets share.

use std::fmt::Display;

use serde_json::{Map, Value};

use crate::Operation;

/// Returns the question that asks a person to confirm running operation `O`
/// with `params`: its [target](Operation::target), or its title when it has
/// none.
///
/// # Examples
///
/// ```
/// use radarr_catalog::ops::{movies, system};
/// use radarr_catalog::question;
/// use radarr_core::client::{AddImportExclusion, DeleteFiles};
///
/// let delete = movies::DeleteMovies {
///     ids: 7.try_into()?,
///     delete_files: DeleteFiles::Delete,
///     add_import_exclusion: AddImportExclusion::No,
/// };
/// assert_eq!(
///     question::<movies::Delete>(&delete),
///     "Delete movie 7 and its files?"
/// );
/// assert_eq!(question::<system::Restart>(&()), "Restart server?");
/// # Ok::<(), radarr_core::Error>(())
/// ```
#[must_use]
pub fn question<O: Operation>(params: &O::Params) -> String {
    match O::target(params) {
        Some(target) => format!("{target}?"),
        None => format!("{}?", O::SPEC.title),
    }
}

/// Names `ids` after their `noun`: `movie 5`, `movies 5, 9 and 12`.
pub(crate) fn named<I: Display>(noun: &str, ids: &[I]) -> String {
    match ids {
        [] => format!("no {noun}s"),
        [id] => format!("{noun} {id}"),
        _ => format!("{noun}s {}", listed(ids)),
    }
}

/// Joins `items` as prose: `a`, `a and b`, `a, b and c`.
pub(crate) fn listed<T: Display>(items: &[T]) -> String {
    match items {
        [] => String::new(),
        [only] => only.to_string(),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(ToString::to_string).collect();
            format!("{} and {last}", first.join(", "))
        }
    }
}

/// Quotes `text` and escapes its control characters, so it can neither add a
/// line to a question nor send a terminal sequence.
pub(crate) fn quoted(text: &str) -> String {
    format!("{text:?}")
}

/// Writes `fields` as compact JSON, with the control characters JSON leaves
/// as they are escaped too.
pub(crate) fn quoted_fields(fields: &Map<String, Value>) -> String {
    let json = Value::Object(fields.clone()).to_string();
    let mut shown = String::with_capacity(json.len());
    for character in json.chars() {
        if matches!(character, '"' | '\'' | '\\') {
            shown.push(character);
        } else {
            shown.extend(character.escape_debug());
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{listed, named, quoted, quoted_fields};

    #[test]
    fn a_list_of_ids_reads_as_prose() {
        assert_eq!(named::<i32>("movie", &[]), "no movies");
        assert_eq!(named("movie", &[5]), "movie 5");
        assert_eq!(named("movie", &[5, 9]), "movies 5 and 9");
        assert_eq!(named("movie", &[5, 9, 12]), "movies 5, 9 and 12");
        assert_eq!(listed::<i32>(&[]), "");
    }

    #[test]
    fn quoted_fields_are_json_on_one_line() {
        let fields = json!({"path": "/a \"b\"\n\u{9b}2K", "titre": "été"});
        assert_eq!(
            quoted_fields(fields.as_object().unwrap()),
            r#"{"path":"/a \"b\"\n\u{9b}2K","titre":"été"}"#
        );
    }

    #[test]
    fn quoted_text_stays_on_one_line() {
        assert_eq!(
            quoted("a\n\u{1b}[2K\u{202e}\"b"),
            r#""a\n\u{1b}[2K\u{202e}\"b""#
        );
    }
}
