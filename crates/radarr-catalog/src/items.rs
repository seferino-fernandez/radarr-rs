//! The MCP result of a tool that returns a plain list.

use serde::Serialize;

/// A list as an MCP tool returns it: its items, and how many there are. The
/// protocol needs an object, so a plain array cannot be a result.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct Items<T> {
    /// The returned items.
    pub items: Vec<T>,
    /// Number of returned items.
    pub count: usize,
}

impl<T> Items<T> {
    /// Converts every item.
    #[must_use]
    pub fn map<U>(self, convert: impl FnMut(T) -> U) -> Items<U> {
        Items {
            items: self.items.into_iter().map(convert).collect(),
            count: self.count,
        }
    }
}

impl<T> From<Vec<T>> for Items<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            count: items.len(),
            items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Items;

    #[test]
    fn a_list_serializes_as_its_items_and_their_count() {
        let items = Items::from(vec![1, 2]).map(|n: i32| n.to_string());
        assert_eq!(
            serde_json::to_value(items).unwrap(),
            serde_json::json!({ "items": ["1", "2"], "count": 2 })
        );
    }
}
