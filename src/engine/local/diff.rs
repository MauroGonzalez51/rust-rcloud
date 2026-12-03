//! Which files changed between the manifest of the last sync and the local
//! content now. Data only: how it is shown is up to the caller.

use crate::utils::hash::Files;

#[derive(Debug, PartialEq, Eq)]
pub enum Change<'a> {
    Added(&'a str),
    Modified(&'a str),
    Deleted(&'a str),
}

/// Both maps are sorted, so the output is too.
pub fn diff<'a>(old: &'a Files, new: &'a Files) -> Vec<Change<'a>> {
    let mut changes = Vec::new();

    for (file, hash) in new {
        match old.get(file) {
            None => changes.push(Change::Added(file)),
            Some(previous) if previous != hash => changes.push(Change::Modified(file)),
            Some(_) => {}
        }
    }

    changes.extend(
        old.keys()
            .filter(|file| !new.contains_key(*file))
            .map(|file| Change::Deleted(file)),
    );

    changes.sort_by_key(|change| match change {
        Change::Added(f) | Change::Modified(f) | Change::Deleted(f) => *f,
    });

    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> Files {
        entries
            .iter()
            .map(|(f, h)| (f.to_string(), h.to_string()))
            .collect()
    }

    #[test]
    fn reports_added_modified_deleted() {
        let old = files(&[("a", "1"), ("b", "1"), ("c", "1")]);
        let new = files(&[("a", "1"), ("b", "2"), ("d", "1")]);

        assert_eq!(
            diff(&old, &new),
            vec![
                Change::Modified("b"),
                Change::Deleted("c"),
                Change::Added("d")
            ]
        );
    }

    #[test]
    fn identical_is_empty() {
        let f = files(&[("a", "1")]);
        assert!(diff(&f, &f).is_empty());
    }
}
