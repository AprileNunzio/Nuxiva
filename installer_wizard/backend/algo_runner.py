from __future__ import annotations

import importlib.util
import json
import os
import resource
import sys

MEMORY_LIMIT = 2 * 1024 * 1024 * 1024
OPEN_FILES_LIMIT = 128
MAX_OUTPUT = 1024 * 1024

BANNED_MODULES = frozenset({"subprocess", "ctypes", "_ctypes", "shutil", "pty", "fcntl", "multiprocessing", "_posixsubprocess", "pickle", "marshal"})
NET_MODULES = frozenset({"socket", "_socket", "urllib", "http", "ftplib", "smtplib", "ssl", "_ssl", "requests", "httpx", "asyncio"})
ALWAYS_DENIED = frozenset({
    "subprocess.Popen", "os.system", "os.exec", "os.fork", "os.forkpty", "os.posix_spawn", "os.spawn",
    "ctypes.dlopen", "ctypes.dlsym", "ctypes.cdata", "ctypes.addressof", "os.remove", "os.rename",
    "os.rmdir", "os.mkdir", "os.chmod", "os.chown", "os.symlink", "os.link", "os.truncate", "os.putenv",
    "os.unsetenv", "os.chdir", "os.chroot", "os.kill", "os.killpg", "os.setuid", "os.setgid", "os.ptrace",
    "shutil.rmtree", "shutil.copyfile", "shutil.move", "shutil.copytree", "shutil.unpack_archive",
    "sys.settrace", "sys.setprofile",
})
NET_EVENTS = ("socket.",)
NET_NAME_EVENTS = frozenset({"socket.getaddrinfo", "socket.gethostbyname", "socket.gethostbyname_ex"})
NET_OPEN_EVENTS = frozenset({"socket.__new__", "socket.getservbyname", "socket.getservbyport"})
ALLOWED_PORTS = frozenset({443, 8443})
WRITE_FLAGS = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_APPEND | os.O_TRUNC


def _limit(kind: int, value: int) -> None:
    try:
        resource.setrlimit(kind, (value, value))
    except (ValueError, OSError):
        pass


def _install_limits(cpu_seconds: int) -> None:
    _limit(resource.RLIMIT_AS, MEMORY_LIMIT)
    _limit(resource.RLIMIT_CPU, max(1, cpu_seconds))
    _limit(resource.RLIMIT_NOFILE, OPEN_FILES_LIMIT)
    _limit(resource.RLIMIT_CORE, 0)
    _limit(resource.RLIMIT_FSIZE, 0)


def _install_hook(allowed: dict[str, list[str]]) -> None:
    allow_network = bool(allowed)
    allowed_ips = {ip for ips in allowed.values() for ip in ips}
    banned = BANNED_MODULES if allow_network else BANNED_MODULES | NET_MODULES

    def hook(event: str, args: tuple) -> None:
        if event == "import":
            root = str(args[0]).split(".", 1)[0]
            if root in banned:
                raise PermissionError(f"forbidden_import:{root}")
            return
        if event in ALWAYS_DENIED:
            raise PermissionError(f"forbidden_operation:{event}")
        if event.startswith(NET_EVENTS):
            if not allow_network or event in NET_OPEN_EVENTS:
                if not allow_network:
                    raise PermissionError(f"forbidden_operation:{event}")
                return
            if event in NET_NAME_EVENTS:
                host = args[0].decode() if isinstance(args[0], bytes) else args[0]
                if str(host).lower().rstrip(".") not in allowed:
                    raise PermissionError("forbidden_host")
                return
            if event == "socket.connect":
                address = args[1]
                if not isinstance(address, tuple) or str(address[0]) not in allowed_ips or int(address[1]) not in ALLOWED_PORTS:
                    raise PermissionError("forbidden_address")
                return
            raise PermissionError(f"forbidden_operation:{event}")
        if event == "open":
            mode = args[1] if len(args) > 1 else None
            flags = args[2] if len(args) > 2 and isinstance(args[2], int) else 0
            if (isinstance(mode, str) and any(c in mode for c in "wax+")) or flags & WRITE_FLAGS:
                raise PermissionError("forbidden_operation:open_write")

    sys.addaudithook(hook)


def main() -> int:
    file_path, func_name, cpu_seconds = sys.argv[1], sys.argv[2], int(sys.argv[4])
    allowed = json.loads(sys.argv[5]) if sys.argv[3] == "1" else {}
    out = os.fdopen(os.dup(1), "w", encoding="utf-8")
    sys.stdout = sys.stderr
    payload = json.loads(sys.stdin.read())
    _install_limits(cpu_seconds)
    _install_hook(allowed)
    try:
        spec = importlib.util.spec_from_file_location("nx_algo_isolated", file_path)
        if spec is None or spec.loader is None:
            raise RuntimeError("module_load_failed")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        fn = getattr(module, func_name, None)
        if not callable(fn):
            raise RuntimeError(f"missing_entrypoint:{func_name}")
        result = fn(payload)
        if not isinstance(result, dict):
            raise RuntimeError("invalid_output_type:expected_dict")
        encoded = json.dumps({"ok": True, "result": result})
    except BaseException as exc:
        encoded = json.dumps({"ok": False, "error": f"{type(exc).__name__}:{str(exc)[:200]}"})
    if len(encoded) > MAX_OUTPUT:
        encoded = json.dumps({"ok": False, "error": "output_too_large"})
    out.write(encoded)
    out.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
