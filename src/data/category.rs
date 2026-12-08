use serde::Serialize;

use crate::error::Result;
use crate::json::{self, Object};

/// A node of the category tree. The tree carries names and paths but no category ids: the ids
/// come from [`Product::categories`](crate::Product::categories).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CategoryNode {
    /// Category name.
    pub name: String,
    /// Path of the category page.
    pub path: Option<String>,
    /// Child nodes; empty for a leaf or when the requested depth stops here.
    pub children: Vec<Self>,
}

impl CategoryNode {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            name: json::string(json::get(data, "name"))?.to_owned(),
            path: json::optional_string(json::get(data, "seoURL")),
            children: json::optional_objects(json::get(data, "children"))?
                .into_iter()
                .map(Self::from_object)
                .collect::<Result<_>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::CategoryNode;

    #[test]
    fn null_children_are_empty() {
        let data =
            json!({"name": "A", "seoURL": "/a", "children": [{"name": "B", "children": null}]});
        let node = CategoryNode::from_object(data.as_object().unwrap()).unwrap();

        assert_eq!(node.path.as_deref(), Some("/a"));
        assert_eq!(node.children[0].name, "B");
        assert_eq!(node.children[0].children.len(), 0);
        assert!(node.children[0].path.is_none());
    }
}
