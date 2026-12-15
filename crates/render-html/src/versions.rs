//! The `versions` collection, as a plugin building versioned docs (the
//! `versions` builtin, or one replacing it) writes it: the version being
//! built and the list of versions. render-html only reads it.

use lsdocs_plugin_sdk::Shape;
use lsdocs_plugin_sdk::hooks::Collection;
use serde::{Deserialize, Serialize};

/// The `versions` collection: one entry in a versioned build, none
/// otherwise.
pub const VERSIONS: Collection<VersionsInfo> = Collection::new("versions");

/// The `versions` entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct VersionsInfo {
    /// The version being built.
    pub version: String,
    /// Its label for readers.
    pub title: String,
    /// Names that point at it.
    pub aliases: Vec<String>,
    /// The URL of the version list (mike's `versions.json`), relative to
    /// the build's root folder.
    pub list: String,
    /// Every version, as the list is after this build.
    pub versions: Vec<ListedVersion>,
}

/// A version in [`VersionsInfo::versions`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct ListedVersion {
    /// The version, its folder's name.
    pub version: String,
    /// Its label for readers.
    pub title: String,
    /// Names that point at it.
    pub aliases: Vec<String>,
}
