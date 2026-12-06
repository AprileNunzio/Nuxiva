import asyncio
import json
import os
import posixpath
import re
import shutil
import socket
import sys
import urllib.error
import urllib.request
from pathlib import Path

from agenti.agency import workspace

LINK_RE = re.compile(r"""(?:href|src)\s*=\s*["']([^"'#?]+)["']""", re.I)
FAKE_URL_RE = re.compile(r"https?://(?:www\.)?(?:example\.(?:com|org|net)|via\.placeholder\.com|placeholder\.com|placehold\.it)/", re.I)
HTML_STUB_RE = re.compile(r"<!--\s*(?:inserire\s+qui|insert\s+here|todo|placeholder|aggiungi\s+qui)[^>]*-->", re.I)
API_ROUTE_RE = re.compile(r"""['"](/api/[a-z0-9_/-]+)['"]""", re.I)
SERVER_TIMEOUT = 10.0


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def _find_html(root: Path) -> Path | None:
    for rel in ("static/index.html", "public/index.html", "index.html", "templates/index.html", "templates/home.html"):
        cand = root / rel
        if cand.is_file():
            return cand
    found = sorted(root.rglob("*.html"))
    return found[0] if found else None


def _find_server(root: Path) -> Path | None:
    for rel in ("server.py", "app.py", "main.py"):
        cand = root / rel
        if cand.is_file():
            return cand
    return None


def _check_static_assets(root: Path, html_path: Path) -> tuple[list[str], list[str]]:
    issues: list[str] = []
    ok_notes: list[str] = []
    html = html_path.read_text(encoding="utf-8", errors="replace")
    if HTML_STUB_RE.search(html):
        issues.append(f"{html_path.relative_to(root).as_posix()}: contains HTML placeholder comment")
    if FAKE_URL_RE.search(html):
        issues.append(f"{html_path.relative_to(root).as_posix()}: contains fake example.com/placeholder URL")
    ok_notes.append(f"html={html_path.relative_to(root).as_posix()} ({len(html)} B)")
    base_dir = html_path.parent
    checked_assets = 0
    for ref in LINK_RE.findall(html):
        if ref.startswith(("http://", "https://", "data:", "mailto:", "tel:", "javascript:")):
            if FAKE_URL_RE.match(ref):
                issues.append(f"fake external asset URL: {ref}")
            continue
        clean_ref = ref.lstrip("/")
        candidates = [base_dir / clean_ref, root / clean_ref, root / "static" / clean_ref]
        target = next((c for c in candidates if c.is_file()), None)
        if target is None:
            issues.append(f"missing local asset referenced by HTML: {ref}")
            continue
        checked_assets += 1
        text = target.read_text(encoding="utf-8", errors="replace")
        if FAKE_URL_RE.search(text):
            issues.append(f"{target.relative_to(root).as_posix()}: contains fake example.com/placeholder URL")
    ok_notes.append(f"linked_local_assets_ok={checked_assets}")
    return ok_notes, issues


async def _check_js_syntax(root: Path) -> list[str]:
    node = shutil.which("node")
    if not node:
        return []
    issues: list[str] = []
    for js_file in sorted(root.rglob("*.js"))[:12]:
        proc = await asyncio.create_subprocess_exec(
            node, "--check", str(js_file),
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
        )
        _, stderr = await asyncio.wait_for(proc.communicate(), timeout=10)
        if proc.returncode != 0:
            msg = stderr.decode("utf-8", errors="replace").strip().splitlines()[:3]
            issues.append(f"js syntax error in {js_file.relative_to(root).as_posix()}: {' | '.join(msg)}")
    return issues


def _http_get(url: str) -> tuple[int, str, str]:
    req = urllib.request.Request(url, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=3) as resp:
            ctype = resp.headers.get("Content-Type", "")
            body = resp.read(32768).decode("utf-8", errors="replace")
            return int(resp.status), ctype, body
    except urllib.error.HTTPError as exc:
        return int(exc.code), "", ""
    except OSError as exc:
        return 0, "", str(exc)


async def _probe_live_server(root: Path, server_file: Path) -> tuple[list[str], list[str]]:
    notes: list[str] = []
    issues: list[str] = []
    source = server_file.read_text(encoding="utf-8", errors="replace")
    if FAKE_URL_RE.search(source):
        issues.append(f"{server_file.name}: contains fake example.com/placeholder URL")
    port = _free_port()
    boot = (
        "import importlib.util, os, sys, threading\n"
        f"os.chdir({str(root)!r})\n"
        f"sys.path.insert(0, {str(root)!r})\n"
        f"spec = importlib.util.spec_from_file_location('proj_srv', {str(server_file)!r})\n"
        "mod = importlib.util.module_from_spec(spec)\n"
        "spec.loader.exec_module(mod)\n"
        "for fn in ('init_db', 'create_products_table', 'create_orders_table', 'populate_products', 'seed_db'):\n"
        "    if callable(getattr(mod, fn, None)):\n"
        "        try:\n"
        "            getattr(mod, fn)()\n"
        "        except TypeError:\n"
        "            pass\n"
        "from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler\n"
        "handler = None\n"
        "for obj in vars(mod).values():\n"
        "    if isinstance(obj, type) and issubclass(obj, BaseHTTPRequestHandler) and obj is not BaseHTTPRequestHandler:\n"
        "        handler = obj\n"
        "        break\n"
        "if handler is None:\n"
        "    raise SystemExit('no_http_handler_found')\n"
        f"httpd = ThreadingHTTPServer(('127.0.0.1', {port}), handler)\n"
        "print('LISTENING', flush=True)\n"
        "httpd.serve_forever()\n"
    )
    env = dict(os.environ)
    env["PORT"] = str(port)
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    proc = await asyncio.create_subprocess_exec(
        sys.executable, "-c", boot,
        cwd=str(root), env=env,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
    )
    try:
        ready = False
        for _ in range(25):
            if proc.returncode is not None:
                break
            code, _, _ = await asyncio.to_thread(_http_get, f"http://127.0.0.1:{port}/")
            if code > 0:
                ready = True
                break
            await asyncio.sleep(0.2)
        if not ready:
            stderr = b""
            if proc.returncode is not None and proc.stderr:
                stderr = await proc.stderr.read()
            issues.append(f"{server_file.name}: failed to start HTTP server ({stderr.decode('utf-8', errors='replace')[-240:]})")
            return notes, issues
        code_root, _, body_root = await asyncio.to_thread(_http_get, f"http://127.0.0.1:{port}/")
        if code_root == 200 and "<html" in body_root.lower():
            notes.append("GET / -> 200 HTML")
        else:
            issues.append(f"GET / returned {code_root} (server.py must serve static/index.html on /)")
        routes = sorted(set(API_ROUTE_RE.findall(source)))[:5]
        for route in routes:
            if "<" in route or "{" in route:
                continue
            code_api, _, body_api = await asyncio.to_thread(_http_get, f"http://127.0.0.1:{port}{route}")
            if code_api == 200:
                try:
                    parsed = json.loads(body_api)
                    notes.append(f"GET {route} -> 200 JSON ({type(parsed).__name__})")
                except ValueError:
                    issues.append(f"GET {route} returned non-JSON body")
            else:
                issues.append(f"GET {route} returned HTTP {code_api}")
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.communicate()
    return notes, issues


async def verify_project(folder: str) -> tuple[bool, dict]:
    root = workspace.folder(folder)
    notes: list[str] = []
    issues: list[str] = []
    html_path = _find_html(root)
    if html_path is None:
        issues.append("missing index.html / static/index.html")
    else:
        n_static, i_static = _check_static_assets(root, html_path)
        notes.extend(n_static)
        issues.extend(i_static)
    issues.extend(await _check_js_syntax(root))
    server_file = _find_server(root)
    if server_file is not None:
        n_srv, i_srv = await _probe_live_server(root, server_file)
        notes.extend(n_srv)
        issues.extend(i_srv)
    else:
        notes.append("no server.py/app.py found (static-only check)")
    ok = len(issues) == 0
    return ok, {"ok": ok, "checks": notes, "issues": issues, "folder": posixpath.basename(folder)}
