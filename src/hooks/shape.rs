//! What the push hook pipeline leaves on the remote, as the engine sees it.
//!
//! The engine never matches on a hook kind. Each hook says how it changes the
//! [`PayloadShape`] (see [`Hook::shape`](crate::config::prelude::Hook::shape)),
//! the pipeline folds them, and the engine reads the result: the remote name,
//! the per-object suffix and where rcloud keeps its state.

use crate::config::prelude::HookConfig;

/// Where rcloud keeps the state of a path on the remote (`rcloud-hash`,
/// `rcloud-user-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateLocation {
    /// On the remote object itself, as object metadata.
    ObjectMetadata,
    /// In a small marker file inside the remote directory.
    Marker,
}

/// What the payload is on the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadKind {
    /// No hook changed the payload: whatever the local path is, as is. A
    /// directory is mirrored with its own names and metadata on each object.
    Plain,
    /// A single remote object (a Zip archive, or an encrypted file).
    Object,
    /// A directory of per-file objects, each named `<relative path><object_suffix>`.
    Tree {
        /// What every object name ends with (`.zst`, `.zst.enc`).
        object_suffix: String,
        /// Where the state lives for this payload.
        state: StateLocation,
    },
}

/// The remote name and kind of a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadShape {
    /// Name of the remote object or directory.
    pub name: String,
    /// What it holds.
    pub kind: PayloadKind,
    /// What a directory payload calls itself in its marker (`zip-files`,
    /// `zip-pool`), so a pull or push can tell it from another layout. `None`
    /// for a payload without a marker.
    pub payload: Option<&'static str>,
}

impl PayloadShape {
    /// The shape of an untouched payload called `name`.
    pub fn plain(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: PayloadKind::Plain,
            payload: None,
        }
    }

    /// The shape the `hooks` leave a payload called `name` in, folding their
    /// effects in declared order.
    pub fn of(hooks: &[HookConfig], name: &str) -> Self {
        hooks
            .iter()
            .fold(Self::plain(name), |shape, hook| hook.shape(shape))
    }

    /// Whether the payload is a directory of per-file objects.
    pub fn is_tree(&self) -> bool {
        matches!(self.kind, PayloadKind::Tree { .. })
    }

    /// Where the state of this payload lives.
    pub fn state(&self) -> StateLocation {
        match &self.kind {
            PayloadKind::Tree { state, .. } => *state,
            _ => StateLocation::ObjectMetadata,
        }
    }

    /// What every per-file object name ends with; empty when objects keep
    /// their names.
    pub fn object_suffix(&self) -> &str {
        match &self.kind {
            PayloadKind::Tree { object_suffix, .. } => object_suffix,
            _ => "",
        }
    }
}
