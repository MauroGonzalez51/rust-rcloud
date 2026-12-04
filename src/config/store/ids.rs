//! Resolving the id a user typed to a full id of the registry.
//!
//! Ids are shown shortened (see `cli::output`), so every place that takes an id
//! also takes a unique prefix, like an abbreviated git hash. Resolution happens
//! once, where the CLI receives the id: everything past it works on full ids.

use super::registry::Registry;
use thiserror::Error;

/// Shortest prefix accepted. Shorter values only match an id exactly.
pub const MIN_PREFIX: usize = 4;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum IdError {
    #[error("{kind} id '{input}' is too short: a prefix needs at least {MIN_PREFIX} characters")]
    TooShort { kind: &'static str, input: String },

    #[error("{kind} '{input}' does not exist")]
    NotFound { kind: &'static str, input: String },

    #[error("{kind} id '{input}' is ambiguous, it matches: {}", .matches.join(", "))]
    Ambiguous {
        kind: &'static str,
        input: String,
        matches: Vec<String>,
    },
}

/// An exact match wins; otherwise the only id starting with `input`.
fn resolve<'a>(
    kind: &'static str,
    input: &str,
    ids: impl Iterator<Item = &'a str>,
) -> Result<String, IdError> {
    let ids: Vec<&str> = ids.collect();

    if let Some(exact) = ids.iter().find(|id| **id == input) {
        return Ok((*exact).to_string());
    }

    if input.len() < MIN_PREFIX {
        return Err(IdError::TooShort {
            kind,
            input: input.to_string(),
        });
    }

    let mut matches = ids.into_iter().filter(|id| id.starts_with(input));

    match (matches.next(), matches.next()) {
        (Some(only), None) => Ok(only.to_string()),
        (None, _) => Err(IdError::NotFound {
            kind,
            input: input.to_string(),
        }),
        (Some(first), Some(second)) => Err(IdError::Ambiguous {
            kind,
            input: input.to_string(),
            matches: [first, second]
                .into_iter()
                .chain(matches)
                .map(str::to_string)
                .collect(),
        }),
    }
}

impl Registry {
    /// The full id of the path that `input` names: the full id or a unique
    /// prefix of at least [`MIN_PREFIX`] characters.
    ///
    /// # Errors
    /// [`IdError`] when `input` is too short, matches no path or matches several.
    pub fn resolve_path_id(&self, input: &str) -> Result<String, IdError> {
        resolve("path", input, self.paths.iter().map(|p| p.id.as_str()))
    }

    /// Like [`resolve_path_id`](Self::resolve_path_id), for remotes.
    ///
    /// # Errors
    /// [`IdError`] when `input` is too short, matches no remote or matches several.
    pub fn resolve_remote_id(&self, input: &str) -> Result<String, IdError> {
        resolve("remote", input, self.remotes.iter().map(|r| r.id.as_str()))
    }
}
