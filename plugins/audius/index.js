// SPDX-License-Identifier: MIT
// Ciacco plugin API v1. Audio stays on Audius: no signed links, tokens or storage.
"use strict";

const TRACKS = "https://api.audius.co/v1/tracks/";
const PAGE_SIZE = 20;

// A session-only host maps exactly four native Error messages to fixed,
// localized copy. Free-form text and malformed responses stay generic.
function readData(path) {
  // Older API v1 hosts silently ignore unknown manifest fields. Require the
  // host's explicit session-storage guarantee before any provider request.
  if (ciacco.sessionOnly !== true) {
    throw new Error("Audius: actualiza Ciacco para usar fuentes de sesión temporal.");
  }
  let response;
  try {
    response = ciacco.http.fetch(TRACKS + path, {
      method: "GET",
      headers: { Accept: "application/json", "User-Agent": "Ciacco-Audius/1.0" }
    });
  } catch (_) {
    // The underlying HTTP error may contain the search query or a signed URL.
    throw new Error("temporarily_unavailable");
  }
  const status = response && response.status;
  if (status === 429) throw new Error("rate_limited");
  if (status === 401 || status === 403) throw new Error("restricted");
  if (status === 404 || status === 410) throw new Error("not_available");
  if (status === 408 || (status >= 500 && status <= 599)) throw new Error("temporarily_unavailable");
  if (!response || !response.ok || status !== 200) throw new Error();
  let payload;
  try {
    payload = JSON.parse(response.body);
  } catch (_) {
    throw new Error();
  }
  if (!payload || typeof payload.data !== "object" || payload.data === null) {
    throw new Error();
  }
  return payload.data;
}

function isId(value) {
  return typeof value === "string" && /^[A-Za-z0-9]{1,64}$/.test(value);
}

function isPublic(track) {
  // Positive, anonymous access is required. A preview does not count as a stream.
  return !!track && isId(track.id)
    && track.is_available === true && track.is_streamable === true
    && track.access && track.access.stream === true
    && track.is_stream_gated === false && track.stream_conditions == null
    && (track.allowed_api_keys == null
        || (Array.isArray(track.allowed_api_keys) && track.allowed_api_keys.length === 0))
    && track.is_unlisted === false && track.is_delete === false
    && track.is_scheduled_release === false && !track.is_private && !track.is_hidden
    && track.user && track.user.is_available === true
    && track.user.is_deactivated === false && !track.user.is_deleted;
}

function label(value) {
  if (typeof value !== "string" || value.length > 1024) return "";
  return value.replace(/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]+/g, " ").trim();
}

function toItem(track) {
  if (!isPublic(track)) return null;
  const title = label(track.title);
  const artist = label(track.user.name) || label(track.user.handle);
  if (!title || !artist) return null;
  // Boa keeps Math.round as f64; serde expects a JSON integer at this boundary.
  const ms = typeof track.duration === "number" ? Math.round(track.duration * 1000) : 0;
  return {
    kind: "track",
    remoteId: track.id,
    title,
    artists: [artist],
    album: label(track.album_backlink && track.album_backlink.playlist_name) || "Audius",
    durationMs: ms > 0 && ms <= 2147483647 ? (ms | 0) : 0,
    // The provider distributes images across third-party nodes. Do not give
    // those arbitrary hosts a client-side fetch or persist their URLs.
    artworkUrl: null
  };
}

globalThis.plugin = {
  search(query, kind, page) {
    if (kind && kind !== "track" && kind !== "all") return { items: [], nextPage: null };
    if (page == null) page = 0;
    if (!Number.isInteger(page) || page < 0 || page > 10000) {
      throw new Error();
    }
    const term = String(query || "").trim();
    if (term.length > 256) throw new Error();
    const path = term ? "search?query=" + encodeURIComponent(term) : "trending?time=week";
    const rows = readData(path + "&limit=" + PAGE_SIZE + "&offset=" + (page * PAGE_SIZE));
    if (!Array.isArray(rows)) throw new Error();

    const items = [];
    const seen = new Set();
    for (const row of rows.slice(0, PAGE_SIZE)) {
      const item = toItem(row);
      if (!item || seen.has(item.remoteId)) continue;
      seen.add(item.remoteId);
      items.push(item);
    }
    return { items, nextPage: rows.length >= PAGE_SIZE && page < 10000 ? ((page + 1) | 0) : null };
  },

  resolveStream(remoteId) {
    if (!isId(remoteId)) throw new Error();
    // A queue can outlive a search or a permission change. Recheck at play time.
    const track = readData(remoteId);
    if (track.id !== remoteId || track.is_delete || track.is_unlisted || track.is_private
        || track.is_hidden || track.is_scheduled_release) throw new Error("not_available");
    if (track.is_stream_gated === true || track.access?.stream === false) throw new Error("restricted");
    if (!toItem(track)) throw new Error("not_available");
    // Always use the official MP3 route. Never store or trust the signed
    // stream, preview or download URLs in the metadata response.
    return { url: TRACKS + remoteId + "/stream", headers: {}, mime: "audio/mpeg" };
  }
};
