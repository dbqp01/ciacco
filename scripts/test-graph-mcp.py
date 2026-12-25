"""Smoke-test the project MCP over stdio after graph-v5.py update (Python 3.11+)."""
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]


def check(process):
    def rpc(method, params, request_id=None):
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            message["id"] = request_id
        print(json.dumps(message), file=process.stdin, flush=True)
        if request_id is not None:
            for line in process.stdout:
                reply = json.loads(line)
                if reply.get("id") == request_id:
                    assert "result" in reply, reply
                    return reply["result"]
            raise RuntimeError("MCP server stopped before replying")

    rpc("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                       "clientInfo": {"name": "ciacco-smoke", "version": "1"}}, 1)
    rpc("notifications/initialized", {})
    tools = rpc("tools/list", {}, 2)["tools"]
    assert {t["name"]: t["annotations"]["readOnlyHint"] for t in tools} == {
        "find": True, "refs": True, "trace": True, "refresh": False,
    }
    rejected = rpc("tools/call", {"name": "find", "arguments": {"name": ""}}, 3)
    assert rejected["isError"] and "symbol name" in rejected["content"][0]["text"]
    for number, (name, args, expected) in enumerate([
        ("find", {"name": "play_queue_index"}, "Player.play_queue_index"),
        ("refs", {"name": "CiaccoCore.snapshot"}, "DesktopApp"),
        ("trace", {"source": "CoreRepository.readProgress", "target": "android_ffi.progress_json"}, "-uniffi->"),
    ], 4):
        result = rpc("tools/call", {"name": name, "arguments": args}, number)
        assert not result.get("isError") and expected in result["content"][0]["text"], result


if __name__ == "__main__":
    with subprocess.Popen([sys.executable, "-B", str(root / "scripts/graph-v5.py"), "mcp"], cwd=root,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf8") as proc:
        try:
            check(proc)
        finally:
            proc.stdin.close()
        assert proc.wait(timeout=15) == 0
    print("ciacco_v5: stdio, tools, rejected input and native and Android routes passed.")
