//! Helpers shared by the client's endpoint modules.

use std::collections::HashMap;

use super::{Paging, Request};
use crate::Result;
use crate::error::Error;
use crate::models;

/// The placeholder Radarr returns in place of a provider's stored password or
/// API key, and reads back on an update as "keep the stored value".
const STORED_SECRET: &str = "********";

/// Adds the supplied pagination and sorting query pairs in wire order.
pub(super) fn paged(request: Request<'_>, paging: Paging) -> Request<'_> {
    request
        .query_opt("page", paging.page)
        .query_opt("pageSize", paging.page_size)
        .query_opt("sortKey", paging.sort_key)
        .query_opt("sortDirection", paging.sort_direction)
}

/// Resolves the id an update or settings `PUT` targets, rejecting an absent
/// id before any request.
///
/// The `get -> edit -> update` round-trip always
/// carries the id, so this only fires on a hand-built body that omitted it.
/// `kind` names the resource for the message.
pub(crate) fn require_id<I>(id: Option<I>, kind: &str) -> Result<I> {
    id.ok_or_else(|| Error::InvalidInput {
        field: "id",
        message: format!("{kind} has no id; cannot target the update"),
    })
}

/// Splits bulk-delete ids into one group per movie, using the looked-up
/// `files` to find each id's movie.
///
/// Groups follow the order in which their
/// movie first appears in `ids`, and ids keep their input order within a
/// group. Ids with no looked-up movie join the first group; when none has
/// one, all ids form a single group. Duplicates pass through as given.
pub(super) fn group_ids_by_movie(
    ids: &[models::MovieFileId],
    files: &[models::MovieFileResource],
) -> Vec<Vec<models::MovieFileId>> {
    let movie_of: HashMap<models::MovieFileId, models::MovieId> = files
        .iter()
        .filter_map(|file| Some((file.id?, file.movie_id?)))
        .collect();
    let mut groups: Vec<(models::MovieId, Vec<models::MovieFileId>)> = Vec::new();
    for movie_id in ids.iter().filter_map(|id| movie_of.get(id)) {
        if !groups.iter().any(|(m, _)| m == movie_id) {
            groups.push((*movie_id, Vec::new()));
        }
    }
    let Some(&(first, _)) = groups.first() else {
        return vec![ids.to_vec()];
    };
    for id in ids {
        let movie_id = movie_of.get(id).copied().unwrap_or(first);
        if let Some((_, group)) = groups.iter_mut().find(|(m, _)| *m == movie_id) {
            group.push(*id);
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

/// Rejects a provider create whose `fields[]` still hold [`STORED_SECRET`],
/// before any request.
///
/// A create has no stored value for Radarr to keep, so it would save the
/// placeholder as the secret itself. `kind` names the provider for the
/// message; each such field is named by its `name`, or by its index when
/// unnamed.
pub(crate) fn reject_placeholder_secrets(kind: &str, fields: &[models::Field]) -> Result<()> {
    let keys: Vec<String> = fields
        .iter()
        .enumerate()
        .filter(|(_, field)| {
            field.value.as_ref().and_then(serde_json::Value::as_str) == Some(STORED_SECRET)
        })
        .map(|(index, field)| match field.name.as_deref() {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => format!("fields[{index}]"),
        })
        .collect();
    if keys.is_empty() {
        return Ok(());
    }
    Err(Error::Refused {
        message: format!(
            "cannot create {kind}: field(s) {} hold \"{STORED_SECRET}\", which Radarr returns \
             in place of a stored secret; fill in the real value",
            keys.join(", ")
        ),
        keys,
    })
}

#[cfg(test)]
mod tests {
    use super::group_ids_by_movie;
    use crate::models;

    fn ids(raw: &[i32]) -> Vec<models::MovieFileId> {
        raw.iter().map(|&id| id.try_into().unwrap()).collect()
    }

    fn groups(raw: &[&[i32]]) -> Vec<Vec<models::MovieFileId>> {
        raw.iter().map(|group| ids(group)).collect()
    }

    fn file(id: i32, movie_id: i32) -> models::MovieFileResource {
        models::MovieFileResource {
            id: Some(id.try_into().unwrap()),
            movie_id: Some(movie_id.try_into().unwrap()),
            ..models::MovieFileResource::default()
        }
    }

    #[test]
    fn group_ids_by_movie_keeps_one_movie_in_one_group() {
        let files = [file(101, 1), file(102, 1)];
        assert_eq!(
            group_ids_by_movie(&ids(&[102, 101]), &files),
            groups(&[&[102, 101]])
        );
    }

    #[test]
    fn group_ids_by_movie_orders_groups_by_first_appearance_and_ids_by_input() {
        let files = [file(101, 1), file(205, 2), file(102, 1), file(307, 3)];
        assert_eq!(
            group_ids_by_movie(&ids(&[205, 101, 307, 102]), &files),
            groups(&[&[205], &[101, 102], &[307]])
        );
    }

    #[test]
    fn group_ids_by_movie_puts_ids_without_a_looked_up_movie_in_the_first_group() {
        let files = [file(205, 2), file(101, 1)];
        assert_eq!(
            group_ids_by_movie(&ids(&[999, 205, 101]), &files),
            groups(&[&[999, 205], &[101]])
        );
    }

    #[test]
    fn group_ids_by_movie_with_no_file_found_sends_every_id_in_one_group() {
        assert_eq!(
            group_ids_by_movie(&ids(&[998, 999, 998]), &[]),
            groups(&[&[998, 999, 998]])
        );
    }

    #[test]
    fn group_ids_by_movie_ignores_looked_up_files_missing_an_id_or_movie() {
        let files = [
            models::MovieFileResource {
                id: Some(101.try_into().unwrap()),
                movie_id: None,
                ..models::MovieFileResource::default()
            },
            models::MovieFileResource {
                id: None,
                movie_id: Some(7.try_into().unwrap()),
                ..models::MovieFileResource::default()
            },
            file(205, 2),
        ];
        assert_eq!(
            group_ids_by_movie(&ids(&[101, 205]), &files),
            groups(&[&[101, 205]])
        );
    }

    #[test]
    fn group_ids_by_movie_passes_duplicates_through() {
        let files = [file(101, 1), file(205, 2)];
        assert_eq!(
            group_ids_by_movie(&ids(&[101, 205, 101]), &files),
            groups(&[&[101, 101], &[205]])
        );
    }
}
