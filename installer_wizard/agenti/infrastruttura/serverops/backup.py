import re
import shlex

from agenti.serverops import runbook, scriptforge

PATH = re.compile(r"^/[A-Za-z0-9._/-]{1,200}$")
MAX_PATHS = 20
MAX_KEEP = 60


def _paths(paths: list[str]) -> list[str]:
    clean = []
    for raw in paths:
        text = str(raw).strip()
        if not PATH.fullmatch(text) or ".." in text.split("/") or text == "/" or text.startswith("/proc") or text.startswith("/sys") or text.startswith("/dev"):
            raise ValueError("remote.invalid.command")
        clean.append(text.rstrip("/") or "/")
    if not 1 <= len(clean) <= MAX_PATHS:
        raise ValueError("remote.invalid.command")
    return clean


def _dest(dest: str) -> str:
    text = str(dest).strip().rstrip("/")
    if not PATH.fullmatch(text) or ".." in text.split("/"):
        raise ValueError("remote.invalid.command")
    return text


def backup_script(paths: list[str], dest: str, keep: int = 0) -> str:
    sources = _paths(paths)
    target = _dest(dest)
    if not 0 <= int(keep) <= MAX_KEEP:
        raise ValueError("remote.invalid.command")
    absolute = " ".join(shlex.quote(p) for p in sources)
    relative = " ".join(shlex.quote(p.lstrip("/")) for p in sources)
    lines = [
        "#!/usr/bin/env bash",
        "set -euo pipefail",
        "umask 077",
        f"DEST={shlex.quote(target)}",
        *([f"KEEP={int(keep)}"] if int(keep) > 0 else []),
        'mkdir -p -- "$DEST"',
        'STAMP=$(date -u +%Y%m%dT%H%M%SZ)',
        'ARCHIVE="$DEST/backup-$STAMP.tar.gz"',
        f'find {absolute} -type f -print0 | sort -z | xargs -0 -r sha256sum > "$ARCHIVE.manifest"',
        'test -s "$ARCHIVE.manifest"',
        f'tar --numeric-owner -C / -czf "$ARCHIVE" -- {relative}',
        'sha256sum "$ARCHIVE" > "$ARCHIVE.sha256"',
    ]
    if int(keep) > 0:
        lines += ['ls -1t -- "$DEST"/backup-*.tar.gz | tail -n +"$((KEEP + 1))" | while IFS= read -r old; do rm -f -- "$old" "$old.sha256" "$old.manifest"; done']
    lines.append('echo "backup_ok:$ARCHIVE"')
    return "\n".join(lines) + "\n"


PROOF = """import hashlib
import sys
import tarfile

archive = sys.argv[1]
expected = {}
with open(archive + ".manifest", encoding="utf-8") as handle:
    for line in handle:
        digest, _, name = line.rstrip("\\n").partition("  ")
        expected["/" + name.lstrip("/")] = digest
actual = {}
with tarfile.open(archive, "r|gz") as bundle:
    for member in bundle:
        if member.isfile():
            hasher = hashlib.sha256()
            stream = bundle.extractfile(member)
            for chunk in iter(lambda: stream.read(1 << 20), b""):
                hasher.update(chunk)
            actual["/" + member.name.lstrip("/")] = hasher.hexdigest()
if not expected or expected != actual:
    sys.stderr.write("restore_mismatch:%d\\n" % len(set(expected.items()) ^ set(actual.items())))
    sys.exit(4)
sys.stdout.write("restore_verified:%d:%s\\n" % (len(expected), archive))
"""


def restore_script(dest: str) -> str:
    target = _dest(dest)
    lines = [
        "#!/usr/bin/env bash",
        "set -euo pipefail",
        f"DEST={shlex.quote(target)}",
        'ARCHIVE=$(ls -1t -- "$DEST"/backup-*.tar.gz | sed -n 1p)',
        'test -n "$ARCHIVE"',
        'sha256sum -c -- "$ARCHIVE.sha256" > /dev/null',
        "python3 - \"$ARCHIVE\" <<'PROOF'",
        PROOF.rstrip("\n"),
        "PROOF",
    ]
    return "\n".join(lines) + "\n"


def _step(step_id: str, project: str, filename: str, expect: str, target: dict) -> dict:
    return {"id": step_id, "kind": "deliver", "project": project, "script_kind": "bash", "filename": filename, "remote_dir": "/tmp", "expect": {"contains": expect}, **target}


async def run(credential: str, host: str, user: str, paths: list[str], dest: str = "/var/backups/nuxiva", keep: int = 0, port: int = 22, dry_run: bool = False) -> dict:
    target = {"credential": credential, "host": host, "user": user, "port": int(port), "channel": "ssh"}
    project = "backup"
    made = [
        await scriptforge.forge(project, "bash", "backup.sh", backup_script(paths, dest, keep)),
        await scriptforge.forge(project, "bash", "restore_check.sh", restore_script(dest)),
    ]
    if not all(m["verified"] for m in made):
        return {"status": "blocked", "code": "remote.unverified", "scripts": [{"file": m["file"], "verified": m["verified"], "skipped": m["skipped"], "checks": m["checks"]} for m in made]}
    steps = [_step("backup", project, "backup.sh", "backup_ok:", target), _step("restore_proof", project, "restore_check.sh", "restore_verified:", target)]
    return await runbook.start("backup con prova di ripristino", steps, dry_run)


__all__ = ["backup_script", "restore_script", "run"]
