use crate::contracts::{ActivePlayback, LyricsTarget, PlaybackRecording, QueueItem};

fn recording(row: &QueueItem) -> Option<PlaybackRecording> {
    if let Some((provider, id)) = crate::plugins::parse_plugin_uri(&row.path) {
        if row.track_id != 0
            || crate::plugins::validate_plugin_id(provider).is_err()
            || id.len() > 512
            || id.chars().any(char::is_control)
        {
            return None;
        }
        Some(PlaybackRecording::Remote {
            provider_id: provider.to_owned(),
            remote_id: id.to_owned(),
        })
    } else if row.track_id > 0 && !row.path.starts_with("plugin://") {
        Some(PlaybackRecording::Local {
            track_id: row.track_id,
        })
    } else {
        None
    }
}

/// The selected queue row retains the logical recording identity. Its current
/// physical copy, if any, owns metadata, artwork and the lyrics target.
pub(super) fn project(selected: &QueueItem, physical: &QueueItem) -> Option<ActivePlayback> {
    if selected.entry_id.is_empty() || selected.entry_id != physical.entry_id {
        return None;
    }
    let logical = recording(selected)?;
    let source = recording(physical)?;
    if logical != source
        && !matches!(
            (&logical, &source),
            (
                PlaybackRecording::Remote { .. },
                PlaybackRecording::Local { .. }
            )
        )
    {
        return None;
    }
    // Queue entry IDs already identify occurrences (even duplicate recordings).
    // Include the source variant/id in the key so a local promotion invalidates
    // any in-flight lyrics read for the formerly remote occurrence.
    let key = match &source {
        PlaybackRecording::Local { track_id } => format!("{}:local:{track_id}", selected.entry_id),
        PlaybackRecording::Remote {
            provider_id,
            remote_id,
        } => {
            format!("{}:remote:{provider_id}/{remote_id}", selected.entry_id)
        }
    };
    let artwork_key = physical
        .artwork_id
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .map(|id| format!("id:{id}"))
        .or_else(|| {
            physical
                .artwork_url
                .as_deref()
                .and_then(crate::plugins::artwork::logical_remote_artwork_key)
        });
    Some(ActivePlayback {
        entry_id: selected.entry_id.clone(),
        recording: logical,
        lyrics_target: LyricsTarget {
            key,
            recording: source,
        },
        artwork_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(entry: &str, id: i64, path: &str, cover: Option<&str>) -> QueueItem {
        QueueItem {
            entry_id: entry.into(),
            track_id: id,
            path: path.into(),
            title: "Fixture".into(),
            artist: "Fixture".into(),
            album: "Fixture".into(),
            duration_ms: 1000,
            artwork_id: None,
            artwork_url: cover.map(str::to_owned),
            mime_type: String::new(),
            bit_rate: 0,
            sample_rate: 0,
            lossless: false,
        }
    }

    #[test]
    fn exact_remote_occurrences_and_port_stable_artwork() {
        let one = item(
            "a",
            0,
            "plugin://fixture/Track/A",
            Some("http://127.0.0.1:41033/v1/artwork/a1234567890abcdef?v=2"),
        );
        let mut two = one.clone();
        two.entry_id = "b".into();
        two.artwork_url = Some("http://127.0.0.1:41999/v1/artwork/a1234567890abcdef?v=2".into());
        let a = project(&one, &one).unwrap();
        let b = project(&two, &two).unwrap();
        assert_eq!(
            a.recording,
            PlaybackRecording::Remote {
                provider_id: "fixture".into(),
                remote_id: "Track/A".into()
            }
        );
        assert_eq!(a.recording, b.recording);
        assert_ne!(a.lyrics_target.key, b.lyrics_target.key);
        assert!(a.artwork_key.is_some());
        assert_eq!(a.artwork_key, b.artwork_key);
        assert!(project(&one, &two).is_none());
        assert!(project(&one, &item("a", 0, "plugin://fixture/Other", None)).is_none());
        let invalid = item("a", 0, "plugin://../Track", None);
        assert!(project(&invalid, &invalid).is_none());
    }

    #[test]
    fn verified_physical_copy_changes_lyrics_not_logical_recording() {
        let selected = item("a", 0, "plugin://fixture/Track", None);
        let mut local = item("a", 29, "fixture.flac", None);
        local.artwork_id = Some("cover".into());
        let remote = project(&selected, &selected).unwrap();
        let copy = project(&selected, &local).unwrap();
        assert_eq!(copy.recording, remote.recording);
        assert_eq!(
            copy.lyrics_target.recording,
            PlaybackRecording::Local { track_id: 29 }
        );
        assert_ne!(copy.lyrics_target.key, remote.lyrics_target.key);
        assert_eq!(copy.artwork_key.as_deref(), Some("id:cover"));
        assert!(project(&item("", 0, "plugin://fixture/Track", None), &selected).is_none());
        assert!(project(&item("a", 0, "plugin://fixture/", None), &selected).is_none());
    }
}
