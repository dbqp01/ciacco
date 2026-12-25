//! Read-only validation of local plugin packages before installation.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::contracts::{CoreError, CoreResult};

use super::manifest::{PluginManifest, PluginRuntimeKind};

/// Maximum local package size, aligned with the installer's 20 MiB limit.
const MAX_PACKAGE_BYTES: usize = 20 * 1024 * 1024;
/// Maximum total uncompressed size declared by archive entries.
const MAX_UNCOMPRESSED_BYTES: u64 = 100 * 1024 * 1024;
/// Maximum number of entries accepted in a plugin archive.
const MAX_ZIP_ENTRIES: usize = 10_000;
/// Upper bound for `manifest.json` so preview never reads an unbounded file.
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const DIRECTORY_DIGEST_DOMAIN: &[u8] = b"ciacco-plugin-dir-v1\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginInstallSourceKind {
    Directory,
    Zip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInstallPreview {
    pub manifest: PluginManifest,
    pub source: PluginInstallSourceKind,
    /// SHA-256 of the exact bytes/directory snapshot shown to the user.
    /// Pass it back to `install_from_path_verified` or `install_from_url` so
    /// acceptance installs only the reviewed content.
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInstallUrlPreview {
    pub manifest: PluginManifest,
    pub sha256: String,
}

/// Inspecciona una ruta local (directorio o archivo `.zip`) sin instalar nada.
pub fn inspect_path(path: &Path) -> CoreResult<PluginInstallPreview> {
    inspect_path_with_limits(path, InspectLimits::DEFAULT)
}

/// Inspecciona bytes ZIP en memoria sin extraer a disco.
pub fn inspect_zip_bytes(bytes: &[u8]) -> CoreResult<PluginInstallPreview> {
    inspect_zip_bytes_with_limits(bytes, InspectLimits::DEFAULT)
}

#[derive(Debug, Clone, Copy)]
struct InspectLimits {
    max_package_bytes: usize,
    max_uncompressed_bytes: u64,
    max_zip_entries: usize,
    max_manifest_bytes: u64,
}

impl InspectLimits {
    const DEFAULT: Self = Self {
        max_package_bytes: MAX_PACKAGE_BYTES,
        max_uncompressed_bytes: MAX_UNCOMPRESSED_BYTES,
        max_zip_entries: MAX_ZIP_ENTRIES,
        max_manifest_bytes: MAX_MANIFEST_BYTES,
    };
}

#[derive(Debug, Clone, Copy)]
struct ZipEntryMeta {
    index: usize,
    is_dir: bool,
}

fn inspect_path_with_limits(
    path: &Path,
    limits: InspectLimits,
) -> CoreResult<PluginInstallPreview> {
    let metadata = fs::metadata(path).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            CoreError::NotFound(format!("No se encontró el plugin en '{}'", path.display()))
        } else {
            CoreError::InvalidArgument(format!(
                "No se pudo inspeccionar la ruta del plugin '{}': {err}",
                path.display()
            ))
        }
    })?;
    if metadata.is_dir() {
        return inspect_directory(path, limits);
    }
    if !metadata.is_file() {
        return Err(CoreError::InvalidArgument(format!(
            "La ruta '{}' no es un directorio ni un archivo de plugin",
            path.display()
        )));
    }
    if metadata.len() > limits.max_package_bytes as u64 {
        return Err(package_too_large(limits));
    }
    let bytes = fs::read(path).map_err(|err| {
        CoreError::InvalidArgument(format!(
            "No se pudo leer el paquete del plugin '{}': {err}",
            path.display()
        ))
    })?;
    inspect_zip_bytes_with_limits(&bytes, limits)
}

pub(crate) struct DirectorySnapshot {
    pub(crate) manifest: PluginManifest,
    pub(crate) files: Vec<(String, Vec<u8>)>,
    pub(crate) directories: Vec<String>,
    pub(crate) sha256: String,
}

/// Reads and validates a plugin directory once into an immutable in-memory
/// snapshot. Installation writes these exact bytes, so later changes on disk
/// cannot alter what is published.
pub(crate) fn read_directory_snapshot(dir: &Path) -> CoreResult<DirectorySnapshot> {
    read_directory_snapshot_with_limits(dir, InspectLimits::DEFAULT)
}

fn inspect_directory(dir: &Path, limits: InspectLimits) -> CoreResult<PluginInstallPreview> {
    let DirectorySnapshot {
        manifest, sha256, ..
    } = read_directory_snapshot_with_limits(dir, limits)?;
    Ok(PluginInstallPreview {
        manifest,
        source: PluginInstallSourceKind::Directory,
        sha256,
    })
}

fn read_directory_snapshot_with_limits(
    dir: &Path,
    limits: InspectLimits,
) -> CoreResult<DirectorySnapshot> {
    let metadata = fs::symlink_metadata(dir).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            CoreError::NotFound(format!("No se encontró el plugin en '{}'", dir.display()))
        } else {
            CoreError::InvalidArgument(format!(
                "No se pudo inspeccionar la carpeta del plugin '{}': {err}",
                dir.display()
            ))
        }
    })?;
    if metadata.file_type().is_symlink() {
        return Err(CoreError::InvalidArgument(format!(
            "La carpeta del plugin '{}' no puede ser un enlace simbólico",
            dir.display()
        )));
    }
    if !metadata.is_dir() {
        return Err(CoreError::InvalidArgument(format!(
            "La ruta '{}' no es una carpeta de plugin",
            dir.display()
        )));
    }

    let mut files = Vec::new();
    let mut directories = Vec::new();
    let mut total_bytes = 0u64;
    walk_directory(
        dir,
        "",
        &mut files,
        &mut directories,
        &mut total_bytes,
        limits,
    )?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    directories.sort();

    let raw_manifest = files
        .iter()
        .find(|(path, _)| path == "manifest.json")
        .map(|(_, bytes)| bytes.as_slice());
    let Some(raw_manifest) = raw_manifest else {
        if directories.iter().any(|path| path == "manifest.json") {
            return Err(CoreError::InvalidArgument(format!(
                "manifest.json en '{}' no es un archivo regular",
                dir.display()
            )));
        }
        return Err(CoreError::NotFound(format!(
            "No se encontró manifest.json en '{}'",
            dir.display()
        )));
    };
    let manifest = parse_manifest(
        raw_manifest,
        &format!("'{}'", dir.join("manifest.json").display()),
    )?;
    validate_directory_snapshot_entry(&manifest, &files, &directories)?;
    let sha256 = directory_sha256(&files);
    Ok(DirectorySnapshot {
        manifest,
        files,
        directories,
        sha256,
    })
}

fn walk_directory(
    current: &Path,
    relative: &str,
    files: &mut Vec<(String, Vec<u8>)>,
    directories: &mut Vec<String>,
    total_bytes: &mut u64,
    limits: InspectLimits,
) -> CoreResult<()> {
    let mut entries = fs::read_dir(current)
        .map_err(|err| {
            CoreError::InvalidArgument(format!(
                "No se pudo leer la carpeta del plugin '{}': {err}",
                current.display()
            ))
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| {
            CoreError::InvalidArgument(format!(
                "No se pudo leer una entrada de '{}': {err}",
                current.display()
            ))
        })?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            return Err(CoreError::InvalidArgument(format!(
                "La carpeta del plugin '{}' contiene un nombre no UTF-8",
                current.display()
            )));
        };
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains(['/', '\\'])
            || name.chars().any(char::is_control)
        {
            return Err(CoreError::InvalidArgument(format!(
                "La carpeta del plugin contiene un nombre no permitido: '{name}'"
            )));
        }
        if files.len() + directories.len() >= limits.max_zip_entries {
            return Err(CoreError::InvalidArgument(format!(
                "El plugin contiene más de {} entradas",
                limits.max_zip_entries
            )));
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|err| {
            CoreError::InvalidArgument(format!(
                "No se pudo inspeccionar '{}' en la carpeta del plugin: {err}",
                path.display()
            ))
        })?;
        let rel = if relative.is_empty() {
            name.to_string()
        } else {
            format!("{relative}/{name}")
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            return Err(CoreError::InvalidArgument(format!(
                "La carpeta del plugin no puede contener enlaces simbólicos: '{rel}'"
            )));
        }
        if file_type.is_dir() {
            directories.push(rel.clone());
            walk_directory(&path, &rel, files, directories, total_bytes, limits)?;
        } else if file_type.is_file() {
            let remaining = (limits.max_package_bytes as u64).saturating_sub(*total_bytes);
            let cap = if rel == "manifest.json" {
                remaining.min(limits.max_manifest_bytes)
            } else {
                remaining
            };
            let file = File::open(&path).map_err(|err| {
                CoreError::InvalidArgument(format!(
                    "No se pudo abrir '{}' en la carpeta del plugin: {err}",
                    path.display()
                ))
            })?;
            let mut bytes = Vec::new();
            file.take(cap.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|err| {
                    CoreError::InvalidArgument(format!(
                        "No se pudo leer '{}' en la carpeta del plugin: {err}",
                        path.display()
                    ))
                })?;
            if bytes.len() as u64 > cap {
                if rel == "manifest.json" {
                    return Err(manifest_too_large(limits.max_manifest_bytes));
                }
                return Err(package_too_large(limits));
            }
            *total_bytes = (*total_bytes).saturating_add(bytes.len() as u64);
            files.push((rel, bytes));
        } else {
            return Err(CoreError::InvalidArgument(format!(
                "La carpeta del plugin contiene una entrada no regular: '{rel}'"
            )));
        }
    }
    Ok(())
}

fn validate_directory_snapshot_entry(
    manifest: &PluginManifest,
    files: &[(String, Vec<u8>)],
    directories: &[String],
) -> CoreResult<()> {
    if manifest.runtime != PluginRuntimeKind::Js {
        return Ok(());
    }
    super::manifest::validate_relative_entry(&manifest.entry)?;
    let entry = normalized_manifest_entry(&manifest.entry)?;
    if files.iter().any(|(path, _)| path == &entry) {
        return Ok(());
    }
    if directories.iter().any(|path| path == &entry) {
        return Err(CoreError::InvalidArgument(format!(
            "La entrada JS '{}' no es un archivo regular",
            manifest.entry
        )));
    }
    Err(CoreError::NotFound(format!(
        "Falta el archivo de entrada JS '{}' en la carpeta del plugin",
        manifest.entry
    )))
}

fn directory_sha256(files: &[(String, Vec<u8>)]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DIRECTORY_DIGEST_DOMAIN);
    hasher.update((files.len() as u64).to_le_bytes());
    for (path, bytes) in files {
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn parse_manifest(raw: &[u8], location: &str) -> CoreResult<PluginManifest> {
    let manifest: PluginManifest = serde_json::from_slice(raw).map_err(|err| {
        let reason = if err.is_eof() {
            "JSON incompleto"
        } else if err.is_syntax() {
            "error de sintaxis JSON"
        } else if err.is_data() {
            "estructura de manifiesto inválida"
        } else {
            "error de lectura JSON"
        };
        CoreError::InvalidArgument(format!(
            "Manifiesto de plugin inválido en {location}: {reason} (línea {}, columna {})",
            err.line(),
            err.column()
        ))
    })?;
    manifest.validate()?;
    Ok(manifest)
}

fn normalized_manifest_entry(entry: &str) -> CoreResult<String> {
    let trimmed = entry.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains(':')
    {
        return Err(CoreError::InvalidArgument(format!(
            "La entrada JS '{entry}' debe ser una ruta relativa segura"
        )));
    }
    let mut segments = Vec::new();
    for segment in entry.split(['/', '\\']) {
        if segment.is_empty() {
            return Err(CoreError::InvalidArgument(format!(
                "La entrada JS '{entry}' contiene una ruta no permitida"
            )));
        }
        if segment == "." {
            continue;
        }
        if segment == ".." || segment.chars().any(char::is_control) {
            return Err(CoreError::InvalidArgument(format!(
                "La entrada JS '{entry}' contiene una ruta no permitida"
            )));
        }
        let windows_trimmed = segment.trim_end_matches([' ', '.']);
        if windows_trimmed.is_empty() || windows_trimmed == ".." {
            return Err(CoreError::InvalidArgument(format!(
                "La entrada JS '{entry}' contiene un segmento no permitido"
            )));
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        return Err(CoreError::InvalidArgument(format!(
            "La entrada JS '{entry}' no apunta a un archivo"
        )));
    }
    Ok(segments.join("/"))
}

fn inspect_zip_bytes_with_limits(
    bytes: &[u8],
    limits: InspectLimits,
) -> CoreResult<PluginInstallPreview> {
    if bytes.len() > limits.max_package_bytes {
        return Err(package_too_large(limits));
    }
    if bytes.is_empty() {
        return Err(CoreError::InvalidArgument(
            "El archivo ZIP del plugin está vacío".into(),
        ));
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
        CoreError::InvalidArgument(format!("Archivo ZIP de plugin inválido: {err}"))
    })?;
    if archive.len() > limits.max_zip_entries {
        return Err(CoreError::InvalidArgument(format!(
            "El archivo ZIP del plugin contiene más de {} entradas",
            limits.max_zip_entries
        )));
    }

    let mut entries: HashMap<String, ZipEntryMeta> = HashMap::with_capacity(archive.len());
    let mut uncompressed: u64 = 0;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|err| {
            CoreError::InvalidArgument(format!("Entrada ZIP de plugin corrupta (#{index}): {err}"))
        })?;
        if file
            .unix_mode()
            .is_some_and(|mode| (mode & 0o170000) == 0o120000)
        {
            return Err(CoreError::InvalidArgument(
                "El archivo ZIP del plugin no puede contener enlaces simbólicos".into(),
            ));
        }
        let size = file.size();
        uncompressed = uncompressed.checked_add(size).ok_or_else(|| {
            CoreError::InvalidArgument(format!(
                "El archivo ZIP del plugin supera el límite de {} bytes descomprimidos",
                limits.max_uncompressed_bytes
            ))
        })?;
        if uncompressed > limits.max_uncompressed_bytes {
            return Err(CoreError::InvalidArgument(format!(
                "El archivo ZIP del plugin supera el límite de {} bytes descomprimidos",
                limits.max_uncompressed_bytes
            )));
        }
        let is_dir = file.is_dir();
        let raw_name = file.name().map_err(|err| {
            CoreError::InvalidArgument(format!("Nombre de entrada ZIP inválido (#{index}): {err}"))
        })?;
        let Some(path) = normalize_zip_entry_path(&raw_name, is_dir)? else {
            continue;
        };
        if entries
            .insert(path, ZipEntryMeta { index, is_dir })
            .is_some()
        {
            return Err(CoreError::InvalidArgument(
                "El archivo ZIP del plugin contiene una entrada duplicada".into(),
            ));
        }
    }

    let root_prefix = resolve_manifest_root(&entries)?;
    let manifest_key = match &root_prefix {
        Some(prefix) => format!("{prefix}/manifest.json"),
        None => "manifest.json".to_string(),
    };
    let manifest_meta = entries
        .get(&manifest_key)
        .copied()
        .ok_or_else(missing_root_manifest_error)?;

    let mut manifest_bytes = Vec::new();
    {
        let file = archive.by_index(manifest_meta.index).map_err(|err| {
            CoreError::InvalidArgument(format!(
                "No se pudo leer manifest.json del archivo ZIP: {err}"
            ))
        })?;
        if file.size() > limits.max_manifest_bytes {
            return Err(manifest_too_large(limits.max_manifest_bytes));
        }
        let mut limited = file.take(limits.max_manifest_bytes.saturating_add(1));
        limited.read_to_end(&mut manifest_bytes).map_err(|err| {
            CoreError::InvalidArgument(format!(
                "No se pudo leer manifest.json del archivo ZIP: {err}"
            ))
        })?;
    }
    if manifest_bytes.len() as u64 > limits.max_manifest_bytes {
        return Err(manifest_too_large(limits.max_manifest_bytes));
    }

    let manifest = parse_manifest(&manifest_bytes, "manifest.json del paquete ZIP")?;
    if manifest.runtime == PluginRuntimeKind::Js {
        super::manifest::validate_relative_entry(&manifest.entry)?;
        let entry_path = normalized_manifest_entry(&manifest.entry)?;
        let expected = match &root_prefix {
            Some(prefix) => format!("{prefix}/{entry_path}"),
            None => entry_path,
        };
        if entries.get(&expected).is_none_or(|entry| entry.is_dir) {
            return Err(CoreError::NotFound(format!(
                "Falta el archivo de entrada JS '{}' en el archivo ZIP del plugin",
                manifest.entry
            )));
        }
    }

    Ok(PluginInstallPreview {
        manifest,
        source: PluginInstallSourceKind::Zip,
        sha256: super::registry::sha256_hex(bytes),
    })
}

fn resolve_manifest_root(entries: &HashMap<String, ZipEntryMeta>) -> CoreResult<Option<String>> {
    if entries
        .get("manifest.json")
        .is_some_and(|entry| !entry.is_dir)
    {
        return Ok(None);
    }
    let mut top_level_dirs = BTreeSet::new();
    for (path, entry) in entries {
        if let Some((first, _)) = path.split_once('/') {
            top_level_dirs.insert(first.to_string());
        } else if entry.is_dir {
            top_level_dirs.insert(path.clone());
        }
    }
    let mut dirs = top_level_dirs.into_iter();
    match (dirs.next(), dirs.next()) {
        (Some(dir), None)
            if entries
                .get(&format!("{dir}/manifest.json"))
                .is_some_and(|entry| !entry.is_dir) =>
        {
            Ok(Some(dir))
        }
        _ => Err(missing_root_manifest_error()),
    }
}

fn normalize_zip_entry_path(raw_name: &str, is_dir: bool) -> CoreResult<Option<String>> {
    if raw_name.contains('\0') {
        return Err(CoreError::InvalidArgument(
            "El archivo ZIP del plugin contiene una ruta no válida".into(),
        ));
    }
    let unified = raw_name.replace('\\', "/");
    if unified.starts_with('/') || unified.contains(':') {
        return Err(CoreError::InvalidArgument(
            "El archivo ZIP del plugin contiene una ruta absoluta o no permitida".into(),
        ));
    }
    let mut segments = Vec::new();
    for segment in unified.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." || segment.chars().any(char::is_control) {
            return Err(CoreError::InvalidArgument(
                "El archivo ZIP del plugin contiene una ruta con traversal".into(),
            ));
        }
        let windows_trimmed = segment.trim_end_matches([' ', '.']);
        if windows_trimmed.is_empty() || windows_trimmed == ".." {
            return Err(CoreError::InvalidArgument(
                "El archivo ZIP del plugin contiene una ruta no permitida".into(),
            ));
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        if is_dir {
            return Ok(None);
        }
        return Err(CoreError::InvalidArgument(
            "El archivo ZIP del plugin contiene una entrada sin nombre".into(),
        ));
    }
    Ok(Some(segments.join("/")))
}

fn package_too_large(limits: InspectLimits) -> CoreError {
    CoreError::InvalidArgument(format!(
        "El paquete del plugin supera el límite de {} bytes",
        limits.max_package_bytes
    ))
}

fn manifest_too_large(max_bytes: u64) -> CoreError {
    CoreError::InvalidArgument(format!(
        "manifest.json supera el límite de {max_bytes} bytes"
    ))
}

fn missing_root_manifest_error() -> CoreError {
    CoreError::InvalidArgument(
        "El archivo ZIP del plugin debe contener manifest.json en la raíz o en una única carpeta de primer nivel"
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Cursor, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    use super::*;

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "ciacco-install-preview-{label}-{}-{nanos}-{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn js_manifest(entry: &str) -> PluginManifest {
        serde_json::from_value(json!({
            "id": "preview-js",
            "name": "Preview JS",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "js",
            "entry": entry,
            "capabilities": ["home"],
            "allowedDomains": ["example.invalid"]
        }))
        .expect("valid js manifest")
    }

    fn http_manifest() -> PluginManifest {
        serde_json::from_value(json!({
            "id": "preview-http",
            "name": "Preview HTTP",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "http",
            "endpoint": "https://example.invalid/api",
            "capabilities": ["search"],
            "allowedDomains": ["example.invalid"]
        }))
        .expect("valid http manifest")
    }

    fn write_dir_plugin(root: &Path, manifest: &PluginManifest, files: &[(&str, &str)]) {
        fs::create_dir_all(root).expect("create plugin dir");
        fs::write(
            root.join("manifest.json"),
            serde_json::to_vec(manifest).expect("serialize manifest"),
        )
        .expect("write manifest");
        for &(name, contents) in files {
            let path = root.join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create entry parent");
            }
            fs::write(path, contents).expect("write entry");
        }
    }

    fn zip_entries(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for &(name, contents) in entries {
            let options = SimpleFileOptions::default();
            writer.start_file(name, options).expect("start zip entry");
            writer.write_all(contents).expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    fn manifest_bytes(manifest: &PluginManifest) -> Vec<u8> {
        serde_json::to_vec(manifest).expect("serialize manifest")
    }

    #[test]
    fn inspect_directory_returns_manifest_preview_without_installing() {
        let temp = TempDir::new("valid-dir");
        let plugin = temp.path().join("plugin");
        let manifest = js_manifest("index.js");
        write_dir_plugin(
            &plugin,
            &manifest,
            &[("index.js", "globalThis.plugin = {};")],
        );

        let preview = inspect_path(&plugin).expect("inspect directory");

        assert_eq!(preview.source, PluginInstallSourceKind::Directory);
        assert_eq!(preview.manifest, manifest);
        assert!(plugin.join("manifest.json").is_file());
        assert!(plugin.join("index.js").is_file());
    }

    #[test]
    fn inspect_directory_supports_nested_entry_and_http_runtime() {
        let temp = TempDir::new("nested-dir");
        let plugin = temp.path().join("nested");
        let manifest = js_manifest("dist/index.js");
        write_dir_plugin(&plugin, &manifest, &[("dist/index.js", "export {};")]);
        let preview = inspect_path(&plugin).expect("inspect nested entry");
        assert_eq!(preview.manifest.entry, "dist/index.js");
        assert_eq!(preview.source, PluginInstallSourceKind::Directory);

        let http_dir = temp.path().join("http");
        let http = http_manifest();
        write_dir_plugin(&http_dir, &http, &[]);
        let preview = inspect_path(&http_dir).expect("inspect http dir");
        assert_eq!(preview.manifest, http);
        assert_eq!(preview.source, PluginInstallSourceKind::Directory);
    }

    #[test]
    fn inspect_directory_errors_for_missing_paths_and_invalid_manifests() {
        let temp = TempDir::new("dir-errors");
        let missing = temp.path().join("missing");
        assert!(matches!(
            inspect_path(&missing),
            Err(CoreError::NotFound(_))
        ));

        let no_manifest = temp.path().join("no-manifest");
        fs::create_dir_all(&no_manifest).expect("create dir");
        assert!(matches!(
            inspect_path(&no_manifest),
            Err(CoreError::NotFound(_))
        ));

        let invalid_json = temp.path().join("invalid-json");
        fs::create_dir_all(&invalid_json).expect("create dir");
        fs::write(invalid_json.join("manifest.json"), b"{not json").expect("write manifest");
        assert!(matches!(
            inspect_path(&invalid_json),
            Err(CoreError::InvalidArgument(_))
        ));

        let invalid_version = temp.path().join("invalid-version");
        fs::create_dir_all(&invalid_version).expect("create dir");
        let mut manifest = http_manifest();
        manifest.api_version = 2;
        fs::write(
            invalid_version.join("manifest.json"),
            manifest_bytes(&manifest),
        )
        .expect("write manifest");
        assert!(matches!(
            inspect_path(&invalid_version),
            Err(CoreError::InvalidArgument(_))
        ));

        let manifest_dir = temp.path().join("manifest-is-dir");
        fs::create_dir_all(manifest_dir.join("manifest.json")).expect("create nested dir");
        assert!(matches!(
            inspect_path(&manifest_dir),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_directory_requires_js_entry_file() {
        let temp = TempDir::new("missing-entry");
        let plugin = temp.path().join("plugin");
        let manifest = js_manifest("index.js");
        write_dir_plugin(&plugin, &manifest, &[]);
        assert!(matches!(inspect_path(&plugin), Err(CoreError::NotFound(_))));

        let dir_entry = temp.path().join("dir-entry");
        write_dir_plugin(&dir_entry, &manifest, &[]);
        fs::create_dir_all(dir_entry.join("index.js")).expect("create dir named as entry");
        assert!(matches!(
            inspect_path(&dir_entry),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_directory_rejects_unsafe_js_entry_paths() {
        let temp = TempDir::new("unsafe-entry");
        fs::write(temp.path().join("outside.js"), "outside").expect("write outside");
        for (index, entry) in [
            "../outside.js",
            "/abs.js",
            "C:/evil.js",
            "sub/../../evil.js",
            "sub//empty.js",
            "a/.. /b.js",
            ".",
        ]
        .into_iter()
        .enumerate()
        {
            let plugin = temp.path().join(format!("plugin-{index}"));
            write_dir_plugin(&plugin, &js_manifest(entry), &[("index.js", "inside")]);
            assert!(
                matches!(inspect_path(&plugin), Err(CoreError::InvalidArgument(_))),
                "entry {entry} must be rejected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn inspect_directory_rejects_symlinked_js_entry() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new("symlink-entry");
        let outside = temp.path().join("outside.js");
        fs::write(&outside, "outside").expect("write outside");
        let plugin = temp.path().join("plugin");
        write_dir_plugin(&plugin, &js_manifest("index.js"), &[]);
        symlink(&outside, plugin.join("index.js")).expect("create symlink");
        assert!(matches!(
            inspect_path(&plugin),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_path_reads_zip_file_and_rejects_invalid_files() {
        let temp = TempDir::new("zip-file");
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let zip_bytes = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        let zip_path = temp.path().join("plugin.zip");
        fs::write(&zip_path, zip_bytes).expect("write zip");

        let preview = inspect_path(&zip_path).expect("inspect zip file");
        assert_eq!(preview.source, PluginInstallSourceKind::Zip);
        assert_eq!(preview.manifest, manifest);

        let bad_path = temp.path().join("bad.zip");
        fs::write(&bad_path, b"not a zip archive").expect("write bad zip");
        assert!(matches!(
            inspect_path(&bad_path),
            Err(CoreError::InvalidArgument(_))
        ));
        assert!(matches!(
            inspect_path(&temp.path().join("absent.zip")),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn inspect_path_accepts_http_zip_without_js_entry() {
        let temp = TempDir::new("http-zip");
        let manifest = http_manifest();
        let manifest_raw = manifest_bytes(&manifest);
        let zip_bytes = zip_entries(&[("manifest.json", manifest_raw.as_slice())]);
        let zip_path = temp.path().join("http.zip");
        fs::write(&zip_path, zip_bytes).expect("write zip");

        let preview = inspect_path(&zip_path).expect("inspect http zip");
        assert_eq!(preview.source, PluginInstallSourceKind::Zip);
        assert_eq!(preview.manifest, manifest);
    }

    #[test]
    fn inspect_zip_accepts_root_and_single_folder_manifests() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let root_zip = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        let preview = inspect_zip_bytes(&root_zip).expect("root manifest zip");
        assert_eq!(preview.source, PluginInstallSourceKind::Zip);
        assert_eq!(preview.manifest, manifest);

        let folder_zip = zip_entries(&[
            ("plugin/manifest.json", manifest_raw.as_slice()),
            ("plugin/index.js", b"globalThis.plugin = {};".as_slice()),
            ("README.txt", b"extra root file".as_slice()),
        ]);
        let preview = inspect_zip_bytes(&folder_zip).expect("folder manifest zip");
        assert_eq!(preview.source, PluginInstallSourceKind::Zip);
        assert_eq!(preview.manifest, manifest);
    }

    #[test]
    fn inspect_zip_rejects_missing_or_ambiguous_manifest_root() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);

        let no_manifest = zip_entries(&[("index.js", b"globalThis.plugin = {};".as_slice())]);
        assert!(matches!(
            inspect_zip_bytes(&no_manifest),
            Err(CoreError::InvalidArgument(_))
        ));

        let two_folders = zip_entries(&[
            ("one/manifest.json", manifest_raw.as_slice()),
            ("one/index.js", b"globalThis.plugin = {};".as_slice()),
            ("two/manifest.json", manifest_raw.as_slice()),
            ("two/index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&two_folders),
            Err(CoreError::InvalidArgument(_))
        ));

        let too_deep = zip_entries(&[
            ("wrapper/plugin/manifest.json", manifest_raw.as_slice()),
            (
                "wrapper/plugin/index.js",
                b"globalThis.plugin = {};".as_slice(),
            ),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&too_deep),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_zip_rejects_invalid_manifest_content() {
        let invalid_json = zip_entries(&[
            ("manifest.json", b"{broken".as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&invalid_json),
            Err(CoreError::InvalidArgument(_))
        ));

        let mut manifest = js_manifest("index.js");
        manifest.api_version = 9;
        let manifest_raw = manifest_bytes(&manifest);
        let invalid_manifest = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&invalid_manifest),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_zip_requires_js_entry_inside_manifest_root() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);

        let missing = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("other.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&missing),
            Err(CoreError::NotFound(_))
        ));

        let outside_folder = zip_entries(&[
            ("plugin/manifest.json", manifest_raw.as_slice()),
            ("plugin/other.js", b"globalThis.plugin = {};".as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&outside_folder),
            Err(CoreError::NotFound(_))
        ));

        let dir_entry = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js/", b"".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&dir_entry),
            Err(CoreError::NotFound(_))
        ));

        let traversal_entry = js_manifest("../index.js");
        let traversal_raw = manifest_bytes(&traversal_entry);
        let traversal = zip_entries(&[
            ("manifest.json", traversal_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        assert!(matches!(
            inspect_zip_bytes(&traversal),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_zip_rejects_traversal_and_absolute_entry_names() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        for bad_path in [
            "../evil.txt",
            "plugin/../../evil.txt",
            "/evil.txt",
            "\\evil.txt",
            "C:/evil.txt",
            "..\\evil.txt",
            "a/.. /evil.txt",
            "\\\\server\\share\\evil.txt",
        ] {
            let archive = zip_entries(&[
                ("manifest.json", manifest_raw.as_slice()),
                ("index.js", b"globalThis.plugin = {};".as_slice()),
                (bad_path, b"bad".as_slice()),
            ]);
            assert!(
                matches!(
                    inspect_zip_bytes(&archive),
                    Err(CoreError::InvalidArgument(_))
                ),
                "zip entry {bad_path} must be rejected"
            );
        }
    }

    #[test]
    fn inspect_zip_rejects_symlink_entries() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        writer
            .start_file("manifest.json", options)
            .expect("start manifest");
        writer.write_all(&manifest_raw).expect("write manifest");
        writer.start_file("index.js", options).expect("start entry");
        writer
            .write_all(b"globalThis.plugin = {};")
            .expect("write entry");
        writer
            .add_symlink("link", "/outside", options)
            .expect("add symlink");
        let archive = writer.finish().expect("finish zip").into_inner();
        let err = inspect_zip_bytes(&archive).expect_err("symlink must be rejected");
        assert!(matches!(err, CoreError::InvalidArgument(_)));
        assert!(err.to_string().contains("simbólicos"));
    }

    #[test]
    fn inspect_zip_rejects_corrupt_archives() {
        assert!(matches!(
            inspect_zip_bytes(&[]),
            Err(CoreError::InvalidArgument(_))
        ));
        assert!(matches!(
            inspect_zip_bytes(b"not a zip archive"),
            Err(CoreError::InvalidArgument(_))
        ));
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let valid = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        let truncated = &valid[..valid.len() / 2];
        assert!(matches!(
            inspect_zip_bytes(truncated),
            Err(CoreError::InvalidArgument(_))
        ));
    }

    #[test]
    fn inspect_zip_rejects_duplicate_entries() {
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let archive = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
            ("./index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        let err = inspect_zip_bytes(&archive).expect_err("duplicate must be rejected");
        assert!(matches!(err, CoreError::InvalidArgument(_)));
        assert!(err.to_string().contains("duplicada"));
    }

    #[test]
    fn inspect_zip_enforces_package_and_entry_limits() {
        assert_eq!(MAX_PACKAGE_BYTES, 20 * 1024 * 1024);
        assert_eq!(MAX_UNCOMPRESSED_BYTES, 100 * 1024 * 1024);
        assert_eq!(MAX_ZIP_ENTRIES, 10_000);

        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let archive = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);

        let too_large_package = InspectLimits {
            max_package_bytes: 8,
            ..InspectLimits::DEFAULT
        };
        assert!(matches!(
            inspect_zip_bytes_with_limits(&archive, too_large_package),
            Err(CoreError::InvalidArgument(_))
        ));

        let too_many_entries = InspectLimits {
            max_zip_entries: 1,
            ..InspectLimits::DEFAULT
        };
        assert!(matches!(
            inspect_zip_bytes_with_limits(&archive, too_many_entries),
            Err(CoreError::InvalidArgument(_))
        ));

        let too_much_uncompressed = InspectLimits {
            max_uncompressed_bytes: 4,
            ..InspectLimits::DEFAULT
        };
        let err =
            inspect_zip_bytes_with_limits(&archive, too_much_uncompressed).expect_err("limit");
        assert!(err.to_string().contains("descomprimidos"));

        let manifest_too_big = InspectLimits {
            max_manifest_bytes: 8,
            ..InspectLimits::DEFAULT
        };
        let err = inspect_zip_bytes_with_limits(&archive, manifest_too_big).expect_err("limit");
        assert!(err.to_string().contains("manifest.json supera"));
    }

    #[test]
    fn inspect_path_enforces_package_limit_before_reading() {
        let temp = TempDir::new("path-limit");
        let manifest = js_manifest("index.js");
        let manifest_raw = manifest_bytes(&manifest);
        let archive = zip_entries(&[
            ("manifest.json", manifest_raw.as_slice()),
            ("index.js", b"globalThis.plugin = {};".as_slice()),
        ]);
        let zip_path = temp.path().join("plugin.zip");
        fs::write(&zip_path, archive).expect("write zip");
        let limits = InspectLimits {
            max_package_bytes: 4,
            ..InspectLimits::DEFAULT
        };
        assert!(matches!(
            inspect_path_with_limits(&zip_path, limits),
            Err(CoreError::InvalidArgument(_))
        ));
    }
}
