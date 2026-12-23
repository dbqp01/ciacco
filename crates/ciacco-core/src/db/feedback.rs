//! Local recommendation feedback snapshots; no provider calls and never a catalog import.
use rusqlite::params;

use crate::db::{schema::parse_delimited, Database, DbResult, PluginTrackReaction};
use crate::player::preferences::{Candidate, TrackPreferences, VoteHint};

#[derive(Default)]
pub(crate) struct VoteWrite {
    pub reaction_changed: bool,
    pub evidence_changed: bool,
}

struct VoteCopy {
    uri: String,
    file: String,
    size: u64,
    mtime: i64,
}
fn vote_copy(r: &rusqlite::Row<'_>) -> rusqlite::Result<VoteCopy> {
    Ok(VoteCopy {
        uri: r.get(0)?,
        file: r.get(1)?,
        size: r.get::<_, Option<u64>>(2)?.unwrap_or(0),
        mtime: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
    })
}
fn current_aliases(copies: Vec<VoteCopy>) -> Vec<String> {
    let mut files = std::collections::HashMap::new();
    let mut aliases = Vec::new();
    for copy in copies {
        let valid = files.entry(copy.file.clone()).or_insert_with(|| {
            Database::indexed_copy_is_current(&copy.file, copy.size, copy.mtime)
        });
        if *valid {
            aliases.extend([copy.uri, copy.file]);
        }
    }
    aliases
}

impl Database {
    /// The extra evidence belongs to an explicit local reaction only. It must
    /// not create a library entry or store a stream URL, cover or credentials.
    pub(crate) fn write_track_reaction(
        &self,
        provider: &str,
        remote_id: &str,
        reaction: PluginTrackReaction,
        hint: Option<&VoteHint>,
    ) -> DbResult<VoteWrite> {
        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction()?;
        let mut evidence_changed = false;
        let changed = if reaction == PluginTrackReaction::None {
            tx.execute(
                "DELETE FROM PluginTrackReaction WHERE PluginID=?1 AND RemoteID=?2",
                params![provider, remote_id],
            )?
        } else {
            let changed = tx.execute("INSERT INTO PluginTrackReaction (PluginID,RemoteID,Reaction) VALUES (?1,?2,?3)
                    ON CONFLICT (PluginID,RemoteID) DO UPDATE SET Reaction=excluded.Reaction WHERE PluginTrackReaction.Reaction<>excluded.Reaction",
                params![provider,remote_id,reaction as i32])?;
            if let Some(hint) = hint.filter(|v| v.usable()) {
                evidence_changed = tx.execute("INSERT INTO TrackFeedbackHint (PluginID,RemoteID,Title,Credit,Album,DurationMs) VALUES (?1,?2,?3,?4,?5,?6)
                    ON CONFLICT (PluginID,RemoteID) DO UPDATE SET Title=excluded.Title,Credit=excluded.Credit,Album=excluded.Album,DurationMs=excluded.DurationMs
                    WHERE (Title,Credit,Album,DurationMs) <> (excluded.Title,excluded.Credit,excluded.Album,excluded.DurationMs)",
                    params![provider,remote_id,hint.title,hint.artists.join(", "),hint.album,i64::try_from(hint.duration_ms).unwrap_or(0)])? != 0;
            }
            changed
        };
        tx.commit()?;
        Ok(VoteWrite {
            reaction_changed: changed != 0,
            evidence_changed,
        })
    }

    /// Only certified provider identities for the same physical recording.
    /// Never cross a name, partial audio fingerprint, or importer match here.
    pub(crate) fn verified_vote_aliases(&self, path: &str) -> DbResult<Vec<String>> {
        let copies = {
            let conn = self.lock_conn()?;
            let mut stmt = conn.prepare_cached(
            "WITH seed(id) AS (
            SELECT c.TrackID FROM PluginDownloadedCopy c JOIN Track t ON t.TrackID=c.TrackID
               AND t.Path=c.FilePath COLLATE BINARY WHERE c.PluginUri=?1
            UNION SELECT t.TrackID FROM Track t WHERE t.Path=?1)
            SELECT c.PluginUri,t.Path,t.FileSize,t.DateFileModified FROM seed s JOIN Track t ON t.TrackID=s.id
            JOIN PluginDownloadedCopy c ON c.TrackID=t.TrackID AND c.FilePath=t.Path COLLATE BINARY
            WHERE COALESCE(t.IndexingSuccess,1)=1",
        )?;
            let records = stmt
                .query_map([path], vote_copy)?
                .collect::<Result<Vec<_>, _>>()?;
            records
        };
        Ok(current_aliases(copies))
    }

    pub(crate) fn track_preferences(&self) -> DbResult<TrackPreferences> {
        let (mut pref, copies) = self.indexed_preferences()?;
        pref.rejected.extend(current_aliases(copies));
        Ok(pref)
    }

    fn indexed_preferences(&self) -> DbResult<(TrackPreferences, Vec<VoteCopy>)> {
        let mut certificates = Vec::new();
        let conn = self.lock_conn()?;
        let mut pref = TrackPreferences::default();
        let mut local = conn.prepare_cached(
            "SELECT e.Target,t.TrackTitle,t.Artists,t.AlbumTitle,t.Duration,t.Genres
               FROM RecommendationExclusion e LEFT JOIN Track t ON t.Path=e.Target
               WHERE e.Provider='' AND e.Kind='track'",
        )?;
        let mut rows = local.query([])?;
        while let Some(r) = rows.next()? {
            let val = |idx| {
                r.get::<_, Option<String>>(idx)
                    .map(Option::unwrap_or_default)
            };
            let path = val(0)?;
            let title = val(1)?;
            let credit = parse_delimited(Some(&val(2)?)).join(", ");
            let album = val(3)?;
            let tags = parse_delimited(Some(&val(5)?));
            let duration_ms = r.get::<_, Option<i64>>(4)?.unwrap_or(0).max(0) as u64;
            pref.vote(
                Candidate {
                    path: &path,
                    title: &title,
                    credit: &credit,
                    album: &album,
                    duration_ms,
                },
                false,
                &tags,
            );
        }
        let mut remote=conn.prepare_cached("SELECT 'plugin://'||r.PluginID||'/'||r.RemoteID,r.Reaction,
            COALESCE(h.Title,''),COALESCE(h.Credit,''),COALESCE(h.Album,''),COALESCE(h.DurationMs,0)
            FROM PluginTrackReaction r LEFT JOIN TrackFeedbackHint h ON h.PluginID=r.PluginID AND h.RemoteID=r.RemoteID")?;
        let mut rows = remote.query([])?;
        while let Some(r) = rows.next()? {
            let val = |idx| r.get::<_, String>(idx);
            let path = val(0)?;
            let title = val(2)?;
            let credit = val(3)?;
            let album = val(4)?;
            pref.vote(
                Candidate {
                    path: &path,
                    title: &title,
                    credit: &credit,
                    album: &album,
                    duration_ms: r.get::<_, i64>(5)?.max(0) as u64,
                },
                r.get::<_, i32>(1)? > 0,
                &[],
            );
        }
        if !pref.rejected.is_empty() {
            let mut aliases=conn.prepare_cached("WITH seed(id) AS (
                SELECT t.TrackID FROM RecommendationExclusion e JOIN Track t ON t.Path=e.Target
                  WHERE e.Provider='' AND e.Kind='track'),
              blocked(id) AS (
                SELECT id FROM seed UNION SELECT t.TrackID FROM seed s JOIN Track src ON src.TrackID=s.id
                  JOIN Track t ON t.AudioHash=src.AudioHash WHERE COALESCE(src.AudioHash,'')<>''
                    AND t.FileSize=src.FileSize AND t.FileSize>0 AND t.Duration=src.Duration AND t.Duration>0
                    AND COALESCE(t.Artists,'')<>'' AND t.Artists=src.Artists
                    AND COALESCE(t.AlbumTitle,'')=COALESCE(src.AlbumTitle,'')
                    AND COALESCE(t.TrackTitle,'')<>'' AND t.TrackTitle=src.TrackTitle COLLATE NOCASE)
              SELECT t.Path FROM blocked b JOIN Track t ON t.TrackID=b.id WHERE COALESCE(t.Path,'')<>''")?;
            for path in aliases.query_map([], |r| r.get::<_, String>(0))? {
                pref.rejected.insert(path?);
            }
        }
        if !pref.rejected.is_empty() {
            // Explicit votes propagate across verified copies only. Do not
            // let an importer match or a weak metadata fingerprint become
            // transitive proof of another provider's recording.
            let mut copies = conn.prepare_cached("WITH voted(id) AS (
                SELECT t.TrackID FROM RecommendationExclusion e JOIN Track t ON t.Path=e.Target
                  WHERE e.Provider='' AND e.Kind='track'
                UNION SELECT c.TrackID FROM PluginTrackReaction r JOIN PluginDownloadedCopy c
                  ON c.PluginUri=('plugin://'||r.PluginID||'/'||r.RemoteID) COLLATE BINARY
                  JOIN Track linked ON linked.TrackID=c.TrackID AND linked.Path=c.FilePath COLLATE BINARY
                  WHERE r.Reaction=-1)
                SELECT c.PluginUri,t.Path,t.FileSize,t.DateFileModified FROM voted v JOIN Track t ON t.TrackID=v.id
                JOIN PluginDownloadedCopy c ON c.TrackID=t.TrackID AND c.FilePath=t.Path COLLATE BINARY
                WHERE COALESCE(t.IndexingSuccess,1)=1")?;
            certificates = copies
                .query_map([], vote_copy)?
                .collect::<Result<Vec<_>, _>>()?;
        }
        if pref.needs_library_credits() {
            let mut stmt=conn.prepare_cached("SELECT DISTINCT Artists FROM Track WHERE COALESCE(Artists,'')<>'' AND COALESCE(Path,'')<>'' AND instr(Path,'://')=0")?;
            for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
                pref.credit_library(&parse_delimited(Some(&raw?)));
            }
        }
        Ok((pref, certificates))
    }
}
