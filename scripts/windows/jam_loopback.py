"""Internal Windows preview client for the optional on-machine Ciacco Jam lobby."""
import argparse
import getpass
import json
import re
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def session(port, token):
    if not 1024 <= port <= 65535 or not re.fullmatch(r"[0-9a-f]{64}", token):
        raise ValueError("Puerto o credencial local no válidos.")
    opener = build_opener(ProxyHandler({}), NoRedirect())
    base = f"http://127.0.0.1:{port}/v1/jam/"
    def send(action, body=None):
        data = json.dumps(body).encode("utf-8") if body is not None else None
        with opener.open(Request(base + action, data=data, headers={
            "Authorization": f"Bearer {token}", "Content-Type": "application/json",
        }), timeout=3) as reply:
            return json.load(reply)
    return send


def command_loop(send, host, port):
    host_routes = {
        "estado": ("status", None), "abrir": ("open", {}), "cerrar": ("close", {}),
        "admitir": ("admit", {}), "pendientes": ("pending", None),
        "publicar": ("publish", "track_id"), "retirar": ("withdraw", "id"),
        "aceptar": ("approve", "id"), "rechazar": ("reject", "id"), "revocar": ("revoke", "id"),
    }
    guest_routes = {"ver": ("shortlist", None), "proponer": ("propose", "id")}
    routes = host_routes if host else guest_routes
    role = "host" if host else "guest"
    print("Sala Ciacco · solo este equipo. Escribe «ayuda» o «salir».")
    owned = False
    try:
        while True:
            parts = input("Sala > ").strip().split()
            if not parts:
                continue
            key, *rest = parts
            if key == "salir":
                break
            if key == "ayuda":
                print(" · ".join(name + (" ID" if isinstance(arg, str) else "") for name, (_, arg) in routes.items()))
                continue
            if key not in routes:
                print("Comando desconocido. Escribe «ayuda».")
                continue
            route, arg = routes[key]
            try:
                if isinstance(arg, str):
                    if len(rest) != 1 or not rest[0].isascii() or not rest[0].isdigit():
                        raise ValueError("Escribe un solo ID numérico.")
                    arg = {arg: int(rest[0])}
                elif rest:
                    raise ValueError("Este comando no requiere ID.")
                reply = send(f"{role}/{route}", arg)
                if key == "abrir":
                    owned = True
                elif key == "cerrar":
                    owned = False
                if key == "admitir":
                    print(f"Invitado {reply['id']} · puerto {port}")
                    print("Entrega la siguiente credencial solo al invitado en este equipo:")
                    print(reply["token"])
                else:
                    print(json.dumps(reply, ensure_ascii=False, indent=2))
            except HTTPError as err:
                # Use the server's concise, bounded status detail.
                try:
                    with err:
                        detail = json.loads(err.read(2048)).get("error", "")
                except (ValueError, OSError, AttributeError):
                    detail = ""
                print(f"No se completó el comando ({err.code}): {detail or err.reason}")
            except (ValueError, OSError) as err:
                print(f"No se completó el comando: {err}")
    except (EOFError, KeyboardInterrupt):
        pass
    finally:
        if owned:
            try:
                send("host/close", {})
            except OSError:
                print("No pude cerrar la sala; usa «cerrar» o cierra la instancia de QA.")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    role = ap.add_subparsers(dest="role", required=True)
    role.add_parser("host").add_argument("profile", type=Path, help="Perfil de QA explícito")
    role.add_parser("guest").add_argument("port", type=int)
    args = ap.parse_args()
    if args.role == "host":
        profile = args.profile.resolve(strict=True)
        marker = profile / "agent.json"
        if marker.is_symlink() or marker.stat().st_size > 16_384:
            ap.error("Marcador local inválido.")
        identity = json.loads(marker.read_text(encoding="utf-8"))
        port, token = identity["port"], identity["token"]
    else:
        port, token = args.port, getpass.getpass("Credencial de invitado: ")
    command_loop(session(port, token), args.role == "host", port)


if __name__ == "__main__":
    main()
