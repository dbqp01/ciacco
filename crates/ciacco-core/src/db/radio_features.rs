//! Bounded feature lookup for automatic radio. Only exact IDs can attach a
//! local file. No scan, write, media decoding, or provider call is performed.
use super::{col_bool, parse_delimited, Database, DbResult};
use crate::db::schema::safe_path;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct RadioFeatures {
    pub(crate) local_id: i64,
    pub(crate) file_size: u64,
    pub(crate) file_mtime: i64,
    pub(crate) file: String,
    pub(crate) artists: Vec<String>,
    pub(crate) genres: Vec<String>,
    pub(crate) sound: Option<(f32, f32)>,
    pub(crate) liked: bool,
}

impl Database {
    pub(crate) fn radio_features(&self, keys: &[&str]) -> DbResult<HashMap<String, RadioFeatures>> {
        let mut out = HashMap::new();
        let unique: HashSet<_> = keys.iter().copied().filter(|p| !p.is_empty()).collect();
        let conn = self.lock_conn()?;
        for remote in [false, true] {
            let wanted: Vec<_> = unique
                .iter()
                .copied()
                .filter(|p| p.starts_with("plugin://") == remote)
                .map(|p| if remote { p.to_owned() } else { safe_path(p) })
                .collect();
            let (key, tables) = if remote {
                ("c.PluginUri", "PluginDownloadedCopy c JOIN Track t ON t.TrackID=c.TrackID AND t.Path=c.FilePath COLLATE BINARY")
            } else {
                ("t.SafePath", "Track t")
            };
            for chunk in wanted.chunks(256) {
                let parameters = vec!["?"; chunk.len()].join(",");
                let query = format!("SELECT {key},t.Path,t.Artists,t.Genres,a.Bpm,a.Energy,t.Love,t.TrackID,t.FileSize,t.DateFileModified
                    FROM {tables} LEFT JOIN TrackAnalysis a ON t.AudioHash=a.AudioHash
                    WHERE {key} IN ({parameters}) AND COALESCE(t.IndexingSuccess,1)=1");
                let mut stmt = conn.prepare(&query)?;
                let rows = stmt.query_map(rusqlite::params_from_iter(chunk), |row| {
                    let artists: Option<String> = row.get(2)?;
                    let genres: Option<String> = row.get(3)?;
                    let bpm: Option<f32> = row.get(4)?;
                    let energy: Option<f32> = row.get(5)?;
                    Ok((
                        row.get(0)?,
                        RadioFeatures {
                            file: row.get(1)?,
                            artists: parse_delimited(artists.as_deref()),
                            genres: parse_delimited(genres.as_deref()),
                            sound: bpm.zip(energy),
                            liked: col_bool(row, 6)?,
                            local_id: row.get(7)?,
                            file_size: super::col_u64(row, 8)?,
                            file_mtime: super::col_i64(row, 9)?,
                        },
                    ))
                })?;
                for entry in rows {
                    let (key, features) = entry?;
                    out.insert(key, features);
                }
            }
        }
        Ok(out)
    }
}
