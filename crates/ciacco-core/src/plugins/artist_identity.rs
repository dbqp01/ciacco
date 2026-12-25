//! Evidence for linking a local credit to one provider's opaque artist ID.
//! Search is discovery, never evidence. No writes, media lookup or download here.

use std::collections::{HashMap, HashSet};

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::{
    unified_artist::LocalArtistAnchor, PluginAlbumDetail, PluginArtistDetail, PluginCapability,
    PluginManager, PluginRuntimeKind, PluginSearchItem, PluginSearchResult,
};
use crate::contracts::{CoreError, CoreResult};

const MAX_NAMESAKES: usize = 6;
const MAX_SEARCH_PAGES: usize = 3;
const MAX_ALBUM_PROBES: usize = 4;
const MAX_FALLBACK_QUERIES: usize = 2;

/// Fold accents on Latin letters and presentational format chars for evidence
/// only. Preserve punctuation, credits, script and edition qualifiers. Never
/// use this key for a remote ID or a persisted local identity.
pub(super) fn evidence_key(value: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(value);
    let mut latin = false;
    let mut space = false;
    let mut out = String::new();
    for ch in decomposed.chars() {
        if matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
            || (latin && matches!(ch, '\u{0300}'..='\u{036f}'))
        {
            continue;
        }
        latin = ch.is_ascii_alphabetic();
        if ch.is_whitespace() {
            space = !out.is_empty();
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.extend(ch.to_lowercase());
        }
    }
    out
}

fn usable_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && id.len() <= 1024 && !id.chars().any(char::is_control)
}

fn credited(credits: &[String], key: &str) -> bool {
    credits.iter().any(|credit| evidence_key(credit) == key)
}

fn owns_release(credits: &[String], key: &str) -> bool {
    credits
        .first()
        .is_some_and(|lead| evidence_key(lead) == key)
}

fn allows_release_owner(credits: &[String], key: &str) -> bool {
    credits.is_empty() || owns_release(credits, key)
}

enum Proof {
    Verified(&'static str, usize),
    NoMatch,
    Inconclusive,
    Deferred,
}

fn proof_score(reason: &str, count: usize) -> (u8, usize) {
    match reason {
        "exactMap" => (3, 1),
        "releases" => (2, count),
        "tracks" => (1, 1),
        _ => (0, 0),
    }
}

enum MatchOutcome {
    Verified(Box<PluginArtistDetail>, &'static str),
    NoMatch,
    Ambiguous,
    Deferred,
}

/// Hybrid opening never fetches unseen album catalogues as identity evidence.
/// Explicit refresh gets a single shared probe budget across all namesakes and
/// fallback searches; legacy resolution keeps its existing evidence behavior.
#[derive(Clone, Copy)]
pub(super) enum Corroboration {
    Full,
    CachedOnly,
    BoundedRefresh,
}

pub(super) enum ArtistResolution {
    Verified(Box<PluginArtistDetail>, &'static str),
    Unverified,
    Deferred,
}

fn check(allowed: &dyn Fn() -> bool) -> CoreResult<()> {
    allowed()
        .then_some(())
        .ok_or_else(|| CoreError::Conflict("Artist request expired".into()))
}

struct Evidence<'a> {
    mapped: HashSet<&'a str>,
    releases: HashMap<String, HashSet<String>>,
    songs: HashSet<String>,
}

impl<'a> Evidence<'a> {
    fn new(anchors: &'a [LocalArtistAnchor]) -> Self {
        let mut releases: HashMap<String, HashSet<String>> = HashMap::new();
        let mut mapped = HashSet::new();
        let mut songs = HashSet::new();
        for anchor in anchors.iter().filter(|a| a.track_id > 0) {
            if let Some(id) = anchor
                .mapped_remote_id
                .as_deref()
                .filter(|id| usable_id(id))
            {
                mapped.insert(id);
            }
            let album = evidence_key(&anchor.album);
            let song = evidence_key(&anchor.title);
            if !song.is_empty() {
                songs.insert(song.clone());
            }
            if anchor.owned && !album.is_empty() && !song.is_empty() {
                releases.entry(album).or_default().insert(song);
            }
        }
        Self {
            mapped,
            releases,
            songs,
        }
    }

    fn could_link(&self) -> bool {
        !self.mapped.is_empty() || !self.releases.is_empty() || !self.songs.is_empty()
    }

    fn proof(
        &self,
        name_key: &str,
        detail: &PluginArtistDetail,
        corroboration: Corroboration,
        mut fetch_album: impl FnMut(&str) -> CoreResult<Option<PluginAlbumDetail>>,
    ) -> CoreResult<Proof> {
        if detail
            .tracks
            .iter()
            .any(|t| self.mapped.contains(t.remote_id.as_str()) && credited(&t.artists, name_key))
        {
            return Ok(Proof::Verified("exactMap", 1));
        }
        let mut inconclusive = false;
        let mut proven_releases = HashSet::new();
        if !self.releases.is_empty() {
            let mut tested = HashSet::new();
            for album in &detail.albums {
                let key = evidence_key(&album.title);
                let Some(songs) = self.releases.get(&key) else {
                    continue;
                };
                if !usable_id(&album.remote_id)
                    || !allows_release_owner(&album.artists, name_key)
                    || proven_releases.contains(&key)
                    || !tested.insert(&album.remote_id)
                {
                    continue;
                }
                // An unexamined candidate is not a negative vote against a namesake.
                if matches!(corroboration, Corroboration::Full) && tested.len() > MAX_ALBUM_PROBES {
                    inconclusive = true;
                    break;
                }
                let Some(fetched) = fetch_album(&album.remote_id)? else {
                    // Missing cache / exhausted global budget is unknown,
                    // never a negative vote against this namesake or a reason
                    // to fall back to weaker track evidence.
                    return Ok(Proof::Deferred);
                };
                if fetched.album.remote_id != album.remote_id
                    || evidence_key(&fetched.album.title) != key
                    || !allows_release_owner(&fetched.album.artists, name_key)
                {
                    continue;
                }
                let fetched_owned = owns_release(&fetched.album.artists, name_key);
                if fetched.tracks.iter().any(|t| {
                    usable_id(&t.remote_id)
                        && (credited(&t.artists, name_key)
                            || (t.artists.is_empty() && fetched_owned))
                        && (t.album.is_empty() || evidence_key(&t.album) == key)
                        && songs.contains(&evidence_key(&t.title))
                }) {
                    proven_releases.insert(key);
                }
            }
        }
        if !proven_releases.is_empty() {
            return Ok(Proof::Verified("releases", proven_releases.len()));
        }
        if !self.songs.is_empty()
            && detail.tracks.iter().any(|t| {
                usable_id(&t.remote_id)
                    && (t.artists.is_empty() || credited(&t.artists, name_key))
                    && self.songs.contains(&evidence_key(&t.title))
            })
        {
            return Ok(Proof::Verified("tracks", 1));
        }
        if inconclusive {
            return Ok(Proof::Inconclusive);
        }
        Ok(Proof::NoMatch)
    }
}

fn candidate_ids(items: &[PluginSearchItem], key: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    items
        .iter()
        .filter_map(|item| match item {
            PluginSearchItem::Artist(artist)
                if usable_id(&artist.remote_id)
                    && evidence_key(&artist.name) == key
                    && seen.insert(&artist.remote_id) =>
            {
                Some(artist.remote_id.clone())
            }
            _ => None,
        })
        .take(MAX_NAMESAKES + 1)
        .collect()
}

// Collect up to MAX_NAMESAKES distinct matching IDs across a bounded number of
// forward pages. Keep candidates even when more pages remain so high-volume
// name searches are still checked against real release/track evidence.
fn discovery_pages(
    key: &str,
    mut page: PluginSearchResult,
    mut fetch: impl FnMut(u32) -> CoreResult<PluginSearchResult>,
) -> CoreResult<Option<Vec<String>>> {
    let mut ids = Vec::new();
    let mut current = 0;
    for visited in 1..=MAX_SEARCH_PAGES {
        for id in candidate_ids(&page.items, key) {
            if !ids.contains(&id) {
                ids.push(id);
                if ids.len() >= MAX_NAMESAKES {
                    return Ok(Some(ids));
                }
            }
        }
        match page.next_page {
            None => return Ok(Some(ids)),
            Some(next) if visited < MAX_SEARCH_PAGES && next > current => {
                current = next;
                page = fetch(next)?;
            }
            _ => break,
        }
    }
    Ok((!ids.is_empty()).then_some(ids))
}

fn fallback_titles(anchors: &[LocalArtistAnchor]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for owned_pass in [true, false] {
        for anchor in anchors
            .iter()
            .filter(|a| a.track_id > 0 && a.owned == owned_pass)
        {
            let title = anchor.title.trim();
            let key = evidence_key(title);
            if !key.is_empty() && seen.insert(key) {
                out.push(title.to_owned());
                if out.len() == MAX_FALLBACK_QUERIES {
                    return out;
                }
            }
        }
    }
    out
}

fn unique_proof(
    ids: &[String],
    name_key: &str,
    evidence: &Evidence,
    corroboration: Corroboration,
    mut artist: impl FnMut(&str) -> CoreResult<PluginArtistDetail>,
    mut album: impl FnMut(&str) -> CoreResult<Option<PluginAlbumDetail>>,
) -> CoreResult<MatchOutcome> {
    // Do not arbitrarily pick a subset when given more than MAX_NAMESAKES.
    if ids.len() > MAX_NAMESAKES {
        return Ok(MatchOutcome::Ambiguous);
    }
    let mut winner: Option<(PluginArtistDetail, &'static str)> = None;
    let mut best_score = (0u8, 0usize);
    let mut tied = false;
    let mut deferred = false;
    for id in ids {
        let detail = artist(id)?;
        if detail.artist.remote_id != *id || evidence_key(&detail.artist.name) != name_key {
            // The endpoint returned a different identity: neither a positive nor a reliable negative.
            return Ok(MatchOutcome::Ambiguous);
        }
        match evidence.proof(name_key, &detail, corroboration, &mut album)? {
            Proof::Verified(reason, count) => {
                let score = proof_score(reason, count);
                if score > best_score {
                    winner = Some((detail, reason));
                    best_score = score;
                    tied = false;
                } else if score == best_score {
                    tied = true;
                }
            }
            Proof::NoMatch => (),
            Proof::Inconclusive => return Ok(MatchOutcome::Ambiguous),
            Proof::Deferred => deferred = true,
        }
    }
    // An independently checked exact recording map outranks any release
    // probe, even when those lower-priority probes are deferred. If no exact
    // map won, missing release evidence must remain unknown, including ties
    // in weaker evidence that a deferred release could resolve.
    if deferred && best_score.0 < 3 {
        return Ok(MatchOutcome::Deferred);
    }
    if tied {
        return Ok(MatchOutcome::Ambiguous);
    }
    Ok(match winner {
        Some((detail, reason)) => MatchOutcome::Verified(Box::new(detail), reason),
        None => MatchOutcome::NoMatch,
    })
}

pub(super) fn resolve_verified(
    plugins: &PluginManager,
    provider: &str,
    name: &str,
    anchors: &[LocalArtistAnchor],
    allowed: &dyn Fn() -> bool,
    corroboration: Corroboration,
) -> CoreResult<ArtistResolution> {
    let key = evidence_key(name);
    let evidence = Evidence::new(anchors);
    if key.is_empty() || !evidence.could_link() {
        return Ok(ArtistResolution::Unverified);
    }
    check(allowed)?;
    let info = plugins.get_plugin(provider)?;
    if !info.enabled
        || !info
            .manifest
            .capabilities
            .contains(&PluginCapability::Search)
    {
        return Ok(ArtistResolution::Unverified);
    }
    let has_artist_tracks = info
        .manifest
        .capabilities
        .contains(&PluginCapability::ArtistTracks);
    let mut fetch_artist = |id: &str| {
        check(allowed)?;
        let mut detail = plugins.get_artist(provider, id)?;
        if detail.artist.remote_id == id
            && evidence_key(&detail.artist.name) == key
            && detail.tracks.is_empty()
            && (!evidence.mapped.is_empty() || !evidence.songs.is_empty())
            && has_artist_tracks
        {
            // Some adapters keep all tracks on a separate endpoint. Probe page
            // zero only when there is local mapping or song evidence.
            check(allowed)?;
            detail.tracks = plugins.get_artist_tracks(provider, id, 0)?.tracks;
        }
        Ok(detail)
    };
    let mut album_probes = 0;
    let mut fetch_album = |id: &str| {
        check(allowed)?;
        if matches!(corroboration, Corroboration::Full) {
            return plugins.get_album(provider, id).map(Some);
        }
        if let Some(cached) = plugins.cached_album_detail(provider, id)? {
            return Ok(Some((*cached).clone()));
        }
        if matches!(corroboration, Corroboration::CachedOnly) || album_probes >= MAX_ALBUM_PROBES {
            return Ok(None);
        }
        album_probes += 1;
        plugins.get_album(provider, id).map(Some)
    };
    let search = |query: &str, kind: &str, page: u32| {
        check(allowed)?;
        plugins.search(provider, query, kind, page)
    };
    let mut kind = "artist";
    let mut first = search(name, kind, 0);
    if first.as_ref().map_or(true, |r| {
        r.next_page.is_none() && candidate_ids(&r.items, &key).is_empty()
    }) && info.manifest.runtime == PluginRuntimeKind::Http
        && info.manifest.capabilities.contains(&PluginCapability::Home)
    {
        kind = "all";
        first = search(name, kind, 0);
    }
    let mut tried = HashSet::new();
    if let Some(ids) = discovery_pages(&key, first?, |page| search(name, kind, page))? {
        for id in &ids {
            tried.insert(id.clone());
        }
        match unique_proof(
            &ids,
            &key,
            &evidence,
            corroboration,
            &mut fetch_artist,
            &mut fetch_album,
        )? {
            MatchOutcome::Verified(detail, reason) => {
                check(allowed)?;
                return Ok(ArtistResolution::Verified(detail, reason));
            }
            MatchOutcome::Ambiguous => {
                check(allowed)?;
                return Ok(ArtistResolution::Unverified);
            }
            MatchOutcome::Deferred => {
                check(allowed)?;
                return Ok(ArtistResolution::Deferred);
            }
            MatchOutcome::NoMatch => (),
        }
    }
    for title in fallback_titles(anchors) {
        let query = format!("{} {title}", name.trim());
        let page = search(&query, "all", 0)?;
        let fallback_ids: Vec<String> = candidate_ids(&page.items, &key)
            .into_iter()
            .filter(|id| tried.insert(id.clone()))
            .take(MAX_NAMESAKES)
            .collect();
        if fallback_ids.is_empty() {
            continue;
        }
        match unique_proof(
            &fallback_ids,
            &key,
            &evidence,
            corroboration,
            &mut fetch_artist,
            &mut fetch_album,
        )? {
            MatchOutcome::Verified(detail, reason) => {
                check(allowed)?;
                return Ok(ArtistResolution::Verified(detail, reason));
            }
            MatchOutcome::Ambiguous => {
                check(allowed)?;
                return Ok(ArtistResolution::Unverified);
            }
            MatchOutcome::Deferred => {
                check(allowed)?;
                return Ok(ArtistResolution::Deferred);
            }
            MatchOutcome::NoMatch => (),
        }
    }
    check(allowed)?;
    Ok(ArtistResolution::Unverified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{PluginAlbum, PluginArtist, PluginTrack};

    const CREDIT: &str = "Mélodie";
    const TRACK: &str = "Opening";

    fn anchor(album: &str) -> LocalArtistAnchor {
        LocalArtistAnchor {
            track_id: 1,
            title: TRACK.into(),
            album: album.into(),
            owned: true,
            mapped_remote_id: None,
        }
    }
    fn song(id: &str, title: &str) -> PluginTrack {
        PluginTrack {
            remote_id: id.into(),
            title: title.into(),
            artists: vec![CREDIT.into()],
            ..Default::default()
        }
    }
    fn release(id: &str, title: &str) -> PluginAlbum {
        PluginAlbum {
            remote_id: id.into(),
            title: title.into(),
            artists: vec![CREDIT.into()],
            ..Default::default()
        }
    }
    fn artist(id: &str) -> PluginArtistDetail {
        PluginArtistDetail {
            artist: PluginArtist {
                remote_id: id.into(),
                name: CREDIT.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    fn run_candidates(
        anchors: &[LocalArtistAnchor],
        artists: &[PluginArtistDetail],
        albums: &[PluginAlbumDetail],
    ) -> Option<(String, &'static str)> {
        let ids: Vec<_> = artists.iter().map(|d| d.artist.remote_id.clone()).collect();
        match unique_proof(
            &ids,
            &evidence_key(CREDIT),
            &Evidence::new(anchors),
            Corroboration::Full,
            |id| {
                Ok(artists
                    .iter()
                    .find(|d| d.artist.remote_id == id)
                    .unwrap()
                    .clone())
            },
            |id| {
                // Route by the requested endpoint, not by its response body:
                // malformed responses must reach (and fail) the identity check.
                let index = artists
                    .iter()
                    .flat_map(|a| &a.albums)
                    .position(|a| a.remote_id == id)
                    .expect("expected album endpoint");
                Ok(Some(albums[index].clone()))
            },
        )
        .unwrap()
        {
            MatchOutcome::Verified(d, why) => Some((d.artist.remote_id, why)),
            MatchOutcome::NoMatch | MatchOutcome::Ambiguous | MatchOutcome::Deferred => None,
        }
    }

    #[test]
    fn exact_map_requires_identical_id_and_track_credit_not_metadata_volume() {
        let anchors = [LocalArtistAnchor {
            mapped_remote_id: Some("Ab".into()),
            ..anchor("Release")
        }];
        let mut first = artist("Same");
        first.tracks = vec![song("ab", TRACK); 50];
        let mut uncredited = song("Ab", TRACK);
        uncredited.artists = vec!["Different singer".into()];
        first.tracks.push(uncredited);
        let mut second = artist("same");
        second.tracks.push(song("Ab", TRACK));
        assert_eq!(
            run_candidates(&anchors, &[first, second.clone()], &[]),
            Some(("same".into(), "exactMap"))
        );
        let mut homonym = second.clone();
        homonym.artist.remote_id = "Same".into();
        assert_eq!(run_candidates(&anchors, &[second, homonym], &[]), None);
    }

    #[test]
    fn cached_only_missing_release_never_weakens_identity_even_with_track_match() {
        let anchors = [anchor("Release")];
        let mut uncertain = artist("a");
        uncertain.albums = vec![release("release-a", "Release")];
        uncertain.tracks = vec![song("vague-track", TRACK)];
        let mut known = artist("b");
        known.tracks = vec![song("exact", TRACK)];
        let ids = vec!["a".into(), "b".into()];
        let candidates = |anchors: &[LocalArtistAnchor]| {
            unique_proof(
                &ids,
                &evidence_key(CREDIT),
                &Evidence::new(anchors),
                Corroboration::CachedOnly,
                |id| {
                    Ok(if id == "a" {
                        uncertain.clone()
                    } else {
                        known.clone()
                    })
                },
                |_| Ok(None),
            )
            .unwrap()
        };
        assert!(matches!(candidates(&anchors), MatchOutcome::Deferred));
        let mapped = [LocalArtistAnchor {
            mapped_remote_id: Some("exact".into()),
            ..anchor("Release")
        }];
        match candidates(&mapped) {
            MatchOutcome::Verified(detail, "exactMap") => assert_eq!(detail.artist.remote_id, "b"),
            _ => panic!("a unique checked exact recording outranks unknown release evidence"),
        }
    }

    #[test]
    fn single_release_accepts_empty_summary_artists_and_rejects_wrong_owner_or_song() {
        let anchors = vec![anchor("Étude\u{2060} one")];
        let mut d = artist("id");
        let mut summary = release("1", "Etude one");
        summary.artists.clear();
        d.albums = vec![summary];
        let mut detail = PluginAlbumDetail {
            album: release("1", "Etude one"),
            tracks: vec![song("track", TRACK)],
            ..Default::default()
        };
        let resolve =
            |a: &[PluginAlbumDetail]| run_candidates(&anchors, std::slice::from_ref(&d), a);
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            Some(("id".into(), "releases"))
        );
        detail.tracks[0].artists.clear();
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            Some(("id".into(), "releases")),
            "empty track artists inherit owned album lead"
        );
        detail.album.artists.clear();
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            None,
            "missing album owner and missing track credit cannot verify"
        );
        detail.tracks[0] = song("track", TRACK);
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            Some(("id".into(), "releases")),
            "credited track verifies even when album artists are omitted"
        );
        detail.tracks[0].title = "Opening (Remix)".into();
        assert_eq!(resolve(std::slice::from_ref(&detail)), None);
        detail.tracks[0] = song("track", TRACK);
        detail.tracks[0].artists = vec!["Other".into()];
        assert_eq!(resolve(std::slice::from_ref(&detail)), None);
        detail.tracks[0] = song("track", TRACK);
        detail.album.artists = vec!["Lead artist".into(), CREDIT.into()];
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            None,
            "a guest album is not an owned release"
        );
        detail.album.artists = vec![CREDIT.into()];
        detail.album.remote_id = "wrong-id".into();
        assert_eq!(
            resolve(std::slice::from_ref(&detail)),
            None,
            "wrong album endpoint"
        );
        assert_ne!(evidence_key("Live!"), evidence_key("Live"));
        assert_eq!(evidence_key("Mérida"), evidence_key("Merida"));
    }

    #[test]
    fn detail_tracks_match_single_songs_and_reject_ambiguous_homonyms() {
        let anchors = [anchor("Single EP")];
        let mut first = artist("a");
        first.tracks = vec![song("t1", "Opening")];
        assert_eq!(
            run_candidates(&anchors, std::slice::from_ref(&first), &[]),
            Some(("a".into(), "tracks"))
        );
        let mut empty_artists = artist("a");
        let mut t = song("t1", "Opening");
        t.artists.clear();
        empty_artists.tracks = vec![t];
        assert_eq!(
            run_candidates(&anchors, &[empty_artists], &[]),
            Some(("a".into(), "tracks"))
        );
        let mut wrong_artist = artist("a");
        let mut t = song("t1", "Opening");
        t.artists = vec!["Other".into()];
        wrong_artist.tracks = vec![t];
        assert_eq!(run_candidates(&anchors, &[wrong_artist], &[]), None);

        let mut second = artist("b");
        second.tracks = vec![song("t2", "Opening")];
        assert_eq!(
            run_candidates(&anchors, &[first, second], &[]),
            None,
            "two verified homonyms stay ambiguous"
        );
    }

    #[test]
    fn more_corroborated_releases_beat_single_release_homonym_while_ties_stay_ambiguous() {
        let anchors = vec![anchor("Album One"), anchor("Album Two")];
        let mut full = artist("full");
        full.albums = vec![release("a1", "Album One"), release("a2", "Album Two")];
        let mut partial = artist("partial");
        partial.albums = vec![release("b1", "Album One")];
        let albums = vec![
            PluginAlbumDetail {
                album: release("a1", "Album One"),
                tracks: vec![song("t1", TRACK)],
                ..Default::default()
            },
            PluginAlbumDetail {
                album: release("a2", "Album Two"),
                tracks: vec![song("t2", TRACK)],
                ..Default::default()
            },
            PluginAlbumDetail {
                album: release("b1", "Album One"),
                tracks: vec![song("t3", TRACK)],
                ..Default::default()
            },
        ];
        assert_eq!(
            run_candidates(&anchors, &[full, partial.clone()], &albums),
            Some(("full".into(), "releases"))
        );
        let mut tied = artist("tied");
        tied.albums = vec![release("c1", "Album One")];
        let tied_albums = vec![
            albums[2].clone(),
            PluginAlbumDetail {
                album: release("c1", "Album One"),
                tracks: vec![song("t4", TRACK)],
                ..Default::default()
            },
        ];
        assert_eq!(
            run_candidates(&anchors, &[partial, tied], &tied_albums),
            None,
            "equal release evidence stays ambiguous"
        );
    }

    #[test]
    fn incomplete_competitor_or_namesake_cap_never_picks_first() {
        let anchors = [LocalArtistAnchor {
            mapped_remote_id: Some("Track".into()),
            ..anchor("Release")
        }];
        let mut matched = artist("A");
        matched.tracks.push(song("Track", TRACK));
        let try_ids = |ids: &[String]| {
            unique_proof(
                ids,
                &evidence_key(CREDIT),
                &Evidence::new(&anchors),
                Corroboration::Full,
                |id| {
                    if id == "A" {
                        Ok(matched.clone())
                    } else {
                        Err(CoreError::Conflict("provider offline".into()))
                    }
                },
                |_| unreachable!(),
            )
        };
        assert!(
            try_ids(&["A".into(), "B".into()]).is_err(),
            "second artist failed; don't claim unique"
        );
        let over_cap: Vec<String> = (0..=MAX_NAMESAKES).map(|i| format!("id-{i}")).collect();
        assert!(matches!(
            try_ids(&over_cap).unwrap(),
            MatchOutcome::Ambiguous
        ));
    }

    #[test]
    fn discovery_keeps_bounded_candidates_even_when_more_pages_remain() {
        let page = |ids: &[&str], next_page| PluginSearchResult {
            items: ids
                .iter()
                .map(|id| PluginSearchItem::Artist(artist(id).artist))
                .collect(),
            next_page,
        };
        let found = discovery_pages("melodie", page(&["A"], Some(7)), |next| {
            assert_eq!(next, 7);
            Ok(page(&["A", "B"], None))
        })
        .unwrap();
        assert_eq!(found, Some(vec!["A".into(), "B".into()]));

        let mut reads = 1;
        let bounded = discovery_pages("melodie", page(&["A"], Some(1)), |next| {
            reads += 1;
            Ok(page(&["A"], Some(next + 1)))
        })
        .unwrap();
        assert_eq!(bounded, Some(vec!["A".into()]));
        assert_eq!(reads, MAX_SEARCH_PAGES);

        assert_eq!(
            discovery_pages("melodie", page(&["A"], Some(0)), |_| unreachable!()).unwrap(),
            Some(vec!["A".into()]),
            "stalled cursor keeps already-discovered candidates without looping"
        );
        assert!(
            discovery_pages("melodie", page(&[], Some(0)), |_| unreachable!())
                .unwrap()
                .is_none()
        );
        let many: Vec<String> = (0..MAX_NAMESAKES + 3).map(|i| format!("n{i}")).collect();
        let many_refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let capped = discovery_pages("melodie", page(&many_refs, Some(2)), |_| unreachable!())
            .unwrap()
            .unwrap();
        assert_eq!(capped.len(), MAX_NAMESAKES);
    }

    #[test]
    fn fallback_titles_prefer_owned_and_deduplicate() {
        let guest = LocalArtistAnchor {
            track_id: 1,
            title: "Collab".into(),
            album: "Other".into(),
            owned: false,
            mapped_remote_id: None,
        };
        let owned = LocalArtistAnchor {
            track_id: 2,
            title: "Cénit".into(),
            album: "Cénit".into(),
            owned: true,
            mapped_remote_id: None,
        };
        let dup = LocalArtistAnchor {
            track_id: 3,
            title: "Cenit".into(),
            album: "Cénit".into(),
            owned: true,
            mapped_remote_id: None,
        };
        let guest2 = LocalArtistAnchor {
            track_id: 4,
            title: "Second Guest".into(),
            album: "Other".into(),
            owned: false,
            mapped_remote_id: None,
        };
        assert_eq!(
            fallback_titles(&[guest, owned, dup, guest2]),
            vec!["Cénit", "Collab"]
        );
    }

    #[test]
    fn search_discovery_keeps_opaque_ids_and_cannot_establish_a_link() {
        let items: Vec<_> = ["x", "X", "x", " X "]
            .iter()
            .map(|id| PluginSearchItem::Artist(artist(id).artist))
            .collect();
        assert_eq!(candidate_ids(&items, "melodie"), vec!["x", "X"]);
        assert!(Evidence::new(&[anchor("Only one")]).could_link());
        let anchors = [LocalArtistAnchor {
            track_id: 0,
            mapped_remote_id: Some("id".into()),
            ..anchor("Deleted")
        }];
        assert!(
            !Evidence::new(&anchors).could_link(),
            "a reference alone is not a local copy"
        );
        assert!(check(&|| false).is_err());
    }
}
