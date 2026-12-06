import json
import posixpath
import re
from dataclasses import dataclass, field
from typing import Awaitable, Callable

from agenti.agency import feature, surgical, workspace
from agenti.agency.client import AgencyRejected, client
from agenti.agency.forge import registry as registry_module
from agenti.agency.forge import sandbox, smith
from agenti.agency.forge.guard import ForgeRejected
from agenti.agency.forge.registry import registry
from agenti.devstudio import runner as checks
from agenti.devstudio.workspace import DevError

OBSERVATION = 4000
CONTENT_LIMIT = workspace.FILE_LIMIT
PATH_LIMIT = 240
QUERY_LIMIT = 200
FORGES_PER_TASK = 2
BINARY_EXTS = frozenset({".stp", ".step", ".stl", ".glb", ".gltf", ".obj", ".dxf", ".pdf", ".png", ".jpg", ".jpeg", ".webp", ".zip"})
STUB_RE = re.compile(r"\b(?:placeholder|todo|stub|codice\s+per|file\s+cad\s+per|esempio\s+di\s+file|contenuto\s+qui)\b", re.I)
HTML_PLACEHOLDER_RE = re.compile(r"<!--\s*(?:inserire\s+qui|insert\s+here|todo|placeholder|aggiungi\s+qui)[^>]*-->", re.I)
UNAVAILABLE_FRAMEWORK_RE = re.compile(r"^\s*(?:from\s+(?:flask|django|pymongo)\b|import\s+(?:flask|django|pymongo)\b)", re.I | re.M)
FAKE_URL_RE = re.compile(r"https?://(?:www\.)?(?:example\.(?:com|org|net)|via\.placeholder\.com|placeholder\.com|placehold\.it)/", re.I)


class ToolError(ValueError):
    pass


@dataclass
class Context:
    project_id: str
    folder: str
    task: str = ""
    worker: str = ""
    generation: int = 0
    attempt: str = ""
    tokens: int = 0
    permissions: list[str] = field(default_factory=lambda: ["read", "write", "execute", "forge"])
    revoked: bool = False
    forged: list[str] = field(default_factory=list)
    forge_attempts: int = 0
    written: list[str] = field(default_factory=list)
    checks: list[dict] = field(default_factory=list)


@dataclass(frozen=True)
class Tool:
    name: str
    description: str
    args: dict
    capability: str
    run: Callable[[Context, dict], Awaitable[str]]


def _text(args: dict, key: str, limit: int, required: bool = True) -> str:
    value = args.get(key, "")
    if not isinstance(value, str) or (required and not value.strip()) or len(value) > limit:
        raise ToolError(f"argument '{key}' must be a string of at most {limit} characters")
    return value


async def _list_files(ctx: Context, args: dict) -> str:
    fields = {"project": ctx.project_id}
    if ctx.worker:
        fields["worker"] = ctx.worker
        fields["generation"] = ctx.generation
    files = (await client.call("code_files", **fields))["files"]
    lines = [f"{f['path']} ({f['bytes']} B, {f['language']})" for f in files[:400]]
    return "\n".join(lines) or "(empty project)"


async def _search(ctx: Context, args: dict) -> str:
    query = _text(args, "query", QUERY_LIMIT)
    fields = {"project": ctx.project_id, "query": query, "limit": 40}
    if ctx.worker:
        fields["worker"] = ctx.worker
        fields["generation"] = ctx.generation
    hits = (await client.call("code_search", **fields))["hits"]
    return "\n".join(f"{h['path']}:{h['line']}: {h['text']}" for h in hits) or "(no match)"


async def _read(ctx: Context, args: dict) -> str:
    body = workspace.read(ctx.folder, _text(args, "path", PATH_LIMIT), 20000)
    return body or "(file not found or empty)"


def _validate_artifact(path: str, content: str) -> str | None:
    ext = posixpath.splitext(path)[1].lower()
    if ext in BINARY_EXTS:
        return (f"refused writing plain text to binary/CAD extension '{ext}'; "
                "use create_3d_cad for real .glb/.stl/.obj 3D models, .scad for parametric OpenSCAD CAD, "
                ".svg/.kicad_sch for schematics, .csv for BOM, or .md for documentation")
    stripped = content.strip()
    if len(stripped) < 120 and STUB_RE.search(stripped):
        return "refused writing a stub or placeholder file; write complete, production-ready implementation"
    if ext in (".html", ".htm") and HTML_PLACEHOLDER_RE.search(content):
        return "refused writing HTML with placeholder comments (e.g. 'Inserire qui...'); write the complete production markup and UI components"
    if ext == ".py" and UNAVAILABLE_FRAMEWORK_RE.search(content):
        return "refused importing flask/django/pymongo (not installed in offline sandbox); use Python stdlib http.server + sqlite3 or fastapi so tests run offline"
    if ext in (".py", ".html", ".htm", ".js", ".css") and FAKE_URL_RE.search(content):
        return "refused fake external URL (example.com/placeholder.com); use inline SVG artwork or local /static/ assets"
    return None


async def _write(ctx: Context, args: dict) -> str:
    path = _text(args, "path", PATH_LIMIT)
    content = _text(args, "content", CONTENT_LIMIT, required=False)
    problem = _validate_artifact(path, content)
    if problem:
        raise ToolError(problem)
    workspace.write(ctx.folder, path, content)
    if path not in ctx.written:
        ctx.written.append(path)
    return f"written {path} ({len(content.encode())} bytes)"


BAD_CAD_SUBJECT_RE = re.compile(r"^(?:detailed\s+3d\s+assembly|concrete\s+subject|3d\s+model|subject|modello\s+3d)$|with\s+dimensions", re.I)


def _resolve_cad_subject(raw: str, ctx: Context) -> str:
    text = raw.strip()
    if len(text) >= 6 and not BAD_CAD_SUBJECT_RE.search(text):
        return text
    folder_title = re.sub(r"\s+[0-9a-f]{6}$", "", ctx.folder.strip())
    fallback = f"{folder_title}: {ctx.task}".strip(": ") if ctx.task else folder_title
    return (fallback or text or "Modello 3D")[:240]


async def _create_3d_cad(ctx: Context, args: dict) -> str:
    subject = _resolve_cad_subject(_text(args, "subject", 240), ctx)
    folder_rel = _text(args, "directory", 120, required=False).strip("/ ") or "cad"
    level = int(args.get("detail_level") or 2)
    from agenti.agency import cad_pipeline
    manifest = await cad_pipeline.build_progressive(ctx.folder, subject, directory=folder_rel, detail_level=level, live=True)
    for rel in manifest.get("files") or []:
        if rel not in ctx.written:
            ctx.written.append(rel)
    summary = ", ".join(manifest.get("files") or [])
    return (f"generated real 3D CAD assembly '{manifest['title']}' ({manifest['parts_count']} parts, "
            f"engine={manifest['engine']}, stage={manifest['stage']}): {summary}")


async def _refine_3d_cad(ctx: Context, args: dict) -> str:
    folder_rel = _text(args, "directory", 120, required=False).strip("/ ") or "cad"
    level = int(args.get("detail_level") or 3)
    from agenti.agency import cad_pipeline
    manifest = await cad_pipeline.refine_existing(ctx.folder, directory=folder_rel, detail_level=level, live=True)
    for rel in manifest.get("files") or []:
        if rel not in ctx.written:
            ctx.written.append(rel)
    summary = ", ".join(manifest.get("files") or [])
    return (f"refined 3D CAD assembly '{manifest['title']}' ({manifest['parts_count']} parts, "
            f"engine={manifest['engine']}, stage={manifest['stage']}): {summary}")


async def _verify_web_app(ctx: Context, args: dict) -> str:
    from agenti.agency import web_verify
    ok, report = await web_verify.verify_project(ctx.folder)
    summary = json.dumps(report, ensure_ascii=False)
    ctx.checks.append({"check": "verify_web_app", "entry": "", "exit_code": 0 if ok else 1, "output": summary[-1500:]})
    return f"exit code {0 if ok else 1}\n{summary}"


async def _check(ctx: Context, args: dict) -> str:
    name = _text(args, "check", 40)
    entry = _text(args, "entry", PATH_LIMIT, required=False)
    try:
        code, output = await checks.run(name, workspace.folder(ctx.folder), entry)
    except DevError as exc:
        return f"check not run: {exc}"
    ctx.checks.append({"check": name, "entry": entry, "exit_code": code, "output": output[-1500:]})
    return f"exit code {code}\n{output[-OBSERVATION:]}"


async def _forge(ctx: Context, args: dict) -> str:
    if not feature.forge_enabled():
        return "error: creating tools is disabled in the settings"
    if ctx.forge_attempts >= FORGES_PER_TASK:
        return f"error: at most {FORGES_PER_TASK} new tools per task"
    ctx.forge_attempts += 1
    try:
        tool, tokens = await smith.forge(args, {"project": ctx.project_id, "task": ctx.task})
    except ForgeRejected as exc:
        return f"error: tool not created ({exc})"
    ctx.forged.append(tool.name)
    ctx.tokens += tokens
    return f"created {tool.call_name}: {tool.description} args={json.dumps(tool.args, ensure_ascii=False)}"


async def _forged(ctx: Context, call_name: str, args: dict) -> str:
    if not isinstance(call_name, str):
        return f"error: unknown tool, use one of {', '.join(names())}"
    raw = call_name.removeprefix(registry_module.PREFIX)
    tool = registry.get(raw)
    if tool is None:
        return f"error: unknown tool, use one of {', '.join(names())}"
    if tool.status == registry_module.REVOKED or not tool.approved:
        return f"error: tool '{call_name}' is revoked or not approved"
    if tool.status != registry_module.ACTIVE:
        return f"error: tool '{call_name}' is not active ({tool.status})"
    outcome = await sandbox.execute(tool.code, args)
    registry.record(tool.name, bool(outcome.get("ok")), str(outcome.get("error", "")))
    if not outcome.get("ok"):
        return f"error: {outcome.get('error')}"
    return json.dumps(outcome.get("result"), ensure_ascii=False, default=str)


from agenti.agency.scanner import tool_scanner


BASE_TOOLS: dict[str, Tool] = {tool.name: tool for tool in (
    Tool("list_files", "List every file of the project with size and language.", {}, "read", _list_files),
    Tool("search_code", "Search the project code for words; returns file:line matches.", {"query": "words to find"}, "read", _search),
    Tool("view_outline", "Extract structural symbols (functions, classes, structs, interfaces) and line ranges of a file.",
         {"path": "relative/path.ext"}, "read", surgical.view_outline),
    Tool("search_symbols", "Search structural symbols across the entire project by name or signature.",
         {"query": "symbol name"}, "read", surgical.search_symbols),
    Tool("view_range", "Read a numbered slice of lines (start_line..=end_line) from a file without loading the entire file.",
         {"path": "relative/path.ext", "start_line": 1, "end_line": 120}, "read", surgical.view_range),
    Tool("read_file", "Read a project file (UTF-8, first 20000 characters).", {"path": "relative/path.ext"}, "read", _read),
    Tool("replace_content", "Apply surgical line-bounded replacements to an existing file without rewriting the full file.",
         {"path": "relative/path.ext", "start_line": 1, "end_line": 10, "target_content": "exact lines", "replacement_content": "new lines"},
         "write", surgical.replace_content),
    Tool("write_file", "Create or replace a project file with the full content.", {"path": "relative/path.ext", "content": "full file content"}, "write", _write),
    Tool("create_3d_cad", "Build a progressive open-source 3D CAD assembly (Blender PBR .glb/.stl/.obj + interactive hologram scene.json with named parts and explanations) inside the project workspace.",
         {"subject": "concrete object name and sub-assemblies to build", "directory": "optional relative directory, default cad", "detail_level": "1=draft, 2=beveled PBR, 3=high detail"}, "write", _create_3d_cad),
    Tool("refine_3d_cad", "Iteratively refine an existing project 3D CAD assembly with higher Blender geometry/bevel detail and update the live hologram.",
         {"directory": "optional relative directory, default cad", "detail_level": "2 or 3"}, "write", _refine_3d_cad),
    Tool("run_check", "Run a check in an offline sandbox: " + ", ".join(checks.names()) + ". 'entry' is the file for *_run checks.",
         {"check": "python_tests", "entry": "optional file"}, "execute", _check),
    Tool("verify_web_app", "Verify a web/e-commerce project end-to-end: validates HTML/CSS/JS local assets, JS syntax, zero fake URLs/placeholders, starts server.py on localhost, and tests GET / and /api/* JSON endpoints.",
         {}, "execute", _verify_web_app),
    Tool("forge_tool", "Create a new reusable pure-Python tool when none of the existing ones fits; it is tested in a "
         "sandbox and then callable as x_<name> by every agent.",
         {"name": "lowercase_identifier", "purpose": "what it must compute", "example": "an example input and output"},
         "forge", _forge),
)}


class ScannedToolRegistry(dict):
    def __init__(self, base: dict[str, Tool]):
        super().__init__(base)
        self._refresh()

    def _refresh(self):
        try:
            scanned = tool_scanner.scan_tools()
            self.update(scanned)
        except Exception:
            pass

    def __getitem__(self, key):
        if key not in self:
            self._refresh()
        return super().__getitem__(key)

    def get(self, key, default=None):
        if key not in self:
            self._refresh()
        return super().get(key, default)

    def __iter__(self):
        self._refresh()
        return super().__iter__()

    def values(self):
        self._refresh()
        return super().values()

    def items(self):
        self._refresh()
        return super().items()


TOOLS: dict[str, Tool] = ScannedToolRegistry(BASE_TOOLS)


def names() -> list[str]:
    return [*TOOLS, *(t.call_name for t in registry.active())]


def manifest() -> list[dict]:
    builtin = [{"name": t.name, "description": t.description, "args": t.args} for t in TOOLS.values()
               if t.capability != "forge" or feature.forge_enabled()]
    return builtin + [{"name": t.call_name, "description": t.description, "args": t.args} for t in registry.active()]


async def call(ctx: Context, name, args) -> str:
    if ctx.revoked:
        return "error: worker assignment revoked, tool access denied"
    if not isinstance(args, dict):
        return "error: args must be an object"
    tool = TOOLS.get(name) if isinstance(name, str) else None
    if tool is not None and tool.capability not in ctx.permissions:
        return f"error: permission denied for capability '{tool.capability}'"
    if tool is None and "execute" not in ctx.permissions:
        return "error: permission denied for capability 'execute'"
    try:
        if tool is None:
            return (await _forged(ctx, name, args))[:OBSERVATION]
        return (await tool.run(ctx, args))[:OBSERVATION]
    except (ToolError, ValueError) as exc:
        return f"error: {exc}"
    except workspace.WorkspaceError as exc:
        return f"error: {exc}"
    except AgencyRejected as exc:
        return f"error: engine refused ({exc.code})"
    except sandbox.SandboxUnavailable as exc:
        return f"error: {exc}"
    except (KeyError, TypeError, AttributeError) as exc:
        return f"error: malformed call to {name} ({type(exc).__name__}: {exc}); check the arguments and retry"

