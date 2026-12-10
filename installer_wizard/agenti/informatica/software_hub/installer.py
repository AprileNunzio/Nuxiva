import asyncio
import os
import re
import shutil
import subprocess

from agenti.software_hub import catalog, policy

TIMEOUT = 1800
HEAVY_DISK_MB = 1000
HEAVY_RAM_MB = 4096
STATE_TAIL = 800


ENV = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "DEBIAN_FRONTEND": "noninteractive", "LANG": "C.UTF-8"}


def installed_packages(packages: list[str]) -> set[str]:
    tool = shutil.which("dpkg-query")
    if tool is None or not packages:
        return set()
    done = subprocess.run([tool, "-W", "-f", "${Package} ${db:Status-Abbrev}\\n", "--", *packages], capture_output=True, text=True, timeout=30, env=ENV, check=False)
    return {line.split()[0] for line in done.stdout.splitlines() if len(line.split()) == 2 and line.split()[1].startswith("ii")}


def candidate(package: str) -> str:
    tool = shutil.which("apt-cache")
    if tool is None:
        return ""
    done = subprocess.run([tool, "policy", "--", package], capture_output=True, text=True, timeout=30, env=ENV, check=False)
    found = re.search(r"Candidate:\s*(\S+)", done.stdout)
    return found.group(1) if found and found.group(1) != "(none)" else ""


def plan(app_id: str, check_available: bool = False) -> dict:
    app = catalog.get(app_id)
    need = policy.resources(app["requires"])
    open_source = policy.open_license(app["license"])
    package = app["install"]["package"]
    installed = package in installed_packages([package]) or shutil.which(app["binary"]) is not None
    version = candidate(package) if check_available else ""
    blockers = []
    if check_available and not installed and shutil.which("apt-cache") and not version:
        blockers.append("package_unavailable")
    if not open_source:
        blockers.append("license_not_open")
    if not need["enough_disk"]:
        blockers.append("not_enough_disk")
    if not need["enough_ram"]:
        blockers.append("not_enough_ram")
    return {"id": app["id"], "name": app["name"], "license": app["license"], "open_source": open_source, "installed": installed,
            "resources": need, "method": app["install"]["method"], "package": app["install"]["package"],
            "installable": not blockers, "blockers": blockers, "usage": app.get("usage", ""), "example": app.get("example", ""),
            "category": app.get("category", ""), "summary": app.get("summary", ""), "guide": app.get("guide", ""), "homepage": app.get("homepage", ""),
            "dependencies": app.get("dependencies", []), "version": version, "scriptable": "drive" in app,
            "heavy": app["requires"].get("disk_mb", 0) >= HEAVY_DISK_MB or app["requires"].get("ram_mb", 0) >= HEAVY_RAM_MB,
            "verification": "apt-signed"}


def _command(package: str, verb: str = "install") -> list[str]:
    base = ["apt-get", verb, "-y", "--no-install-recommends", "--", package] if verb == "install" else ["apt-get", verb, "-y", "--", package]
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
    process = await asyncio.create_subprocess_exec(*command, env=ENV, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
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
    done = process.returncode == 0 and (shutil.which(catalog.get(app_id)["binary"]) is not None or report["package"] in installed_packages([report["package"]]))
    return {**report, "status": "installed" if done else "failed", "installed": done, "log_tail": tail}


async def remove(app_id: str) -> dict:
    report = plan(app_id)
    if not report["installed"]:
        return {**report, "status": "not_installed"}
    command = _command(report["package"], "remove")
    if not command:
        return {**report, "status": "permission_denied", "manual_command": f"apt-get remove -y -- {report['package']}"}
    process = await asyncio.create_subprocess_exec(*command, env=ENV, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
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
    gone = process.returncode == 0 and report["package"] not in installed_packages([report["package"]])
    return {**report, "status": "removed" if gone else "failed", "installed": not gone, "log_tail": out.decode("utf-8", "replace")[-STATE_TAIL:]}
