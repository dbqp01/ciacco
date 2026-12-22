//! Evidence for linking a local credit to one provider's opaque artist ID.
//! Search is discovery, never evidence. No writes, media lookup or download here.

use std::collections::{HashMap, HashSet};

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::{
    unified_artist::LocalArtistAnchor, PluginAlbumDetail, PluginArtistDetail, PluginCapability,
    PluginManager, PluginRuntimeKind, PluginSearchItem, PluginSearchResult,
};
use crate::contracts::{CoreError, CoreResult};

const MAX_NAMESAKES: usize = 2;
const MAX_SEARCH_PAGES: usize = 3;
const MAX_ALBUM_PROBES: usize = 4;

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

enum Proof {
    Verified(&'static str),
    NoMatch,
    Inconclusive,
}

fn check(allowed: &dyn Fn() -> bool) -> CoreResult<()> {
    allowed()
        .then_some(())
        .ok_or_else(|| CoreError::Conflict("Artist request expired".into()))
}

struct Evidence<'a> {
    mapped: HashSet<&'a str>,
    releases: HashMap<String, HashSet<String>>,
}

impl<'a> Evidence<'a> {
    fn new(anchors: &'a [LocalArtistAnchor]) -> Self {
        let mut releases: HashMap<String, HashSet<String>> = HashMap::new();
        let mut mapped = HashSet::new();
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
            if anchor.owned && !album.is_empty() && !song.is_empty() {
                releases.entry(album).or_default().insert(song);
            }
        }
        Self { mapped, releases }
    }

    fn could_link(&self) -> bool {
        !self.mapped.is_empty() || self.releases.len() >= 2
    }

    fn proof(
        &self,
        name_key: &str,
        detail: &PluginArtistDetail,
        mut fetch_album: impl FnMut(&str) -> CoreResult<PluginAlbumDetail>,
    ) -> CoreResult<Proof> {
        if detail
            .tracks
            .iter()
            .any(|t| self.mapped.contains(t.remote_id.as_str()) && credited(&t.artists, name_key))
        {
            return Ok(Proof::Verified("exactMap"));
        }
        if self.releases.len() < 2 {
            return Ok(Proof::NoMatch);
        }
        let mut tested = HashSet::new();
        let mut proven_releases = HashSet::new();
        for album in &detail.albums {
            let key = evidence_key(&album.title);
            let Some(songs) = self.releases.get(&key) else {
                continue;
            };
            if !usable_id(&album.remote_id)
                || !owns_release(&album.artists, name_key)
                || proven_releases.contains(&key)
                || !tested.insert(&album.remote_id)
            {
                continue;
            }
            // An unexamined candidate is not a negative vote against a namesake.
            if tested.len() > MAX_ALBUM_PROBES {
                return Ok(Proof::Inconclusive);
            }
            let fetched = fetch_album(&album.remote_id)?;
            if fetched.album.remote_id != album.remote_id
                || evidence_key(&fetched.album.title) != key
                || !owns_release(&fetched.album.artists, name_key)
            {
                continue;
            }
            if fetched.tracks.iter().any(|t| {
                usable_id(&t.remote_id)
                    && credited(&t.artists, name_key)
                    && (t.album.is_empty() || evidence_key(&t.album) == key)
                    && songs.contains(&evidence_key(&t.title))
            }) {
                proven_releases.insert(key);
                if proven_releases.len() == 2 {
                    return Ok(Proof::Verified("releases"));
                }
            }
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

// A shortlist with an unseen continuation is not a complete set of namesakes.
// Follow a bounded number of forward pages; a loop or remaining pages are unknown,
// not a negative vote against an artist that we did not examine.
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
                if ids.len() > MAX_NAMESAKES {
                    return Ok(None);
                }
            }
        }
        match page.next_page {
            None => return Ok(Some(ids)),
            Some(next) if visited < MAX_SEARCH_PAGES && next > current => {
                current = next;
                page = fetch(next)?;
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

fn unique_proof(
    ids: &[String],
    name_key: &str,
    evidence: &Evidence,
    mut artist: impl FnMut(&str) -> CoreResult<PluginArtistDetail>,
    mut album: impl FnMut(&str) -> CoreResult<PluginAlbumDetail>,
) -> CoreResult<Option<(PluginArtistDetail, &'static str)>> {
    // Do not arbitrarily pick the first two of three homonyms.
    if ids.len() > MAX_NAMESAKES {
        return Ok(None);
    }
    let mut winner = None;
    for id in ids {
        let detail = artist(id)?;
        if detail.artist.remote_id != *id || evidence_key(&detail.artist.name) != name_key {
            // The endpoint returned a different identity: neither a positive nor a reliable negative.
            return Ok(None);
        }
        match evidence.proof(name_key, &detail, &mut album)? {
            Proof::Verified(reason) if winner.is_none() => winner = Some((detail, reason)),
            Proof::NoMatch => (),
            Proof::Verified(_) | Proof::Inconclusive => return Ok(None),
        }
    }
    Ok(winner)
}

pub(super) fn resolve_verified(
    plugins: &PluginManager,
    provider: &str,
    name: &str,
    anchors: &[LocalArtistAnchor],
    allowed: &dyn Fn() -> bool,
) -> CoreResult<Option<(PluginArtistDetail, &'static str)>> {
    let key = evidence_key(name);
    let evidence = Evidence::new(anchors);
    if key.is_empty() || !evidence.could_link() {
        return Ok(None);
    }
    check(allowed)?;
    let info = plugins.get_plugin(provider)?;
    if !info.enabled
        || !info
            .manifest
            .capabilities
            .contains(&PluginCapability::Search)
    {
        return Ok(None);
    }
    let search = |kind: &str, page: u32| {
        check(allowed)?;
        plugins.search(provider, name, kind, page)
    };
    let mut kind = "artist";
    let mut first = search(kind, 0);
    if first.as_ref().map_or(true, |r| {
        r.next_page.is_none() && candidate_ids(&r.items, &key).is_empty()
    }) && info.manifest.runtime == PluginRuntimeKind::Http
        && info.manifest.capabilities.contains(&PluginCapability::Home)
    {
        kind = "all";
        first = search(kind, 0);
    }
    let Some(ids) = discovery_pages(&key, first?, |page| search(kind, page))? else {
        return Ok(None);
    };
    let winner = unique_proof(
        &ids,
        &key,
        &evidence,
        |id| {
            check(allowed)?;
            let mut detail = plugins.get_artist(provider, id)?;
            if detail.artist.remote_id == id
                && evidence_key(&detail.artist.name) == key
                && detail.tracks.is_empty()
                && !evidence.mapped.is_empty()
                && info
                    .manifest
                    .capabilities
                    .contains(&PluginCapability::ArtistTracks)
            {
                // Some adapters keep all tracks on a separate endpoint. Probe
                // page zero only for an actual local mapping, never exhaust pages.
                check(allowed)?;
                detail.tracks = plugins.get_artist_tracks(provider, id, 0)?.tracks;
            }
            Ok(detail)
        },
        |id| {
            check(allowed)?;
            plugins.get_album(provider, id)
        },
    )?;
    check(allowed)?;
    Ok(winner)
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
        unique_proof(
            &ids,
            &evidence_key(CREDIT),
            &Evidence::new(anchors),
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
                Ok(albums[index].clone())
            },
        )
        .unwrap()
        .map(|(d, why)| (d.artist.remote_id, why))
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
    fn releases_need_two_distinct_owned_title_song_credit_pairs_in_album_endpoints() {
        let mut anchors = vec![
            anchor("Étude\u{2060} one"),
            anchor("Live!"),
            anchor("Guest"),
        ];
        anchors[2].owned = false;
        let mut d = artist("id");
        d.albums = vec![
            release("1", "Etude one"),
            release("1a", "Étude one"),
            release("2", "Live!"),
            release("3", "Guest"),
        ];
        d.tracks = vec![song("track", TRACK); 42];
        let mut albums: Vec<_> = d
            .albums
            .iter()
            .map(|album| PluginAlbumDetail {
                album: album.clone(),
                tracks: vec![song("track", TRACK)],
                ..Default::default()
            })
            .collect();
        let resolve =
            |a: &[PluginAlbumDetail]| run_candidates(&anchors, std::slice::from_ref(&d), a);
        assert_eq!(resolve(&albums), Some(("id".into(), "releases")));
        albums[2].tracks[0].title = "Opening (Remix)".into();
        assert_eq!(
            resolve(&albums),
            None,
            "duplicate edition/guest/song from artist preview do not corroborate"
        );
        albums[2].tracks[0] = song("track", TRACK);
        albums[2].tracks[0].artists = vec!["Other".into()];
        assert_eq!(resolve(&albums), None);
        albums[2].tracks[0] = song("track", TRACK);
        albums[2].album.artists = vec!["Lead artist".into(), CREDIT.into()];
        assert_eq!(
            resolve(&albums),
            None,
            "a guest album is not an owned release"
        );
        albums[2].album.artists = vec![CREDIT.into()];
        albums[2].album.remote_id = "wrong-id".into();
        assert_eq!(resolve(&albums), None, "wrong album endpoint");
        assert_ne!(evidence_key("Live!"), evidence_key("Live"));
    }

    #[test]
    fn incomplete_competitor_or_three_namesakes_never_picks_first() {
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
        assert!(try_ids(&["A".into(), "B".into(), "C".into()])
            .unwrap()
            .is_none());
    }

    #[test]
    fn discovery_requires_complete_bounded_pages_and_deduplicates_exact_ids() {
        let page = |id: &str, next_page| PluginSearchResult {
            items: vec![PluginSearchItem::Artist(artist(id).artist)],
            next_page,
        };
        let found = discovery_pages("melodie", page("A", Some(7)), |next| {
            assert_eq!(next, 7);
            Ok(page("A", None))
        })
        .unwrap();
        assert_eq!(found, Some(vec!["A".into()]));
        let mut reads = 1;
        assert!(discovery_pages("melodie", page("A", Some(1)), |next| {
            reads += 1;
            Ok(page("A", Some(next + 1)))
        })
        .unwrap()
        .is_none());
        assert_eq!(reads, MAX_SEARCH_PAGES);
        assert!(
            discovery_pages("melodie", page("A", Some(0)), |_| unreachable!())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn search_discovery_keeps_opaque_ids_and_cannot_establish_a_link() {
        let items: Vec<_> = ["x", "X", "x", " X "]
            .iter()
            .map(|id| PluginSearchItem::Artist(artist(id).artist))
            .collect();
        assert_eq!(candidate_ids(&items, "melodie"), vec!["x", "X"]);
        assert!(!Evidence::new(&[anchor("Only one")]).could_link());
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
