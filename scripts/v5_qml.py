"""Extract QML symbols and typed references from Qt's own syntax dump."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import re
import shutil
import subprocess

# qmldom dumps XML-like text with unescaped literal values. Only consume syntax
# records with source locations, never text inside a string or a comment.
TAG = re.compile(rb"^ *(</?)(UiPublicMember|FunctionDeclaration|UiScriptBinding|UiObjectDefinition|UiObjectBinding|UiQualifiedId|FieldMemberExpression|IdentifierExpression)\b(.*)", re.M)
TOKEN = re.compile(rb'identifierToken="off:\d+ len:\d+ l:(\d+) c:(\d+)')
NAME = re.compile(rb'\bname="(\w+)"')
ALIASES = {"store": "Store", "app": "Store", "core": "CoreBridge", "shell": "ShellController"}


def qt_command(root):
    env = os.environ.copy()
    if shutil.which("qmldom"):
        return "qmldom", env
    caches = [*root.glob("target/qt-*/CMakeCache.txt"), *root.glob("desktop/build*/CMakeCache.txt")]
    for cache in sorted(caches, key=lambda path: path.stat().st_mtime, reverse=True):
        text = cache.read_text(encoding="utf8", errors="replace")
        qt = re.search(r"^Qt6_DIR:\w+=(.+)$", text, re.M)
        compiler = re.search(r"^CMAKE_CXX_COMPILER:\w+=(.+)$", text, re.M)
        if qt and compiler:
            folder = Path(qt[1]).parents[2] / "bin"
            env["PATH"] = os.pathsep.join((str(folder), str(Path(compiler[1]).parent), os.environ["PATH"]))
            exe = shutil.which("qmldom", path=env["PATH"])
            if exe:
                return exe, env
    raise SystemExit("Add the Qt and compiler bin directories to PATH (qmldom required).")


def parse_qml(dump, source, unit):
    lines = source.splitlines()
    aliases = ALIASES.copy()
    for script, alias in re.findall(r'^import "([^"]+\.js)" as (\w+)', source, re.M):
        aliases[alias] = Path(script).stem
    nodes = [(unit, 1, "component")]
    refs = []
    # Track the nearest owning function, property or event handler.
    frames = []
    owners = [0]
    for tag in TAG.finditer(dump):
        start, kind, attrs = tag.groups()
        if kind in (b"UiObjectDefinition", b"UiObjectBinding", b"UiScriptBinding", b"FunctionDeclaration", b"UiPublicMember"):
            if start == b"</":
                if frames.pop()[1]:
                    owners.pop()
                continue
            frames.append([kind, False, None])
        match, token = NAME.search(attrs), TOKEN.search(attrs)
        if not match or not token or start == b"</":
            continue
        name = match[1].decode()
        row, col = map(int, token.groups())
        line = lines[row - 1]
        if kind == b"UiQualifiedId" and frames:
            frame = frames[-1]
            if frame[0] in (b"UiObjectDefinition", b"UiObjectBinding") and name[0].isupper() and not frame[2]:
                frame[2] = name
                refs.append((owners[-1], name, name, row, "uses"))
                if nodes[0][1] == 1:
                    nodes[0] = (unit, row, "component")
            if frame[0] != b"UiScriptBinding" or frame[1]:
                continue
            if name == "target" and len(frames) > 1 and frames[-2][2] == "Connections":
                target = re.search(r"\btarget:\s*(core|shell)\b", line)
                if target:
                    frames[-2][2] = ALIASES[target[1]]
            if not re.match(r"on[A-Z]", name):
                continue
            role = "handler"
        elif kind == b"UiPublicMember":
            role = "signal" if b'type="Signal"' in attrs else "property"
        elif kind == b"FunctionDeclaration":
            role = "function"
        elif kind in (b"FieldMemberExpression", b"IdentifierExpression"):
            # Qt columns count UTF-16 code units, including surrogate pairs.
            prefix = line.encode("utf-16-le")[:2 * (col - 1)].decode("utf-16-le")
            receiver = re.search(r"(\w+)\??\.\s*$", prefix)
            if kind == b"FieldMemberExpression" and not receiver:
                continue
            obj = receiver[1] if receiver else "root"
            scope = unit if obj == "root" else aliases.get(obj, obj)
            if obj == "app" and unit != "Main":
                continue
            if obj not in ALIASES and obj != "root" and not obj[0].isupper():
                continue
            rest = line[len(prefix) + len(name):].lstrip()
            refs.append((owners[-1], scope, name, row, "calls" if rest.startswith("(") else "ref"))
            continue
        else:
            continue
        frames[-1][1] = True
        owners.append(len(nodes))
        nodes.append((name, row, role))
        if re.match(r"on[A-Z]", name) and len(frames) > 1 and frames[-2][2] in ("CoreBridge", "ShellController"):
            refs.append((owners[-1], frames[-2][2], name[2:3].lower() + name[3:], row, "listens"))
    if len(nodes) == 1 and not refs:
        raise ValueError(f"Missing Qt syntax records in {unit}")
    return nodes, refs


def qml_records(root, paths, cache):
    exe, env = qt_command(root)
    cache.mkdir(exist_ok=True, parents=True)

    def extract(path):
        src = root / path
        dest = cache / (str(Path(path).relative_to("desktop/qml")).replace(os.sep, "_") + ".json")
        if dest.is_file() and dest.stat().st_mtime_ns > max(src.stat().st_mtime_ns, Path(__file__).stat().st_mtime_ns):
            return path, json.loads(dest.read_text(encoding="utf8"))
        dump = subprocess.check_output([exe, "--dump-ast", str(src)], env=env)
        result = parse_qml(dump, src.read_text(encoding="utf8"), src.stem)
        dest.write_text(json.dumps(result), encoding="utf8")
        return path, result

    with ThreadPoolExecutor(max_workers=4) as pool:
        return dict(pool.map(extract, sorted(paths)))
