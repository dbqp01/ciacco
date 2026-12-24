import { readFileSync, writeFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

// Export the same static poses as AppIcon.qml. No Node dependency at build or runtime.
function load(name, context = {}) {
    const source = new URL("../../desktop/qml/components/" + name + ".js", import.meta.url);
    runInNewContext(readFileSync(source, "utf8").replace(/^\.(pragma|import).*$/gm, ""), context);
    return context;
}

const ink = load("CiaccoGlyphs", { Score: load("GlyphScore") });
const lines = Object.keys(ink.families).map(name => {
    const path = ink.rest(name);
    if (!path.startsWith("M") || /NaN|undefined|[\r\n\t]/.test(path)) throw Error(name);
    return name + "\t" + path;
});
writeFileSync(new URL("src/gfx/glyphs.tsv", import.meta.url), lines.join("\n") + "\n");
