//! Masks the userinfo and the sensitive path segments of every URL in a text.
//!
//! Each pass finds every `://` once and reads each URL once, so both are
//! linear in the length of the text.

use super::free_text::{ends_value, is_sensitive_key};
use super::secrets::REDACTION_MASK;

/// Where each URL in `text` starts after its `://`, and where it ends.
fn urls(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut position: usize = 0;
    std::iter::from_fn(move || {
        let scheme_end = position.saturating_add(text.get(position..)?.find("://")?);
        let start = scheme_end.saturating_add(3);
        let rest = text.get(start..)?;
        let end = start.saturating_add(rest.find(ends_value).unwrap_or(rest.len()));
        position = end.max(start);
        Some((start, end))
    })
}

/// Rebuilds `text` with each of the sorted, disjoint `masks` replaced by
/// [`REDACTION_MASK`], or returns `None` when there are none.
fn replace(text: &str, masks: &[(usize, usize)]) -> Option<String> {
    if masks.is_empty() {
        return None;
    }
    let mut masked = String::with_capacity(text.len());
    let mut copied = 0;
    for &(start, end) in masks {
        masked.push_str(text.get(copied..start)?);
        masked.push_str(REDACTION_MASK);
        copied = end;
    }
    masked.push_str(text.get(copied..)?);
    Some(masked)
}

/// Masks the userinfo (`user:password@`) of every URL in `text`, or returns
/// `None` when no URL has any.
pub(super) fn mask_url_userinfo(text: &str) -> Option<String> {
    let masks: Vec<(usize, usize)> = urls(text)
        .filter_map(|(start, end)| {
            let url = text.get(start..end)?;
            let authority = url
                .get(..url.find(['/', '?']).unwrap_or(url.len()))
                .unwrap_or_default();
            let at = authority.rfind('@').filter(|&at| at > 0)?;
            Some((start, start.saturating_add(at)))
        })
        .collect();
    replace(text, &masks)
}

/// Masks the path segment after each sensitive path segment of every URL in
/// `text` (`/passkey/<hex>/announce`), or returns `None` when there is none.
pub(super) fn mask_url_path_secrets(text: &str) -> Option<String> {
    let mut masks = Vec::new();
    for (start, end) in urls(text) {
        let Some(url) = text.get(start..end) else {
            continue;
        };
        let path_end = url.find(['?', '#']).unwrap_or(url.len());
        let Some(authority_end) = url.get(..path_end).and_then(|path| path.find('/')) else {
            continue;
        };
        let mut segment_start = authority_end.saturating_add(1);
        let mut mask_next = false;
        for segment in url
            .get(segment_start..path_end)
            .unwrap_or_default()
            .split('/')
        {
            let segment_end = segment_start.saturating_add(segment.len());
            if mask_next && !segment.is_empty() && segment != REDACTION_MASK {
                masks.push((
                    start.saturating_add(segment_start),
                    start.saturating_add(segment_end),
                ));
                mask_next = false;
            } else {
                mask_next = is_sensitive_key(segment);
            }
            segment_start = segment_end.saturating_add(1);
        }
    }
    replace(text, &masks)
}
