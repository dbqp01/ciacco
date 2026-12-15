.pragma library

// Text only. This is NOT the agent API, a settings import or a plugin manifest.
// No file/URL handling, eval, permissions, downloads or credentials. A proposal
// can opt *into* reduced motion, never remove an accessibility preference.
var limit = 1024;
var example = '{"version":1,"theme":"dark","bloomStyle":"lava","bloomIntensity":"subtle"}';
var choices = Object.freeze({
    theme: ["dark", "light", "system"],
    followAlbumCoverColor: [true, false],
    bloomStyle: ["bokeh", "lava", "rorschach"],
    bloomIntensity: ["off", "subtle", "intense"],
    reducedMotion: [true],
    liteMode: [true]
});

function review(text, current) {
    if (!text || !text.trim()) return { error: "empty" };
    if (text.length > limit) return { error: "size" };
    // Every accepted token is ASCII. Reject escapes and nested structures
    // before JSON.parse, including escaped duplicates of a permitted field.
    if (/\\|\[|\]/.test(text) || !/^\s*\{[^{}]*\}\s*$/.test(text))
        return { error: "format" };
    let doc;
    try { doc = JSON.parse(text); } catch (e) { return { error: "format" }; }
    const keys = Object.keys(doc);
    if ((text.match(/"[^"]*"\s*:/g) || []).length !== keys.length)
        return { error: "repeat" };
    if (doc.version !== 1) return { error: "version" };
    const fields = Object.keys(choices);
    const rows = [];
    for (const key of keys) {
        if (key === "version") continue;
        if (fields.indexOf(key) < 0) return { error: "field" };
        if (choices[key].indexOf(doc[key]) < 0) return { error: "value", key: key };
        rows.push({ key: key, before: current[key], after: doc[key] });
    }
    if (rows.length === 0) return { error: "empty" };
    return { rows: rows, changed: rows.some(row => row.before !== row.after) };
}

// Re-parse and compare the reviewed snapshot, then merge only approved fields
// into *current* settings. An intervening change to a reviewed field invalidates
// consent. Never write the user's pasted object to the settings store.
function merge(text, reviewed, current) {
    const state = review(text, current);
    if (!state.changed || !reviewed || JSON.stringify(state.rows) !== JSON.stringify(reviewed))
        return null;
    const next = Object.assign({}, current);
    for (const row of state.rows) next[row.key] = row.after;
    return next;
}
