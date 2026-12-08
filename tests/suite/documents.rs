//! The eleven fixed GraphQL documents.

use jumbo::documents::ALL;
use jumbo::testing::{
    CATEGORIES_TREE, PRODUCT, PRODUCTS, PROMOTION, PROMOTION_TAB, RECIPE, SEARCH_PRODUCTS,
    SEARCH_RECIPES, SEARCH_SUGGESTIONS, STORE, STORES_BY_COORDINATES,
};

#[test]
fn every_document_is_a_named_query_without_trailing_whitespace() {
    assert_eq!(ALL.len(), 11);

    for (name, document) in ALL {
        assert!(document.starts_with(&format!("query {name}(")), "{name}");
        assert_eq!(document.trim_end(), document, "{name}");
        assert!(!document.contains('\r'), "{name}");
        assert!(!document.contains('\t'), "{name}");
        assert!(!document.contains('\u{2014}'), "{name}");
        assert!(!document.contains("__schema"), "{name}");
        assert!(!document.contains("mutation"), "{name}");
        assert_eq!(
            document.matches('{').count(),
            document.matches('}').count(),
            "{name}"
        );
    }
}

#[test]
fn the_fake_operation_names_match_the_documents() {
    let mut documents: Vec<&str> = ALL.iter().map(|(name, _)| *name).collect();
    let mut names = [
        SEARCH_PRODUCTS,
        SEARCH_SUGGESTIONS,
        PRODUCT,
        PRODUCTS,
        CATEGORIES_TREE,
        PROMOTION_TAB,
        PROMOTION,
        STORES_BY_COORDINATES,
        STORE,
        SEARCH_RECIPES,
        RECIPE,
    ];
    documents.sort_unstable();
    names.sort_unstable();

    assert_eq!(documents, names);
}
