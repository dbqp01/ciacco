//! Plugins shipped inside the desktop app. Their manifest and JS entry are
//! embedded so a fresh profile can install them without network access.

use std::{fs, path::Path};

use crate::contracts::{CoreError, CoreResult};

use super::manifest::{PluginManifest, PluginRuntimeKind};

pub struct BundledFile {
    pub path: &'static str,
    pub contents: &'static str,
}

pub struct BundledPlugin {
    pub manifest_json: &'static str,
    pub files: &'static [BundledFile],
}

impl BundledPlugin {
    pub fn manifest(&self) -> CoreResult<PluginManifest> {
        let manifest: PluginManifest = serde_json::from_str(self.manifest_json).map_err(|err| {
            CoreError::Internal(format!("Bundled plugin manifest is invalid: {err}"))
        })?;
        manifest.validate()?;
        Ok(manifest)
    }
}

pub static BUNDLED_PLUGINS: &[BundledPlugin] = &[
    BundledPlugin {
        manifest_json: include_str!("../../../../plugins/internet-radio/manifest.json"),
        files: &[BundledFile {
            path: "index.js",
            contents: include_str!("../../../../plugins/internet-radio/index.js"),
        }],
    },
    BundledPlugin {
        manifest_json: include_str!("../../../../plugins/audius/manifest.json"),
        files: &[BundledFile {
            path: "index.js",
            contents: include_str!("../../../../plugins/audius/index.js"),
        }],
    },
];

pub fn catalog() -> CoreResult<Vec<PluginManifest>> {
    BUNDLED_PLUGINS
        .iter()
        .map(BundledPlugin::manifest)
        .collect()
}

pub fn find(plugin_id: &str) -> CoreResult<&'static BundledPlugin> {
    for plugin in BUNDLED_PLUGINS {
        let manifest = plugin.manifest()?;
        if manifest.id == plugin_id && manifest.runtime == PluginRuntimeKind::Js {
            return Ok(plugin);
        }
    }
    Err(CoreError::NotFound(format!(
        "El plugin incluido '{plugin_id}' no existe"
    )))
}

/// This is a content comparison, not a claim about the download channel.
/// In particular, the ID, version and allowed domains alone are not proof.
pub(super) fn matches_install(dir: &Path, manifest: &PluginManifest) -> bool {
    let Ok(plugin) = find(&manifest.id) else {
        return false;
    };
    plugin.manifest().is_ok_and(|m| m == *manifest)
        && plugin.files.iter().all(|file| {
            let path = dir.join(file.path);
            fs::metadata(&path).is_ok_and(|meta| meta.len() == file.contents.len() as u64)
                && fs::read(path).is_ok_and(|bytes| bytes == file.contents.as_bytes())
        })
}
