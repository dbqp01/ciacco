use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::{
    contracts::{CoreError, CoreResult},
    models::{Album, Artist, Genre, LibrarySnapshot, Track},
    network::InternetLease,
    CiaccoCore,
};

use super::{artist_work, plugin_runtime, PluginCapability, PluginManager, PluginSearchItem};

const PROVIDER_SLOTS: usize = 4;
const PROVIDER_LIMIT: usize = 32;
const MAX_ITEMS: usize = 200;
const SEARCH_BUDGET: Duration = Duration::from_secs(6);

/// Local projection matching the existing library filter and ordering. No provider calls.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSearch {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub genres: Vec<Genre>,
}

pub fn search_local_snapshot(snapshot: LibrarySnapshot, query: &str) -> LocalSearch {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return LocalSearch::default();
    }
    let matches = |s: &str| s.to_lowercase().contains(&q);
    let mut tracks: Vec<_> = snapshot
        .tracks
        .into_iter()
        .filter(|t| {
            matches(&t.title)
                || matches(&t.artists.join(", "))
                || matches(&t.album_title)
                || t.genres.iter().any(|g| matches(g))
        })
        .collect();
    tracks.sort_by_key(|t| {
        (
            std::cmp::Reverse(t.play_count),
            std::cmp::Reverse(t.date_last_played),
        )
    });
    tracks.truncate(40);
    let mut albums: Vec<_> = snapshot
        .albums
        .into_iter()
        .filter(|a| {
            matches(&a.title)
                || matches(&if a.album_artists.is_empty() {
                    a.artists.join(", ")
                } else {
                    a.album_artists.join(", ")
                })
        })
        .collect();
    albums.sort_by_cached_key(|a| a.title.to_lowercase());
    albums.truncate(16);
    let mut artists: Vec<_> = snapshot
        .artists
        .into_iter()
        .filter(|a| matches(&a.name))
        .collect();
    artists.sort_by_cached_key(|a| a.name.to_lowercase());
    artists.truncate(16);
    let mut genres: Vec<_> = snapshot
        .genres
        .into_iter()
        .filter(|g| matches(&g.name))
        .collect();
    genres.sort_by_key(|g| std::cmp::Reverse(g.track_count));
    genres.truncate(12);
    LocalSearch {
        tracks,
        albums,
        artists,
        genres,
    }
}

impl CiaccoCore {
    pub fn federated_local_search(&self, query: &str) -> CoreResult<LocalSearch> {
        if query.trim().is_empty() {
            return Ok(LocalSearch::default());
        }
        validate_query(query)?;
        Ok(search_local_snapshot(
            self.db.get_local_search_snapshot()?,
            query,
        ))
    }
}

fn validate_query(query: &str) -> CoreResult<()> {
    if query.len() > 4096 || query.contains('\0') {
        return Err(CoreError::InvalidArgument(
            "Consulta de búsqueda no válida.".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchStatus {
    Pending,
    Ready,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSearchPage {
    pub provider_id: String,
    pub provider_name: String,
    pub status: SearchStatus,
    pub items: Vec<PluginSearchItem>,
    pub next_page: Option<u32>,
    pub truncated: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FederatedSearchSnapshot {
    pub providers: Vec<ProviderSearchPage>,
    pub done: bool,
}

type State = Arc<Mutex<FederatedSearchSnapshot>>;

/// One request owns one cancellation generation. Background tasks never hold this handle.
pub struct FederatedSearch {
    state: State,
    alive: Arc<AtomicBool>,
    authority: Option<artist_work::Current>,
}
impl FederatedSearch {
    pub fn cancel(&self) {
        self.alive.store(false, Ordering::Release);
        invalidate(&self.state);
    }
    pub fn snapshot(&self) -> FederatedSearchSnapshot {
        if self.authority.as_ref().is_some_and(|current| !current()) {
            self.cancel();
        }
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
impl Drop for FederatedSearch {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn invalidate(state: &State) {
    let mut lock = state.lock().unwrap_or_else(|e| e.into_inner());
    for row in &mut lock.providers {
        row.status = SearchStatus::Cancelled;
        row.error = None;
        row.items.clear();
        row.next_page = None;
        row.truncated = false;
    }
    lock.done = true;
}

fn provider_matches(filter: &str, id: &str) -> bool {
    filter == "all" || filter.strip_prefix("plugin:") == Some(id)
}

fn permit_pool() -> &'static Arc<Semaphore> {
    static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
    SLOTS.get_or_init(|| Arc::new(Semaphore::new(PROVIDER_SLOTS)))
}

fn finish_page(state: &State, index: usize, result: Option<super::PluginSearchResult>, page: u32) {
    let mut lock = state.lock().unwrap_or_else(|e| e.into_inner());
    let row = &mut lock.providers[index];
    if row.status != SearchStatus::Pending {
        return;
    }
    if let Some(result) = result {
        let mut ids = HashSet::new();
        let mut matches = result.items.into_iter().filter(|item| {
            let identity = match item {
                PluginSearchItem::Track(t) => (0, t.remote_id.as_str()),
                PluginSearchItem::Album(a) => (1, a.remote_id.as_str()),
                PluginSearchItem::Artist(a) => (2, a.remote_id.as_str()),
                PluginSearchItem::Playlist(p) => (3, p.remote_id.as_str()),
            };
            !identity.1.is_empty() && ids.insert((identity.0, identity.1.to_string()))
        });
        row.items = matches.by_ref().take(MAX_ITEMS).collect();
        row.truncated = matches.next().is_some();
        row.next_page = result.next_page.filter(|next| *next > page);
        row.status = SearchStatus::Ready;
    } else {
        row.status = SearchStatus::Failed;
        row.error = Some("El plugin no respondió dentro del presupuesto de búsqueda.".into());
    }
    lock.done = lock
        .providers
        .iter()
        .all(|r| r.status != SearchStatus::Pending);
}

impl PluginManager {
    /// Remote fan-out is owned by the core. The optional UI-visible allow-list cannot
    /// authorize a provider: it only restricts the active, capable set.
    pub fn begin_federated_search(
        self: &Arc<Self>,
        query: &str,
        filter: &str,
        kind: &str,
        page: u32,
        visible: Option<&[String]>,
    ) -> CoreResult<FederatedSearch> {
        validate_query(query)?;
        if page > 1000 || !matches!(kind, "track" | "album" | "artist" | "playlist") {
            return Err(CoreError::InvalidArgument(
                "Página o tipo de búsqueda no válido.".into(),
            ));
        }
        let alive = Arc::new(AtomicBool::new(true));
        let lease = self.settings.internet().lease().ok();
        let empty = || FederatedSearch {
            state: Arc::new(Mutex::new(FederatedSearchSnapshot {
                done: true,
                ..Default::default()
            })),
            alive: alive.clone(),
            authority: None,
        };
        let Some(lease) = lease else {
            return Ok(empty());
        };
        if query.trim().chars().count() < 2 {
            return Ok(empty());
        }
        let providers: Vec<_> = self
            .list_plugins()?
            .into_iter()
            .filter(|p| {
                p.enabled
                    && p.manifest.capabilities.contains(&PluginCapability::Search)
                    && provider_matches(filter, &p.manifest.id)
                    && visible.is_none_or(|ids| ids.contains(&p.manifest.id))
            })
            .take(PROVIDER_LIMIT)
            .map(|p| ProviderSearchPage {
                provider_id: p.manifest.id,
                provider_name: p.manifest.name,
                status: SearchStatus::Pending,
                items: Vec::new(),
                next_page: None,
                truncated: false,
                error: None,
            })
            .collect();
        if providers.is_empty() {
            return Ok(empty());
        }

        let owner = self.clone();
        let active = alive.clone();
        let epoch = self.artist_source_epoch();
        let lease: InternetLease = lease;
        let authority: artist_work::Current = Arc::new(move || {
            active.load(Ordering::Acquire)
                && owner.artist_source_epoch_current(epoch)
                && lease.check().is_ok()
        });
        let deadline = Instant::now() + SEARCH_BUDGET;
        let auth = authority.clone();
        let current: artist_work::Current = Arc::new(move || auth() && Instant::now() < deadline);
        let jobs: Vec<_> = providers.iter().map(|p| p.provider_id.clone()).collect();
        let state = Arc::new(Mutex::new(FederatedSearchSnapshot {
            providers,
            done: false,
        }));
        let runtime = plugin_runtime()?;
        for (index, provider) in jobs.into_iter().enumerate() {
            let query = query.trim().to_string();
            let kind = kind.to_string();
            let current = current.clone();
            let authority = authority.clone();
            let state = state.clone();
            let owner = self.clone();
            runtime.spawn(async move {
                let permit =
                    artist_work::while_current(&current, permit_pool().clone().acquire_owned())
                        .await;
                let result = if let Ok(Ok(permit)) = permit {
                    let work_current = current.clone();
                    tokio::task::spawn_blocking(move || {
                        let _permit = permit;
                        if !work_current() {
                            return None;
                        }
                        artist_work::scope(work_current.clone(), || {
                            owner.search(&provider, &query, &kind, page).ok()
                        })
                        .filter(|_| work_current())
                    })
                    .await
                    .ok()
                    .flatten()
                } else {
                    None
                };
                if authority() {
                    finish_page(&state, index, result, page);
                } else {
                    invalidate(&state);
                }
            });
        }
        // Mark waiting/running providers done at the overall deadline even if a legacy
        // synchronous provider ignores transport cancellation. Its slot stays held
        // until actual exit, and any late publication is rejected by status.
        let timer_state = state.clone();
        let timer_auth = authority.clone();
        runtime.spawn(async move {
            tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)).await;
            if !timer_auth() {
                invalidate(&timer_state);
                return;
            }
            let count = timer_state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .providers
                .len();
            for index in 0..count {
                finish_page(&timer_state, index, None, page);
            }
        });
        Ok(FederatedSearch {
            state,
            alive,
            authority: Some(authority),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_search_preserves_play_count_sort_and_exact_ids() {
        let snapshot = LibrarySnapshot {
            tracks: vec![
                Track {
                    id: 3,
                    title: "fixture".into(),
                    play_count: 2,
                    ..Default::default()
                },
                Track {
                    id: 7,
                    title: "FIXTURE".into(),
                    play_count: 5,
                    ..Default::default()
                },
                Track {
                    id: 8,
                    title: "different".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let result = search_local_snapshot(snapshot, "fixture");
        assert_eq!(
            result.tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![7, 3]
        );
    }

    #[test]
    fn provider_filter_has_no_hardcoded_provider() {
        assert!(provider_matches("all", "test"));
        assert!(provider_matches("plugin:test", "test"));
        assert!(!provider_matches("plugin:test", "Test"));
        assert!(!provider_matches("songs", "test"));
    }

    #[test]
    fn cancelled_request_cannot_publish_late_result() {
        let state = Arc::new(Mutex::new(FederatedSearchSnapshot {
            providers: vec![ProviderSearchPage {
                provider_id: "test".into(),
                provider_name: "fixture".into(),
                status: SearchStatus::Pending,
                items: vec![],
                next_page: None,
                truncated: false,
                error: None,
            }],
            done: false,
        }));
        invalidate(&state);
        finish_page(
            &state,
            0,
            Some(super::super::PluginSearchResult::default()),
            0,
        );
        assert_eq!(
            state.lock().unwrap().providers[0].status,
            SearchStatus::Cancelled
        );
        assert!(state.lock().unwrap().done);
    }
}
