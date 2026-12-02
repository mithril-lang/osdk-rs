//! An unofficial, community-maintained Rust client for the Foundry Platform API.
//!
//! This crate is not affiliated with or endorsed by Palantir Technologies.
//! The [`OntologyObject`], [`Action`], and [`Query`] traits support generated
//! typed models while the request methods accept JSON-shaped values for dynamic
//! applications.

#![forbid(unsafe_code)]

pub mod auth;
pub mod client;
pub mod error;
pub mod models;
pub mod ontology;

pub use auth::{OAuth2TokenProvider, StaticTokenProvider, TokenProvider};
pub use client::{FoundryClient, FoundryClientBuilder};
pub use error::{Error, FoundryError, Result};
pub use models::*;
pub use ontology::{Action, OntologyObject, Query, TypedFoundryClient, TypedOntologyClient};

/// Convenience alias for untyped Ontology values.
pub type Value = serde_json::Value;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_clause_dsl_covers_all_operations() {
        let clauses = vec![
            WhereClause::eq("name", "A"),
            WhereClause::gt("count", 1),
            WhereClause::lt("count", 9),
            WhereClause::gte("count", 2),
            WhereClause::lte("count", 8),
            WhereClause::is_null("name"),
            WhereClause::contains("name", "x"),
            WhereClause::and([
                WhereClause::eq("a", 1),
                WhereClause::not(WhereClause::eq("b", 2)),
            ]),
            WhereClause::or([WhereClause::eq("a", 1), WhereClause::eq("b", 2)]),
            WhereClause::starts_with("name", "A"),
            WhereClause::contains_any_term("name", vec!["a".into()]),
            WhereClause::contains_all_terms("name", vec!["a".into()]),
        ];
        assert_eq!(clauses.len(), 12);
    }
}
