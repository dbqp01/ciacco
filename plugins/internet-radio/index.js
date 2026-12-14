// Clean MIT reference plugin for Ciacco: Internet Radio + custom station presets.

const BUILTIN_STATIONS = [
  {
    remoteId: "somafm-groovesalad",
    title: "SomaFM: Groove Salad",
    artists: ["SomaFM"],
    album: "Ambient / Downtempo Radio",
    url: "https://ice1.somafm.com/groovesalad-128-mp3",
    mime: "audio/mpeg",
    bitrate: 128
  },
  {
    remoteId: "radioparadise-main",
    title: "Radio Paradise (Main Mix)",
    artists: ["Radio Paradise"],
    album: "Eclectic Listener-Supported Radio",
    url: "https://stream.radioparadise.com/aac-128",
    mime: "audio/aac",
    bitrate: 128
  },
  {
    remoteId: "nightride-fm",
    title: "Nightride FM (Synthwave)",
    artists: ["Nightride FM"],
    album: "Synthwave / Outrun Radio",
    url: "https://stream.nightride.fm/nightride.mp3",
    mime: "audio/mpeg",
    bitrate: 192
  }
];

function customStations() {
  const raw = ciacco.config.get("stations");
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw
    .filter((s) => s && typeof s.remoteId === "string" && typeof s.url === "string")
    .map((s) => ({
      remoteId: s.remoteId,
      title: String(s.title || s.remoteId),
      artists: Array.isArray(s.artists) ? s.artists.map(String) : ["Custom Radio"],
      album: String(s.album || "Custom Station"),
      url: String(s.url),
      mime: s.mime ? String(s.mime) : "audio/mpeg",
      bitrate: typeof s.bitrate === "number" ? s.bitrate : 128
    }));
}

function allPresetStations() {
  return customStations().concat(BUILTIN_STATIONS);
}

function cacheStation(station) {
  ciacco.storage.set("station:" + station.remoteId, {
    url: station.url,
    mime: station.mime || null,
    bitrate: station.bitrate || null
  });
}

function toSearchItem(station) {
  return {
    kind: "track",
    remoteId: station.remoteId,
    title: station.title,
    artists: station.artists,
    album: station.album,
    durationMs: 0,
    artworkUrl: station.artworkUrl || null
  };
}

globalThis.plugin = {
  search(query, _kind, _page) {
    const q = String(query || "").trim().toLowerCase();
    const presets = allPresetStations();
    const matched = presets.filter((s) => {
      if (!q) return true;
      return (
        s.title.toLowerCase().includes(q) ||
        s.album.toLowerCase().includes(q) ||
        s.artists.some((a) => a.toLowerCase().includes(q))
      );
    });

    if (matched.length > 0 || !q) {
      return { items: matched.map(toSearchItem), nextPage: null };
    }

    try {
      const apiUrl =
        "https://de1.api.radio-browser.info/json/stations/search?name=" +
        encodeURIComponent(q) +
        "&limit=10&hidebroken=true";
      const resp = ciacco.http.fetch(apiUrl, {
        headers: { "User-Agent": "Ciacco/5.0" }
      });
      if (resp && resp.ok && resp.body) {
        const rows = JSON.parse(resp.body);
        if (Array.isArray(rows)) {
          const items = rows
            .filter((r) => r && r.stationuuid && (r.url_resolved || r.url))
            .map((r) => {
              const station = {
                remoteId: String(r.stationuuid),
                title: String(r.name || "Radio Station").trim(),
                artists: [String(r.country || "Internet Radio")],
                album: String(r.tags || "Live Radio"),
                url: String(r.url_resolved || r.url),
                mime: null,
                bitrate: typeof r.bitrate === "number" && r.bitrate > 0 ? r.bitrate : null,
                artworkUrl: r.favicon ? String(r.favicon) : null
              };
              cacheStation(station);
              return toSearchItem(station);
            });
          return { items, nextPage: null };
        }
      }
    } catch (err) {
      ciacco.log("warn", "Radio Browser search unavailable: " + err);
    }

    return { items: [], nextPage: null };
  },

  resolveStream(remoteId, _quality) {
    const id = String(remoteId || "").trim();
    const preset = allPresetStations().find((s) => s.remoteId === id);
    if (preset) {
      return {
        url: preset.url,
        headers: {},
        mime: preset.mime,
        bitrate: preset.bitrate
      };
    }

    const cached = ciacco.storage.get("station:" + id);
    if (cached && cached.url) {
      return {
        url: cached.url,
        headers: {},
        mime: cached.mime || null,
        bitrate: cached.bitrate || null
      };
    }

    throw new Error("Station not found: " + id);
  }
};
