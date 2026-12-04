import asyncio
import os
import shutil

from agenti.software_hub import catalog, policy

TIMEOUT = 1800
STATE_TAIL = 800


def plan(app_id: str) -> dict:
    app = catalog.get(app_id)
    need = policy.resources(app["requires"])
    open_source = policy.open_license(app["license"])
    installed = shutil.which(app["binary"]) is not None
    blockers = []
    if not open_source:
        blockers.append("license_not_open")
    if not need["enough_disk"]:
        blockers.append("not_enough_disk")
    if not need["enough_ram"]:
        blockers.append("not_enough_ram")
    return {"id": app["id"], "name": app["name"], "license": app["license"], "open_source": open_source, "installed": installed,
            "resources": need, "method": app["install"]["method"], "package": app["install"]["package"],
            "installable": not blockers, "blockers": blockers, "usage": app.get("usage", ""), "example": app.get("example", "")}


def _command(package: str) -> list[str]:
    base = ["apt-get", "install", "-y", "--no-install-recommends", package]
    if os.geteuid() == 0:
        return base
    sudo = shutil.which("sudo")
    return [sudo, "-n", *base] if sudo else []


async def install(app_id: str) -> dict:
    report = plan(app_id)
    if report["installed"]:
        return {**report, "status": "already_installed"}
    if not report["installable"]:
        return {**report, "status": "blocked"}
    command = _command(report["package"])
    if not command:
        return {**report, "status": "permission_denied", "manual_command": f"apt-get install -y --no-install-recommends {report['package']}"}
    env = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "DEBIAN_FRONTEND": "noninteractive", "LANG": "C.UTF-8"}
    process = await asyncio.create_subprocess_exec(*command, env=env, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
                                                   stdin=asyncio.subprocess.DEVNULL, start_new_session=True)
    try:
        out, _ = await asyncio.wait_for(process.communicate(), TIMEOUT)
    except TimeoutError:
        try:
            os.killpg(process.pid, 9)
        except ProcessLookupError:
            process.kill()
        await process.wait()
        return {**report, "status": "timeout"}
    tail = out.decode("utf-8", "replace")[-STATE_TAIL:]
    done = process.returncode == 0 and shutil.which(catalog.get(app_id)["binary"]) is not None
    return {**report, "status": "installed" if done else "failed", "installed": done, "log_tail": tail}
