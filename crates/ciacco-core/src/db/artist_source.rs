//! Read-only library evidence and a separate, bounded store of *verified* public catalogues.
//! No library/download/queue rows are inserted when browsing an artist.
use super::{params, parse_delimited, Connection, Database, DbResult, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LocalArtistAnchor {
    pub track_id: i64,
    pub title: String,
    pub album: String,
    pub owned: bool,
    pub mapped_remote_id: Option<String>,
}

pub(crate) struct ArtistOrigins {
    pub anchors: Vec<LocalArtistAnchor>,
    pub version: String,
}

pub(crate) struct SourceEntry {
    pub remote_id: String,
    pub evidence: String,
    pub detail: String,
    pub fetched_at: i64,
}

fn local_key(name: &str) -> String {
    // Match the library's grouping rule, not the looser provider search key:
    // do not coalesce credits such as "Merida" and "Mérida".
    name.trim().to_lowercase()
}

fn origins(conn: &Connection, name: &str, provider: &str) -> DbResult<ArtistOrigins> {
    let key = local_key(name);
    let prefix = format!("plugin://{provider}/");
    let mut stmt = conn.prepare_cached(
        "SELECT t.TrackID, t.Artists, t.AlbumArtists, t.TrackTitle, t.AlbumTitle, m.PluginUri
         FROM Track t LEFT JOIN PluginDownloadedCopy m ON m.TrackID = t.TrackID AND m.FilePath=t.Path COLLATE BINARY
              AND substr(m.PluginUri, 1, length(?1)) = ?1 COLLATE BINARY
         WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
           AND (coalesce(t.ArtistsKey,'') = '' OR instr(t.ArtistsKey,?2) > 0)
         ORDER BY t.TrackID, m.PluginUri COLLATE BINARY",
    )?;
    // The indexer stores Unicode-lowercase, semicolon-delimited credits. Pass
    // only this artist through the map join; old rows without a key still work.
    let needle = format!(";{key};");
    let mut rows = stmt.query(params![prefix, needle])?;
    let mut anchors = Vec::new();
    while let Some(row) = rows.next()? {
        let artists = row.get_ref(1)?.as_str().ok();
        let credits = parse_delimited(artists);
        if !credits.iter().any(|credit| local_key(credit) == key) {
            continue; // an album credit alone is not a recording credit
        }
        let owners = parse_delimited(row.get_ref(2)?.as_str().ok());
        // An absent album credit does not prove ownership of this release.
        let owned = owners.first().is_some_and(|owner| local_key(owner) == key);
        let mapped_remote_id = row
            .get_ref(5)?
            .as_str()
            .ok()
            .and_then(|uri| uri.strip_prefix(&prefix))
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        anchors.push(LocalArtistAnchor {
            track_id: row.get(0)?,
            title: row.get_ref(3)?.as_str().unwrap_or_default().to_owned(),
            album: row.get_ref(4)?.as_str().unwrap_or_default().to_owned(),
            owned,
            mapped_remote_id,
        });
    }
    // Stable, versioned evidence (no track paths, local titles or credentials in link rows).
    let mut digest = Sha256::new();
    digest.update(b"ciacco.artist-origins.v1:");
    for anchor in &anchors {
        let encoded = serde_json::to_vec(anchor).expect("serializable string and integer fields");
        digest.update((encoded.len() as u64).to_le_bytes());
        digest.update(encoded);
    }
    Ok(ArtistOrigins {
        anchors,
        version: format!("{:x}", digest.finalize()),
    })
}

impl Database {
    pub(crate) fn artist_origins(&self, name: &str, provider: &str) -> DbResult<ArtistOrigins> {
        let conn = self.lock_conn()?;
        origins(&conn, name, provider)
    }

    pub(crate) fn verified_artist_entry(
        &self,
        name: &str,
        provider: &str,
        origins: &str,
        scope: &str,
    ) -> DbResult<Option<SourceEntry>> {
        self.lock_conn()?.query_row(
            "SELECT l.RemoteArtistID, l.Evidence, m.Detail, m.FetchedAt
             FROM ArtistSourceLink l JOIN ArtistSourceMetadata m USING(ProviderID, RemoteArtistID)
             WHERE l.LocalKey=?1 AND l.ProviderID=?2 AND l.AnchorVersion=?3 AND l.SourceVersion=?4 AND m.SourceVersion=?4",
            params![local_key(name), provider, origins, scope],
            |row| Ok(SourceEntry {
                remote_id: row.get(0)?, evidence: row.get(1)?,
                detail: row.get(2)?, fetched_at: row.get(3)?,
            }),
        ).optional().map_err(Into::into)
    }

    pub(crate) fn store_verified_artist(
        &self,
        name: &str,
        provider: &str,
        origin_version: &str,
        scope: &str,
        entry: &SourceEntry,
        current: &dyn Fn() -> bool,
    ) -> DbResult<bool> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        // The local library can change while the network is in flight. Recheck in
        // the same transaction that publishes the metadata + identity atomically.
        if origins(&tx, name, provider)?.version != origin_version || !current() {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO ArtistSourceMetadata(ProviderID,RemoteArtistID,Detail,FetchedAt,SourceVersion)
             VALUES(?1,?2,?3,?4,?5) ON CONFLICT(ProviderID,RemoteArtistID) DO UPDATE SET
             Detail=excluded.Detail,FetchedAt=excluded.FetchedAt,SourceVersion=excluded.SourceVersion",
            params![provider, entry.remote_id, entry.detail, entry.fetched_at, scope],
        )?;
        tx.execute(
            "INSERT INTO ArtistSourceLink(ProviderID,LocalKey,LocalName,RemoteArtistID,Evidence,AnchorVersion,SourceVersion)
             VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(ProviderID,LocalKey) DO UPDATE SET
             LocalName=excluded.LocalName, RemoteArtistID=excluded.RemoteArtistID, Evidence=excluded.Evidence,
             AnchorVersion=excluded.AnchorVersion, SourceVersion=excluded.SourceVersion",
            params![provider, local_key(name), name, entry.remote_id, entry.evidence, origin_version, scope],
        )?;
        tx.execute(
            "DELETE FROM ArtistSourceMetadata WHERE rowid IN
             (SELECT rowid FROM ArtistSourceMetadata ORDER BY FetchedAt DESC, rowid DESC LIMIT -1 OFFSET 500)",
            [],
        )?;
        if !current() {
            return Ok(false); // rolls back both tables
        }
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn invalidate_artist_link(
        &self,
        name: &str,
        provider: &str,
        origins: &str,
        scope: &str,
    ) -> DbResult<()> {
        self.lock_conn()?.execute(
            "DELETE FROM ArtistSourceLink WHERE LocalKey=?1 AND ProviderID=?2 AND AnchorVersion=?3 AND SourceVersion=?4",
            params![local_key(name), provider, origins, scope],
        )?;
        Ok(())
    }

    /// Reverse navigation by opaque identity, only for a unique link whose
    /// original local evidence still exists. Does not consult any provider.
    pub(crate) fn local_artist_for_source(
        &self,
        provider: &str,
        remote_artist_id: &str,
        scope: &str,
    ) -> DbResult<Option<String>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT l.LocalName,l.AnchorVersion FROM ArtistSourceLink l JOIN ArtistSourceMetadata m USING(ProviderID,RemoteArtistID) WHERE l.ProviderID=?1 AND l.RemoteArtistID=?2 AND l.SourceVersion=?3 AND m.SourceVersion=?3 LIMIT 2",
        )?;
        let matches = stmt
            .query_map(params![provider, remote_artist_id, scope], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let [(name, version)] = matches.as_slice() else {
            return Ok(None);
        };
        Ok((origins(&conn, name, provider)?.version == *version).then(|| name.clone()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::PluginArtistCacheRow;
    use std::cell::Cell;

    fn fixture() -> Database {
        let db = Database::open_in_memory("fixture".into(), "playlists".into()).unwrap();
        db.lock_conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO Track(TrackID,Artists,AlbumArtists,TrackTitle,AlbumTitle) VALUES
             (1,';Twin;',';Twin;','Intro','One'), (2,';Twín;',NULL,'Intro','One'),
             (3,';Lead;;Twin;',';Lead;','Intro (live)','Two');
             INSERT INTO PluginTrackMap(PluginUri,LocalTrackID) VALUES
             ('plugin://source/Song',1),('plugin://source/song',3),('plugin://peer/Song',2),
             ('plugin://source/WeakImported',1);
             UPDATE Track SET Path=TrackID||'.wav';
             INSERT INTO PluginDownloadedCopy(PluginUri,TrackID,FilePath) VALUES
             ('plugin://source/Song',1,'1.wav'),('plugin://source/song',3,'3.wav'),('plugin://peer/Song',2,'2.wav');",
            )
            .unwrap();
        db
    }
    fn entry(id: &str) -> SourceEntry {
        SourceEntry {
            remote_id: id.into(),
            evidence: "exactMap".into(),
            detail: "{}".into(),
            fetched_at: 123,
        }
    }

    #[test]
    fn links_use_local_origins_not_legacy_names_or_song_counts() {
        let db = fixture();
        let old = PluginArtistCacheRow {
            artist_key: "twin".into(),
            plugin_id: "source".into(),
            remote_id: "Guess".into(),
            ..Default::default()
        };
        db.upsert_artist_enrichment(&old).unwrap();
        let origin = db.artist_origins("Twin", "source").unwrap();
        assert_eq!(origin.anchors.len(), 2);
        assert!(origin.anchors[0].owned);
        assert!(!origin.anchors[1].owned);
        assert_eq!(origin.anchors[0].mapped_remote_id.as_deref(), Some("Song"));
        assert_eq!(origin.anchors[1].mapped_remote_id.as_deref(), Some("song"));
        assert!(db
            .verified_artist_entry("Twin", "source", &origin.version, "v1")
            .unwrap()
            .is_none());
        assert!(db
            .local_artist_for_source("source", "Guess", "v1")
            .unwrap()
            .is_none());

        assert!(db
            .store_verified_artist(
                "Twin",
                "source",
                &origin.version,
                "v1",
                &entry("Artist"),
                &|| true
            )
            .unwrap());
        let accented = db.artist_origins("Twín", "source").unwrap();
        assert_eq!(accented.anchors.len(), 1);
        assert!(
            !accented.anchors[0].owned,
            "missing album credit is not proof"
        );
        assert!(accented.anchors[0].mapped_remote_id.is_none());
        assert!(db
            .store_verified_artist(
                "Twín",
                "source",
                &accented.version,
                "v1",
                &entry("artist"),
                &|| true
            )
            .unwrap());
        assert_eq!(
            db.local_artist_for_source("source", "Artist", "v1")
                .unwrap()
                .as_deref(),
            Some("Twin")
        );
        assert_eq!(
            db.local_artist_for_source("source", "artist", "v1")
                .unwrap()
                .as_deref(),
            Some("Twín")
        );
        assert!(db
            .local_artist_for_source("peer", "Artist", "v1")
            .unwrap()
            .is_none());
        assert!(db
            .local_artist_for_source("source", "Artist", "reinstalled")
            .unwrap()
            .is_none());
        db.lock_conn()
            .unwrap()
            .execute(
                "DELETE FROM PluginTrackMap WHERE PluginUri='plugin://source/Song'",
                [],
            )
            .unwrap();
        let changed = db.artist_origins("Twin", "source").unwrap();
        assert!(db
            .verified_artist_entry("Twin", "source", &changed.version, "v1")
            .unwrap()
            .is_none());
        assert!(db
            .local_artist_for_source("source", "Artist", "v1")
            .unwrap()
            .is_none());
        assert!(!db
            .store_verified_artist(
                "Twin",
                "source",
                &origin.version,
                "v1",
                &entry("Late"),
                &|| true
            )
            .unwrap());
    }

    #[test]
    fn cancellation_at_publish_rolls_back_both_tables_and_does_not_import() {
        let db = fixture();
        let origin = db.artist_origins("Twin", "source").unwrap();
        let calls = Cell::new(0);
        let current = || {
            let count = calls.get();
            calls.set(count + 1);
            count == 0
        };
        assert!(!db
            .store_verified_artist(
                "Twin",
                "source",
                &origin.version,
                "v1",
                &entry("A"),
                &current
            )
            .unwrap());
        let counts:(i32,i32,i32,i32) = db.lock_conn().unwrap().query_row(
            "SELECT (SELECT count(*) FROM ArtistSourceLink),(SELECT count(*) FROM ArtistSourceMetadata),
             (SELECT count(*) FROM Track),(SELECT count(*) FROM PluginTrackMap)",[],
             |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!(counts, (0, 0, 3, 4));
    }

    #[test]
    fn obsolete_catalogue_eviction_cascades_to_identity_links() {
        let db = fixture();
        db.lock_conn().unwrap().execute_batch(
            "WITH RECURSIVE series(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM series WHERE i<500)
             INSERT INTO ArtistSourceMetadata(ProviderID,RemoteArtistID,Detail,SourceVersion,FetchedAt) SELECT 'p',CAST(i AS TEXT),'{}','scope',i FROM series;"
        ).unwrap();
        db.lock_conn()
            .unwrap()
            .execute(
                "INSERT INTO ArtistSourceLink VALUES('p','old','Old','1','exactMap','v','scope')",
                [],
            )
            .unwrap();
        let mut latest = entry("verified");
        latest.fetched_at = 501;
        let origin = db.artist_origins("Twin", "source").unwrap();
        assert!(db
            .store_verified_artist("Twin", "source", &origin.version, "v1", &latest, &|| true)
            .unwrap());
        let conn = db.lock_conn().unwrap();
        assert_eq!(
            conn.query_row("SELECT count(*) FROM ArtistSourceMetadata", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            500
        );
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM ArtistSourceLink WHERE ProviderID='p'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }

    #[test]
    fn migrates_artist_source_link_evidence_check_to_allow_tracks() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE ArtistSourceMetadata (
                ProviderID TEXT NOT NULL COLLATE BINARY,
                RemoteArtistID TEXT NOT NULL COLLATE BINARY,
                Detail TEXT NOT NULL,
                SourceVersion TEXT NOT NULL,
                FetchedAt INTEGER NOT NULL,
                PRIMARY KEY (ProviderID, RemoteArtistID)
            );
            CREATE TABLE ArtistSourceLink (
                ProviderID TEXT NOT NULL COLLATE BINARY,
                LocalKey TEXT NOT NULL COLLATE BINARY,
                LocalName TEXT NOT NULL,
                RemoteArtistID TEXT NOT NULL COLLATE BINARY,
                Evidence TEXT NOT NULL CHECK (Evidence IN ('exactMap', 'releases')),
                AnchorVersion TEXT NOT NULL,
                SourceVersion TEXT NOT NULL,
                PRIMARY KEY (ProviderID, LocalKey),
                FOREIGN KEY (ProviderID, RemoteArtistID)
                    REFERENCES ArtistSourceMetadata (ProviderID, RemoteArtistID) ON DELETE CASCADE
            );
            INSERT INTO ArtistSourceMetadata VALUES('p','r1','{}','s1',100);
            INSERT INTO ArtistSourceLink VALUES('p','k1','K1','r1','exactMap','a1','s1');",
        )
        .unwrap();
        crate::db::schema::initialize_database(&conn).unwrap();
        conn.execute(
            "INSERT INTO ArtistSourceLink VALUES('p','k2','K2','r1','tracks','a2','s1')",
            [],
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM ArtistSourceLink", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }
}
