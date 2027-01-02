//! Temporary Select folders. A selector job owns an immutable catalog snapshot.
//! Never interpret an external identifier as a path, search query, or script.
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use bmz_render::scene::SelectRowKind;
use serde::Deserialize;

use super::{
    SelectItem, enabled_root_paths, in_settings_stack, parse_search_query, root_folder_items,
};
use crate::config::app_config::AppConfig;
use crate::storage::common::hex_to_hash;

mod session;
#[cfg(test)]
pub(super) use session::channel;
pub(super) use session::{Client, Delivery, Requests, Session};

// Only in-memory navigation keys. NUL cannot occur in a filesystem path,
// even on platforms that allow relative directories named "bmz-tool:music".
const ROOT: &str = "\0bmz-tool:";
const ITEM: &str = "\0bmz-tool-item:";

pub(super) fn is_external_path(path: &str) -> bool {
    path.starts_with(ROOT) || path.starts_with(ITEM)
}

pub(super) fn in_tool_folder(stack: &[String]) -> bool {
    stack.first().is_some_and(|path| path.starts_with(ROOT))
}

pub(super) fn in_picker(stack: &[String]) -> bool {
    in_tool_folder(stack) && stack.get(1).is_some_and(|path| path.starts_with(ITEM))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Definition {
    pub folder: String,
    pub title: String,
    pub items: Vec<Entry>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(remote = "Self", deny_unknown_fields)]
pub(super) struct Entry {
    #[serde(rename = "type")]
    kind: Kind,
    item: String,
    #[serde(default, deserialize_with = "optional_string")]
    title: Option<String>,
    #[serde(default, deserialize_with = "optional_string")]
    sha256: Option<String>,
}

// Derived struct decoding also accepts positional arrays. Require a JSON object
// and pass the map directly to the derive so duplicate fields remain errors.
impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> serde::de::Visitor<'de> for Object {
            type Value = Entry;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a folder item object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Entry, A::Error> {
                Entry::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        de.deserialize_map(Object)
    }
}

// Optional fields may be omitted. An explicit null is not a string.
fn optional_string<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<String>, D::Error> {
    String::deserialize(de).map(Some)
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Action,
    Label,
    Browse,
    Chart,
}

pub(super) enum Edit {
    Register(Definition),
    Update(Definition),
    Remove(String),
}

struct Folder {
    definition: Definition,
    path: String,
    revision: u64,
    // A menu row is selected by item ID. An open picker is valid only
    // while that ID has continuously been a browse item.
    browse_paths: BTreeMap<String, String>,
}

#[derive(Clone, Default)]
pub(super) struct Catalog {
    revision: u64,
    roots_revision: u64,
    folders: BTreeMap<String, Arc<Folder>>,
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn valid_title(title: &str) -> bool {
    !title.trim().is_empty()
        && title.chars().count() <= 96
        && !title.chars().any(super::is_external_text_control)
}

impl Definition {
    fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        valid_title(&self.title)
            && (1..=32).contains(&self.items.len())
            && self.items.iter().all(|entry| {
                valid_id(&entry.item)
                    && keys.insert(&entry.item)
                    && match (entry.kind, &entry.sha256) {
                        (Kind::Chart, Some(hash)) => {
                            hex_to_hash::<32>(hash).is_ok()
                                && entry.title.as_deref().is_none_or(valid_title)
                        }
                        (Kind::Chart, None) | (_, Some(_)) => false,
                        _ => entry.title.as_deref().is_some_and(valid_title),
                    }
            })
    }
}

fn row(path: String, name: &str) -> SelectItem {
    // Command rows use the player's built-in virtual folder presentation. In
    // particular the file browser and autoplay must not treat these as directories.
    SelectItem::Folder { path, name: name.into(), kind: SelectRowKind::Command, summary: None }
}

impl Catalog {
    fn apply(&mut self, edit: Edit) -> Result<u64, &'static str> {
        let id = match &edit {
            Edit::Register(def) | Edit::Update(def) => &def.folder,
            Edit::Remove(folder) => folder,
        };
        if !valid_id(id) {
            return Err("invalid");
        }
        let previous = self.folders.get(id);
        if matches!(edit, Edit::Register(_)) != previous.is_none() {
            return Err("stale");
        }
        let revision = self.revision + 1;
        match edit {
            Edit::Remove(id) => {
                self.folders.remove(&id);
                self.roots_revision = if self.folders.is_empty() { 0 } else { revision };
            }
            Edit::Register(definition) | Edit::Update(definition) => {
                if previous.is_none() && self.folders.len() >= 8 {
                    return Err("limit");
                }
                if !definition.valid() {
                    return Err("invalid");
                }
                if previous.is_none_or(|folder| folder.definition.title != definition.title) {
                    self.roots_revision = revision;
                }
                // Keep the same key across edits. A new registration is a new
                // root, even if the tool reuses an id before Select refreshes.
                let path = previous.map_or_else(
                    || format!("{ROOT}{}:{revision}", definition.folder),
                    |folder| folder.path.clone(),
                );
                let browse_paths = definition
                    .items
                    .iter()
                    .filter(|entry| entry.kind == Kind::Browse)
                    .map(|entry| {
                        let id = &entry.item;
                        let path = previous
                            .and_then(|folder| folder.browse_paths.get(id))
                            .cloned()
                            .unwrap_or_else(|| format!("{ITEM}{id}:{revision}"));
                        (id.clone(), path)
                    })
                    .collect();
                self.folders.insert(
                    definition.folder.clone(),
                    Arc::new(Folder { definition, path, revision, browse_paths }),
                );
            }
        }
        self.revision = revision;
        Ok(revision)
    }

    pub(super) fn prepend_roots(&self, items: &mut Vec<SelectItem>) {
        items.splice(0..0, self.folders.values().map(|f| row(f.path.clone(), &f.definition.title)));
    }

    fn folder(&self, path: &str) -> Option<&Arc<Folder>> {
        let (id, _) = path.strip_prefix(ROOT)?.split_once(':')?;
        self.folders.get(id).filter(|f| f.path == path)
    }
}

impl Folder {
    fn same_item_order(&self, other: &Self) -> bool {
        let before = &self.definition.items;
        let after = &other.definition.items;
        self.path == other.path
            && before.len() == after.len()
            && before.iter().zip(after).all(|(a, b)| a.item == b.item)
    }

    fn accepts_buffered_input_from(&self, other: &Self) -> bool {
        // A buffered move can precede a confirmation in the same input batch.
        self.same_item_order(other)
            && self
                .definition
                .items
                .iter()
                .zip(&other.definition.items)
                .all(|(a, b)| a == b || (a.kind == Kind::Label && b.kind == Kind::Label))
    }

    fn entry(&self, path: &str) -> Option<&Entry> {
        let key = path.strip_prefix(ITEM)?;
        self.definition.items.iter().find(|entry| entry.item == key)
    }

    fn entry_for_row(&self, row: Option<&SelectItem>) -> Option<&Entry> {
        let SelectItem::Folder { path, .. } = row? else { return None };
        self.entry(path)
    }

    fn browse_entry(&self, path: &str) -> Option<&Entry> {
        let (row, _) = path.rsplit_once(':')?;
        let entry = self.entry(row)?;
        (self.browse_paths.get(&entry.item)? == path).then_some(entry)
    }

    fn rows(&self) -> Vec<SelectItem> {
        self.definition
            .items
            .iter()
            .map(|entry| {
                let name = entry.title.as_deref().or(entry.sha256.as_deref()).unwrap_or_default();
                row(format!("{ITEM}{}", entry.item), name)
            })
            .collect()
    }
}

/// The version belongs to the rows on screen. Editing a different menu must
/// not reload a song list, interrupt a chart check or disable confirmation.
enum View<'a> {
    Root(u64),
    Menu(&'a Folder),
    Browse(&'a Folder, &'a Entry),
    Shortcut(&'a Folder),
    Native,
    Removed,
}

impl<'a> View<'a> {
    fn resolve(catalog: Option<&'a Catalog>, stack: &[String]) -> Self {
        let Some(first) = stack.first() else {
            return Self::Root(catalog.map_or(0, |catalog| catalog.roots_revision));
        };
        if !in_tool_folder(stack) {
            return Self::Native;
        }
        let Some(folder) = catalog.and_then(|catalog| catalog.folder(first)) else {
            return Self::Removed;
        };
        let Some(path) = stack.get(1) else { return Self::Menu(folder) };
        // Settings beneath a picker still depend on that picker. Only a
        // shortcut taken directly from the menu has no browse ancestor.
        if in_settings_stack(&stack[..2]) || parse_search_query(path).is_some() {
            return Self::Shortcut(folder);
        }
        match folder.browse_entry(path) {
            Some(entry) => Self::Browse(folder, entry),
            _ => Self::Removed,
        }
    }

    fn revision(&self) -> Option<u64> {
        match self {
            Self::Root(revision) => Some(*revision),
            Self::Menu(folder) => Some(folder.revision),
            Self::Native | Self::Shortcut(_) | Self::Browse(..) => Some(0),
            Self::Removed => None,
        }
    }
}

pub(super) fn list_revision(catalog: Option<&Catalog>, stack: &[String]) -> Option<u64> {
    View::resolve(catalog, stack).revision()
}

/// A revoked picker can leave its menu intact. A removed menu leaves only the root.
pub(super) fn valid_depth(catalog: Option<&Catalog>, stack: &[String]) -> usize {
    if !matches!(View::resolve(catalog, stack), View::Removed) {
        return stack.len();
    }
    usize::from(catalog.is_some_and(|c| c.folder(&stack[0]).is_some()))
}

/// An obsolete branch returns an empty list so normal navigation walks up to
/// the first valid parent. Only the built-in browser resolves song directories.
pub(super) fn menu(
    catalog: Option<&Catalog>,
    stack: &[String],
    config: &AppConfig,
) -> Option<Vec<SelectItem>> {
    match View::resolve(catalog, stack) {
        View::Native | View::Shortcut(_) | View::Root(_) => None,
        View::Removed => Some(Vec::new()),
        View::Browse(..) => {
            (stack.len() == 2).then(|| root_folder_items(&enabled_root_paths(config)))
        }
        View::Menu(folder) => Some(folder.rows()),
    }
}
