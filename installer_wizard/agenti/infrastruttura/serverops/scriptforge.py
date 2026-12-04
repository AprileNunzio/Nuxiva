import hashlib
import shlex

from agenti.devstudio import runner, workspace
from agenti.devstudio.workspace import DevError
from agenti.serverops import executor, ssh

PREFIX = "serverops-"
KINDS = {
    "python": {"suffix": ".py", "checks": ("python_compile",), "trial": "python_run", "interpreter": "python3"},
    "bash": {"suffix": ".sh", "checks": ("bash_syntax",), "trial": "", "interpreter": "bash"},
    "powershell": {"suffix": ".ps1", "checks": ("powershell_syntax",), "trial": "", "interpreter": "pwsh -NoProfile -NonInteractive -File"},
}
OUTPUT_CLIP = 4000


def _folder(project: str, create: bool):
    name = project if project.startswith(PREFIX) else PREFIX + project
    folder = workspace.project_dir(name, must_exist=False)
    if create:
        folder.mkdir(parents=True, exist_ok=True)
    return folder


def _spec(kind: str, filename: str) -> dict:
    spec = KINDS.get(kind)
    if spec is None or not filename.endswith(spec["suffix"]):
        raise DevError("remote.invalid.kind")
    return spec


async def verify(project: str, kind: str, filename: str, trial_run: bool = False) -> dict:
    spec = _spec(kind, filename)
    folder = _folder(project, create=False)
    path = workspace.safe_path(folder, filename)
    if not path.is_file():
        raise DevError("remote.script_missing")
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    checks, skipped = [], []
    for check in (*spec["checks"], *((spec["trial"],) if trial_run and spec["trial"] else ())):
        try:
            code, output = await runner.run(check, folder, filename)
        except DevError as exc:
            skipped.append({"check": check, "reason": str(exc)})
            continue
        checks.append({"check": check, "exit_code": code, "output": output[-OUTPUT_CLIP:]})
    verified = bool(checks) and not skipped and all(c["exit_code"] == 0 for c in checks)
    return {"verified": verified, "sha256": digest, "checks": checks, "skipped": skipped}


async def forge(project: str, kind: str, filename: str, content: str, trial_run: bool = False) -> dict:
    spec = _spec(kind, filename)
    folder = _folder(project, create=True)
    workspace.write(folder, filename, content)
    report = await verify(project, kind, filename, trial_run)
    return {"project": folder.name, "file": filename, "interpreter": spec["interpreter"], **report}


async def deliver(project: str, kind: str, filename: str, credential: str, host: str, user: str, remote_dir: str = "/tmp", port: int = 22, channel: str = "ssh", dry_run: bool = False) -> dict:
    spec = _spec(kind, filename)
    folder = _folder(project, create=False)
    content = workspace.read(folder, filename)
    report = await verify(project, kind, filename)
    if not report["verified"]:
        return {"status": "blocked", "code": "remote.unverified", **report}
    floor = str(executor.native("remote_classify")(content))
    if channel == "winrm":
        if kind != "powershell":
            raise ValueError("remote.invalid.channel")
        outcome = await executor.execute(credential, host, user, content, port or 5986, dry_run=dry_run, channel="winrm", min_effect=floor)
        return {**outcome, "verification": report}
    remote_dir = remote_dir.rstrip("/") or "/"
    remote = f"{remote_dir}/{filename}" if remote_dir != "/" else f"/{filename}"
    ssh_work = ssh.WORK
    ssh_work.mkdir(parents=True, exist_ok=True)
    staged = ssh_work / f"{report['sha256'][:16]}-{filename}"
    staged.write_bytes((folder / filename).read_bytes())
    command = f"{spec['interpreter']} {shlex.quote(remote)}"
    outcome = await executor.execute(credential, host, user, command, port, dry_run=dry_run, min_effect=floor, upload={"local": staged.name, "remote": remote})
    return {**outcome, "verification": report}


__all__ = ["forge", "verify", "deliver", "KINDS"]
