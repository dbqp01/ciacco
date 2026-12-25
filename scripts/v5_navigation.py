"""Compact, read-only navigation over v5 source locations, including Rust and Android FFI."""
from collections import defaultdict, deque
from contextlib import closing
from pathlib import Path
import json
import re
import sqlite3

SCOPES = {
    "crates/desktop-ui/src/app": "DesktopApp", "crates/android-ffi/src/lib": "android_ffi",
    "crates/ciacco-core/src/player/mod": "Player", "crates/ciacco-core/src/lib": "CiaccoCore",
}


def scope(path):
    p = Path(path)
    return SCOPES.get(p.with_suffix("").as_posix(), p.parent.name if p.stem == "mod" else p.stem)


def bridge_calls(path, data):
    """Follow actual call expressions over the edges missing from Graphify."""
    import tree_sitter_kotlin, tree_sitter_rust
    from tree_sitter import Language, Parser, Query, QueryCursor

    grammar, kind = {
        ".kt": (tree_sitter_kotlin, "function_declaration"),
        ".rs": (tree_sitter_rust, "function_item"),
    }[Path(path).suffix]
    lang = Language(grammar.language())
    root = Parser(lang).parse(data).root_node
    functions = QueryCursor(Query(lang, f"({kind}) @fn")).captures(root).get("fn", [])
    calls = Query(lang, "(call_expression) @call")
    for fn in functions:
        ident = next((n for n in fn.named_children if n.type == "identifier"), None)
        if not ident:
            continue
        name = ident.text.decode()
        targets = []
        for call in QueryCursor(calls).captures(fn).get("call", []):
            if not call.named_children:
                continue
            expr = call.named_children[0].text.decode()
            row = call.start_point.row + 1
            if path.endswith(".kt") and re.fullmatch(r"(?:it|core|h)\.\w+", expr):
                target = re.sub(r"(?<!^)([A-Z])", r"_\1", expr.split(".")[-1]).lower()
                targets.append(("android_ffi", target, row, "uniffi"))
            elif path.endswith(".rs") and re.fullmatch(r"(?:self\.core|core\.inner)(?:\.player)?\.\w+", expr):
                target = "Player" if ".player." in expr else "CiaccoCore"
                targets.append((target, expr.split(".")[-1], row, "calls"))
        yield name, fn.start_point.row + 1, targets


def build_index(database, graph, snapshot, sources):
    nodes, edges, index, ids = {}, set(), defaultdict(set), {}
    pending = []

    def add(file, name, line, role):
        key = (file, name, line)
        if key not in nodes:
            nodes[key] = len(nodes) + 1, scope(file), role
            index[scope(file), name].add(nodes[key][0])
        return nodes[key][0]

    # Prefer implementation locations over generic extracted symbols.
    implementations = {}
    for path in sorted(sources):
        if (path.endswith(("/app.rs", "/lib.rs", "/CoreRepository.kt"))
                and scope(path) in {"DesktopApp", "android_ffi", "CoreRepository"}):
            for name, row, targets in bridge_calls(path, (snapshot / path).read_bytes()):
                src = add(path, name, row, "function")
                implementations[scope(path), name] = src
                pending.extend((src, *t) for t in targets)

    raw = json.loads(graph.read_text(encoding="utf8"))
    for n in raw["nodes"]:
        path = n.get("source_file")
        line = re.match(r"L(\d+)", n.get("source_location") or "")
        if path not in sources or not line:
            continue
        name = n["label"].strip(".()").split("::")[-1]
        if not name.isidentifier():
            continue
        key = (scope(path), name)
        ids[n["id"]] = implementations.get(key) or add(path, name, int(line[1]), "symbol")
    for e in raw["links"]:
        a, b = ids.get(e["source"]), ids.get(e["target"])
        line = re.match(r"L(\d+)", e.get("source_location") or "")
        if a and b and line and e["relation"] in ("calls", "references", "implements"):
            edges.add((a, b, int(line[1]), e["relation"]))

    for src, unit, name, row, role in pending:
        matches = index.get((unit, name), ())
        if len(matches) != 1:
            continue  # Scope or overload ambiguous. Never guess a target.
        dst = next(iter(matches))
        if src != dst:
            edges.add((src, dst, row, role))

    with sqlite3.connect(database) as db:
        db.executescript("""
            BEGIN;
            DROP TABLE IF EXISTS symbol;
            DROP TABLE IF EXISTS edge;
            CREATE TABLE symbol(id INTEGER PRIMARY KEY, scope TEXT, name TEXT, file TEXT, line INT, role TEXT);
            CREATE TABLE edge(src INT, dst INT, line INT, kind TEXT);
        """)
        db.executemany("INSERT INTO symbol VALUES(?,?,?,?,?,?)",
                       ((ident, unit, name, path, row, role)
                        for (path, name, row), (ident, unit, role) in nodes.items()))
        db.executemany("INSERT INTO edge VALUES(?,?,?,?)", sorted(edges))
        for table, field in (("symbol", "name"), ("symbol", "scope"), ("edge", "src"), ("edge", "dst")):
            db.execute(f"CREATE INDEX idx_{field} ON {table}({field})")
    print(f"v5: {len(sources)} source files, {len(nodes)} symbols, {len(edges)} static links")


def query(database, cmd, args):
    if cmd not in ("find", "refs", "trace") or len(args) != (2 if cmd == "trace" else 1):
        raise ValueError("Usage: find NAME | refs [SCOPE.]NAME | trace FROM TO")
    if any(not isinstance(s, str) or not s.strip() or len(s) > 200 or not s.isprintable() for s in args):
        raise ValueError("Expected a symbol name of 1â€“200 printable characters.")
    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("BEGIN")  # One consistent snapshot, even during a refresh.
        return _query(db, cmd, [s.strip() for s in args])


def _query(db, cmd, args):
    db.row_factory = sqlite3.Row

    def lookup(term, partial=False):
        unit, _, name = term.rpartition(".")
        sql = "SELECT * FROM symbol WHERE name=?"
        if partial:
            sql = "SELECT * FROM symbol WHERE instr(lower(name), lower(?))"
        params = [name]
        if unit:
            sql += " AND scope=?"
            params.append(unit)
        return list(db.execute(sql + " ORDER BY file,line", params))

    def label(node):
        return f"{node['scope']}.{node['name']}"

    matches = lookup(args[0])
    if not matches and cmd == "find":
        matches = lookup(args[0], partial=True)
    if not matches:
        raise ValueError(f"No match: {args[0]}")
    if cmd == "find":
        rows = [f"{m['file']}:{m['line']}  {label(m)} ({m['role']})" for m in matches]
    else:
        targets = {m["id"] for m in matches}
        results = []
        if cmd == "refs":
            for ident in sorted(targets):
                results.extend(db.execute("SELECT * FROM edge WHERE dst=?", (ident,)))
        else:
            goals = {m["id"] for m in lookup(args[1])}
            if not goals:
                raise ValueError(f"No match: {args[1]}")
            queue = deque(sorted(targets))
            prev = dict.fromkeys(queue)
            while queue:
                src = queue.popleft()
                if src in goals:
                    while prev[src]:
                        results.append(prev[src])
                        src = prev[src]["src"]
                    results.reverse()
                    break
                for edge in db.execute("SELECT * FROM edge WHERE src=? AND kind IN ('calls','uniffi')", (src,)):
                    if edge["dst"] not in prev:
                        prev[edge["dst"]] = edge
                        queue.append(edge["dst"])
        if not results:
            raise ValueError("No indexed path or reference. Check the source with rg.")
        rows = []
        for src, dst, line, kind in results[:20]:
            a, b = (db.execute("SELECT * FROM symbol WHERE id=?", (i,)).fetchone() for i in (src, dst))
            file = a["file"]
            rows.append(f"{file}:{line}  {label(a)} -{kind}-> {label(b)}")
        if cmd == "trace" and len(results) <= 20:
            rows.append(f"{b['file']}:{b['line']}  {label(b)}")
        if len(results) > 20:
            rows.append(f"... {len(results)-20} more")
    output = "\n".join(rows[:21])
    if len(rows) > 21:
        output += f"\n... {len(rows)-21} more"
    return output
