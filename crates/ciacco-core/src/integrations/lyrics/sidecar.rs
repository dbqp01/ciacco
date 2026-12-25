//! Atomic sidecar writes with DB-backed rollback for manual lyric edits.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::MAX_LRC_BYTES;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn append_name(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.file_name().expect("sidecar has a file name"));
    name.push(suffix);
    path.with_file_name(name)
}

pub(super) fn read_existing(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
        Ok(meta) if !meta.is_file() || meta.len() > MAX_LRC_BYTES => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "No es un archivo de letra normal de hasta 2 MB.",
            ));
        }
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_LRC_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_LRC_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "La letra supera 2 MB.",
        ));
    }
    Ok(Some(bytes))
}

fn create_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn suffix() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!(
        "{millis}.{}.{}",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    )
}

struct StagedFile(PathBuf);

impl StagedFile {
    fn new(path: &Path, bytes: &[u8]) -> io::Result<Self> {
        let staged = append_name(path, &format!(".{}.tmp", suffix()));
        create_file(&staged, bytes)?;
        Ok(Self(staged))
    }

    fn replace(&self, path: &Path) -> io::Result<()> {
        fs::rename(&self.0, path)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct BackupCopy {
    path: PathBuf,
    created: bool,
}

fn backup(path: &Path, original: &[u8]) -> io::Result<BackupCopy> {
    let direct = append_name(path, ".bak");
    match create_file(&direct, original) {
        Ok(()) => Ok(BackupCopy {
            path: direct,
            created: true,
        }),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if read_existing(&direct)?.as_deref() == Some(original) {
                return Ok(BackupCopy {
                    path: direct,
                    created: false,
                });
            }
            // Never overwrite the first copy if a later revision needs a backup.
            let versioned = append_name(path, &format!(".{}.bak", suffix()));
            create_file(&versioned, original)?;
            Ok(BackupCopy {
                path: versioned,
                created: true,
            })
        }
        Err(error) => Err(error),
    }
}

pub(super) fn verify_unshared_sidecar(track: &Path) -> io::Result<()> {
    let parent = track.parent().filter(|dir| dir.is_dir()).ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "La carpeta de la pista no existe.")
    })?;
    let stem = track
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let neighbor = entry.path();
        if neighbor.file_name() != track.file_name()
            && neighbor
                .file_stem()
                .is_some_and(|name| name.to_string_lossy().to_lowercase() == stem)
            && crate::db::indexer::is_supported_audio_file(&neighbor)
            && !entry.file_type()?.is_dir()
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Otra pista comparte este .lrc. Guarda la letra en la biblioteca.",
            ));
        }
    }
    Ok(())
}

#[derive(Debug)]
pub(super) struct SavedSidecar {
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SidecarWriteError {
    ChangedExternally,
    Message(String),
}

impl SidecarWriteError {
    pub(super) fn into_message(self) -> String {
        match self {
            Self::ChangedExternally => {
                "El .lrc cambió fuera de Ciacco; vuelve a cargarlo antes de guardar.".to_string()
            }
            Self::Message(message) => message,
        }
    }
}

fn remove_new_backup(backup: Option<&BackupCopy>, original: Option<&[u8]>) {
    let Some(backup) = backup.filter(|backup| backup.created) else {
        return;
    };
    if read_existing(&backup.path).ok().flatten().as_deref() == original {
        let _ = fs::remove_file(&backup.path);
    }
}

/// Publish `lrc` to `path` and then run `store_in_app`.
///
/// If the database/store step fails, a replaced sidecar is restored from bytes
/// staged on the same volume and a newly created sidecar is removed. A backup
/// of the original sidecar stays only after a committed edit, matching Studio.
pub(super) fn save_with_rollback(
    track: &Path,
    path: &Path,
    lrc: &str,
    store_in_app: impl FnOnce() -> Result<(), String>,
) -> Result<SavedSidecar, String> {
    save_with_expected_rollback(track, path, lrc, None, store_in_app)
        .map_err(SidecarWriteError::into_message)
}

/// Same atomic publish and rollback as [`save_with_rollback`], and verifies
/// that the sidecar still contains `expected_existing` (when supplied) before
/// staging a backup or replacing the file. A mismatch returns
/// [`SidecarWriteError::ChangedExternally`] without creating a backup or
/// touching the sidecar or database.
pub(super) fn save_with_expected_rollback(
    track: &Path,
    path: &Path,
    lrc: &str,
    expected_existing: Option<&[u8]>,
    store_in_app: impl FnOnce() -> Result<(), String>,
) -> Result<SavedSidecar, SidecarWriteError> {
    verify_unshared_sidecar(track).map_err(|err| SidecarWriteError::Message(err.to_string()))?;
    let original = read_existing(path)
        .map_err(|err| SidecarWriteError::Message(format!("No se pudo leer el .lrc: {err}")))?;
    if expected_existing.is_some_and(|expected| original.as_deref() != Some(expected)) {
        return Err(SidecarWriteError::ChangedExternally);
    }
    let replacement = lrc.as_bytes();
    if original.as_deref() == Some(replacement) {
        store_in_app().map_err(SidecarWriteError::Message)?;
        return Ok(SavedSidecar { backup_path: None });
    }

    // Both replacement and rollback are ready on the same volume before any
    // change is published. The original is backed up as bytes, not decoded.
    let staged = StagedFile::new(path, replacement)
        .map_err(|err| SidecarWriteError::Message(format!("No se pudo preparar el .lrc: {err}")))?;
    let rollback = original
        .as_deref()
        .map(|bytes| StagedFile::new(path, bytes))
        .transpose()
        .map_err(|err| {
            SidecarWriteError::Message(format!(
                "No se pudo preparar la restauración del .lrc: {err}"
            ))
        })?;
    let backup_copy = original
        .as_deref()
        .map(|bytes| backup(path, bytes))
        .transpose()
        .map_err(|err| {
            SidecarWriteError::Message(format!(
                "No se pudo respaldar el .lrc; no se guardó la edición: {err}"
            ))
        })?;
    if read_existing(path).ok().as_ref() != Some(&original) {
        remove_new_backup(backup_copy.as_ref(), original.as_deref());
        return Err(SidecarWriteError::ChangedExternally);
    }
    if let Err(err) = staged.replace(path) {
        remove_new_backup(backup_copy.as_ref(), original.as_deref());
        return Err(SidecarWriteError::Message(format!(
            "No se pudo sustituir el .lrc: {err}"
        )));
    }
    if let Err(db_error) = store_in_app() {
        if matches!(read_existing(path), Ok(Some(ref bytes)) if bytes == replacement) {
            let restored = match rollback {
                Some(staged) => staged.replace(path),
                None => fs::remove_file(path),
            };
            if restored.is_ok() {
                remove_new_backup(backup_copy.as_ref(), original.as_deref());
                return Err(SidecarWriteError::Message(db_error));
            }
        }
        return Err(SidecarWriteError::Message(format!(
            "No se pudo guardar en la biblioteca ni restaurar el .lrc anterior: {db_error}"
        )));
    }
    Ok(SavedSidecar {
        backup_path: backup_copy.map(|backup| backup.path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        dir: PathBuf,
        track: PathBuf,
        sidecar: PathBuf,
        backup: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("ciacco-studio-sidecar-{}", suffix()));
            fs::create_dir(&dir).unwrap();
            let track = dir.join("Prueba.wav");
            fs::write(&track, b"fixture path; no decoder is used").unwrap();
            Self {
                sidecar: dir.join("Prueba.lrc"),
                backup: dir.join("Prueba.lrc.bak"),
                dir,
                track,
            }
        }

        fn save(
            &self,
            lrc: &str,
            store: impl FnOnce() -> Result<(), String>,
        ) -> Result<(), String> {
            save_with_rollback(&self.track, &self.sidecar, lrc, store).map(|_| ())
        }

        fn backups(&self) -> Vec<PathBuf> {
            fs::read_dir(&self.dir)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "bak"))
                .collect()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn preserves_original_bytes_and_keeps_versioned_backup_on_second_edit() {
        let f = Fixture::new();
        let original = b"\xff\xfe[\0]"; // UTF-16 BOM and partial legacy bytes, preserved verbatim.
        fs::write(&f.sidecar, original).unwrap();
        let other = f.dir.join("Otra.lrc");
        fs::write(&other, b"segundo archivo").unwrap();
        let first = "[00:00.12]Primera versión";
        let second = "[00:00.15]Segunda versión";
        f.save(first, || Ok(())).unwrap();
        assert_eq!(fs::read(&f.backup).unwrap(), original);
        assert_eq!(fs::read(&f.sidecar).unwrap(), first.as_bytes());

        f.save(second, || Ok(())).unwrap();
        f.save(second, || Ok(())).unwrap(); // No new sidecar/backup for identical bytes.
        let backups = f.backups();
        assert_eq!(backups.len(), 2);
        let versioned = backups.iter().find(|path| **path != f.backup).unwrap();
        assert_eq!(fs::read(versioned).unwrap(), first.as_bytes());
        assert_eq!(fs::read(&f.backup).unwrap(), original);
        assert_eq!(fs::read(&f.sidecar).unwrap(), second.as_bytes());
        assert_eq!(fs::read(other).unwrap(), b"segundo archivo");
    }

    #[test]
    fn refuses_to_publish_when_a_backup_cannot_be_created() {
        let f = Fixture::new();
        fs::write(&f.sidecar, b"original").unwrap();
        fs::create_dir(&f.backup).unwrap();
        let error = f
            .save("[00:00.15]Edición", || {
                panic!("database must not be touched")
            })
            .unwrap_err();
        assert!(error.contains("respaldar"));
        assert_eq!(fs::read(&f.sidecar).unwrap(), b"original");
        assert!(f.backup.is_dir());
    }

    #[test]
    fn refuses_before_backup_when_the_expected_sidecar_bytes_changed() {
        let f = Fixture::new();
        fs::write(&f.sidecar, b"actual").unwrap();
        let error = save_with_expected_rollback(
            &f.track,
            &f.sidecar,
            "[00:00.15]Edición",
            Some(b"observado"),
            || panic!("database must not be touched"),
        )
        .unwrap_err();
        assert_eq!(error, SidecarWriteError::ChangedExternally);
        assert_eq!(fs::read(&f.sidecar).unwrap(), b"actual");
        assert!(f.backups().is_empty());
    }

    #[test]
    fn rolls_back_both_replaced_and_new_sidecars_on_database_failure() {
        let f = Fixture::new();
        let edited = "[00:00.15]Edición";
        let fail = || {
            assert_eq!(fs::read(&f.sidecar).unwrap(), edited.as_bytes());
            Err("base ocupada".to_string())
        };
        assert_eq!(f.save(edited, fail).unwrap_err(), "base ocupada");
        assert!(!f.sidecar.exists());
        fs::write(&f.sidecar, b"original").unwrap();
        assert_eq!(f.save(edited, fail).unwrap_err(), "base ocupada");
        assert_eq!(fs::read(&f.sidecar).unwrap(), b"original");
        assert!(f.backups().is_empty());
        fs::write(&f.backup, b"original").unwrap();
        assert_eq!(f.save(edited, fail).unwrap_err(), "base ocupada");
        assert_eq!(fs::read(&f.sidecar).unwrap(), b"original");
        assert_eq!(f.backups(), vec![f.backup.clone()]);
        assert_eq!(fs::read(&f.backup).unwrap(), b"original");
        assert!(fs::read_dir(&f.dir).unwrap().all(|entry| entry
            .unwrap()
            .path()
            .extension()
            .is_none_or(|ext| ext != "tmp")));
    }

    #[test]
    fn never_touches_a_sidecar_shared_with_another_audio_file() {
        let f = Fixture::new();
        let other_track = f.dir.join("Prueba.flac");
        fs::write(&other_track, b"otra pista").unwrap();
        fs::write(&f.sidecar, b"letra compartida").unwrap();
        let error = f
            .save("[00:00.15]Edición", || {
                panic!("database must not be touched")
            })
            .unwrap_err();
        assert!(error.contains("Otra pista"));
        assert_eq!(fs::read(&other_track).unwrap(), b"otra pista");
        assert_eq!(fs::read(&f.sidecar).unwrap(), b"letra compartida");
        assert!(f.backups().is_empty());
    }
}
