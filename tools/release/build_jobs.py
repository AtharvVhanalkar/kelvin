import hashlib
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

PCB_LAYERS = "F.Cu,B.Cu,In1.Cu,F.SilkS,B.SilkS,F.Mask,F.Paste,Edge.Cuts,F.Fab,F.CrtYd"


@dataclass(frozen=True)
class Board:
    name: str
    pcb: str | None
    sch: str | None


TRAINING_BOARDS = [
    Board("pic_programmer", "pic_programmer.kicad_pcb", "pic_programmer.kicad_sch"),
    Board("video", "video.kicad_pcb", "video.kicad_sch"),
    Board("kit-dev-coldfire-xilinx_5213", "kit-dev-coldfire-xilinx_5213.kicad_pcb", "kit-dev-coldfire-xilinx_5213.kicad_sch"),
    Board("ecc83", "ecc83-pp_v2.kicad_pcb", "ecc83-pp_v2.kicad_sch"),
    Board("cm5_minima", "CM5_MINIMA_3.kicad_pcb", None),
    Board("royalblue54L_feather", "RoyalBlue54L-Feather.kicad_pcb", "RoyalBlue54L-Feather.kicad_sch"),
    Board("complex_hierarchy", "complex_hierarchy.kicad_pcb", "complex_hierarchy.kicad_sch"),
    Board("simulation", None, "amplifier-ac/amplifier-ac.kicad_sch"),
]

MEASURED_BOARDS = [
    Board("vme-wren", "vme-wren.kicad_pcb", "vme-wren.kicad_sch"),
    Board("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard.kicad_pcb", "jetson-agx-thor-baseboard.kicad_sch"),
    Board("interf_u", "interf_u.kicad_pcb", "interf_u.kicad_sch"),
    Board("openair-max", "One-Air-Max.kicad_pcb", "One-Air-Max.kicad_sch"),
    Board("tiny_tapeout", "tinytapeout-demo.kicad_pcb", "tinytapeout-demo.kicad_sch"),
    Board("stickhub", "StickHub.kicad_pcb", "StickHub.kicad_sch"),
    Board("multichannel", "multichannel_mixer.kicad_pcb", "multichannel_mixer.kicad_sch"),
]


@dataclass(frozen=True)
class Job:
    name: str
    kind: str
    args: tuple[str, ...]
    destructive: bool = False


JOBS = {
    "gerbers": Job("gerbers", "pcb", ("pcb", "export", "gerbers", "-o", "{o}/", "{p}")),
    "drill": Job("drill", "pcb", ("pcb", "export", "drill", "-o", "{o}/", "{p}")),
    "svg": Job("svg", "pcb", ("pcb", "export", "svg", "--mode-single", "-l", PCB_LAYERS, "-o", "{o}/a.svg", "{p}")),
    "pdf": Job("pdf", "pcb", ("pcb", "export", "pdf", "--mode-single", "-l", PCB_LAYERS, "-o", "{o}/a.pdf", "{p}")),
    "dxf": Job("dxf", "pcb", ("pcb", "export", "dxf", "--mode-single", "-l", PCB_LAYERS, "-o", "{o}/a.dxf", "{p}")),
    "pos": Job("pos", "pcb", ("pcb", "export", "pos", "-o", "{o}/a.pos", "{p}")),
    "step": Job("step", "pcb", ("pcb", "export", "step", "--board-only", "--include-tracks", "--include-pads", "--include-zones", "--include-silkscreen", "--force", "-o", "{o}/a.step", "{p}")),
    "drc": Job("drc", "pcb", ("pcb", "drc", "--format", "json", "--severity-all", "--all-track-errors", "-o", "{o}/a.json", "{p}")),
    "fill": Job("fill", "pcb", ("pcb", "drc", "--refill-zones", "--save-board", "--format", "json", "--severity-all", "-o", "{o}/a.json", "{p}"), True),
    "resave": Job("resave", "pcb", ("pcb", "upgrade", "--force", "{p}"), True),
    "ipc": Job("ipc", "pcb", ("pcb", "export", "ipc2581", "-o", "{o}/a.xml", "{p}")),
    "bom": Job("bom", "sch", ("sch", "export", "bom", "-o", "{o}/b.csv", "{p}")),
    "netlist": Job("netlist", "sch", ("sch", "export", "netlist", "-o", "{o}/a.net", "{p}")),
    "spdf": Job("spdf", "sch", ("sch", "export", "pdf", "-o", "{o}/a.pdf", "{p}")),
    "ssvg": Job("ssvg", "sch", ("sch", "export", "svg", "-o", "{o}", "{p}")),
    "erc": Job("erc", "sch", ("sch", "erc", "--format", "json", "--severity-all", "-o", "{o}/a.json", "{p}")),
}

PCB_JOB_NAMES = ["gerbers", "drill", "svg", "pdf", "dxf", "pos", "step", "drc", "fill", "resave", "ipc"]
SCH_JOB_NAMES = ["bom", "netlist", "spdf", "ssvg", "erc"]

DEFAULT_TIMING_ROWS = [
    ("vme-wren", "fill"),
    ("vme-wren", "drc"),
    ("vme-wren", "resave"),
    ("vme-wren", "gerbers"),
    ("jetson-agx-thor-baseboard", "fill"),
    ("jetson-agx-thor-baseboard", "drc"),
    ("jetson-agx-thor-baseboard", "gerbers"),
    ("jetson-agx-thor-baseboard", "step"),
    ("interf_u", "fill"),
    ("interf_u", "drc"),
    ("interf_u", "svg"),
    ("tiny_tapeout", "fill"),
    ("tiny_tapeout", "drc"),
    ("tiny_tapeout", "svg"),
    ("vme-wren", "netlist"),
    ("jetson-agx-thor-baseboard", "ssvg"),
]

_UUID = re.compile(rb"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}|NOREF_[0-9a-fA-F]{8}")
_DATE = re.compile(
    rb"\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:[+-]\d\d:?\d\d|Z)?"
    rb"|\d{4}/\d\d/\d\d \d\d:\d\d:\d\d"
    rb"|D:\d{14}"
    rb"|\d{4}-\d\d-\d\d"
    rb"|\d\d/\d\d/\d{4}"
    rb"|\d\d:\d\d:\d\d"
)
_DURATION = re.compile(rb"\d+\.\d+ ?(ms|s|seconds)\b")


def normalize(data: bytes, replacements=()) -> bytes:
    for old, new in replacements:
        old_b = old.encode()
        if old_b:
            data = data.replace(old_b, new.encode())
    seen = {}

    def uuid(match):
        key = match.group(0)
        if key not in seen:
            seen[key] = b"u%d" % len(seen)
        return seen[key]

    data = _UUID.sub(uuid, data)
    data = _DURATION.sub(b"T", data)
    return _DATE.sub(b"@", data)


def digest_bytes(data: bytes, replacements=()) -> str:
    return hashlib.sha256(normalize(data, replacements)).hexdigest()


def digest_tree(root: Path, replacements=()) -> dict[str, str]:
    if not root.exists():
        return {}
    result = {}
    for file in sorted(root.rglob("*")):
        if file.is_file():
            result[file.relative_to(root).as_posix()] = digest_bytes(file.read_bytes(), replacements)
    return result


def _windows_run(argv, cwd, env, stdout_path, stderr_path, timeout):
    import ctypes
    from ctypes import wintypes

    class ProcessMemoryCounters(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
        ]

    class FileTime(ctypes.Structure):
        _fields_ = [("low", wintypes.DWORD), ("high", wintypes.DWORD)]

    def to_seconds(ft):
        return (ft.high << 32 | ft.low) / 1e7

    kernel32 = ctypes.windll.kernel32
    psapi = ctypes.windll.psapi
    kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel32.OpenProcess.restype = wintypes.HANDLE
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(FileTime)] * 4
    kernel32.GetProcessTimes.restype = wintypes.BOOL
    psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(ProcessMemoryCounters), wintypes.DWORD]
    psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
    start = time.perf_counter()
    with open(stdout_path, "wb") as out, open(stderr_path, "wb") as err:
        process = subprocess.Popen(
            argv, cwd=str(cwd) if cwd else None, env=env,
            stdin=subprocess.DEVNULL, stdout=out, stderr=err,
            creationflags=0x08000000,
        )
        handle = kernel32.OpenProcess(0x0400 | 0x0010, False, process.pid)
        timed_out = False
        try:
            rc = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            process.kill()
            rc = process.wait()
            timed_out = True
        wall = time.perf_counter() - start
        peak = 0
        cpu = 0.0
        try:
            pmc = ProcessMemoryCounters()
            pmc.cb = ctypes.sizeof(pmc)
            if handle and psapi.GetProcessMemoryInfo(handle, ctypes.byref(pmc), pmc.cb):
                peak = int(pmc.PeakWorkingSetSize)
            creation, exit_time, kernel, user = FileTime(), FileTime(), FileTime(), FileTime()
            if handle and kernel32.GetProcessTimes(handle, ctypes.byref(creation), ctypes.byref(exit_time), ctypes.byref(kernel), ctypes.byref(user)):
                cpu = to_seconds(kernel) + to_seconds(user)
        except Exception:
            pass
        finally:
            if handle:
                kernel32.CloseHandle(handle)
    return {"rc": rc, "timed_out": timed_out, "wall_s": wall, "cpu_s": cpu, "peak_bytes": peak}


def _unix_run(argv, cwd, env, stdout_path, stderr_path, timeout):
    start = time.perf_counter()
    pid = os.fork()
    if pid == 0:
        try:
            os.setsid()
            if cwd:
                os.chdir(cwd)
            fd_in = os.open(os.devnull, os.O_RDONLY)
            fd_out = os.open(str(stdout_path), os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
            fd_err = os.open(str(stderr_path), os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
            os.dup2(fd_in, 0)
            os.dup2(fd_out, 1)
            os.dup2(fd_err, 2)
            os.execvpe(argv[0], argv, env)
        except BaseException as error:
            try:
                os.write(2, f"exec failed: {error}\n".encode())
            except OSError:
                pass
            os._exit(127)
    timed_out = False
    while True:
        done, status, usage = os.wait4(pid, os.WNOHANG)
        if done == pid:
            break
        if time.perf_counter() - start > timeout:
            timed_out = True
            for killer in (lambda: os.killpg(pid, signal.SIGKILL), lambda: os.kill(pid, signal.SIGKILL)):
                try:
                    killer()
                except OSError:
                    pass
            done, status, usage = os.wait4(pid, 0)
            break
        time.sleep(0.005)
    wall = time.perf_counter() - start
    rc = os.waitstatus_to_exitcode(status)
    cpu = usage.ru_utime + usage.ru_stime
    peak = usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024
    return {"rc": rc, "timed_out": timed_out, "wall_s": wall, "cpu_s": cpu, "peak_bytes": int(peak)}


def run_process(argv, cwd, env, stdout_path, stderr_path, timeout=600):
    if os.name == "nt":
        return _windows_run(argv, cwd, env, stdout_path, stderr_path, timeout)
    return _unix_run(argv, cwd, env, stdout_path, stderr_path, timeout)


def clean_dir(path: Path):
    if path.exists():
        shutil.rmtree(path, ignore_errors=True)
    path.mkdir(parents=True, exist_ok=True)


def copy_project(source_dir: Path, destination: Path):
    clean_dir(destination)
    shutil.copytree(source_dir, destination, dirs_exist_ok=True)


def project_for_job(job: Job, board: Board, demo_root: Path, work_dir: Path, replacements: list):
    demo_dir = demo_root / board.name
    if job.kind == "pcb":
        source = demo_dir / board.pcb
        if job.destructive:
            copy_dir = work_dir / "project"
            copy_project(demo_dir, copy_dir)
            target = copy_dir / board.pcb
            replacements.extend([(str(copy_dir), "<PROJECT>"), (copy_dir.as_posix(), "<PROJECT>")])
            return target, copy_dir / board.pcb
        return source, None
    return demo_dir / board.sch, None


def run_job(binary: str | Path, job: Job, board: Board, demo_root: Path, work_dir: Path, env: dict, timeout=300, keep=False):
    clean_dir(work_dir)
    out_dir = work_dir / "out"
    out_dir.mkdir(parents=True)
    stdout_path = work_dir / "stdout.txt"
    stderr_path = work_dir / "stderr.txt"
    replacements = [
        (str(work_dir), "<WORK>"),
        (work_dir.as_posix(), "<WORK>"),
        (str(out_dir), "<OUT>"),
        (out_dir.as_posix(), "<OUT>"),
        (str(demo_root), "<DEMOS>"),
        (demo_root.as_posix(), "<DEMOS>"),
        (str(Path(binary)), "<BINARY>"),
        (Path(binary).as_posix(), "<BINARY>"),
    ]
    target, saved_target = project_for_job(job, board, demo_root, work_dir, replacements)
    argv = [str(binary)] + [
        token.replace("{o}", str(out_dir) if os.name != "nt" else out_dir.as_posix())
             .replace("{p}", str(target) if os.name != "nt" else target.as_posix())
        for token in job.args
    ]
    result = run_process(argv, work_dir, env, stdout_path, stderr_path, timeout=timeout)
    digest = digest_tree(out_dir, replacements)
    if saved_target is not None and saved_target.exists():
        digest["saved/" + saved_target.name] = digest_bytes(saved_target.read_bytes(), replacements)
    stdout = stdout_path.read_bytes()
    stderr = stderr_path.read_bytes()
    result["dirs"] = digest
    result["stdout"] = digest_bytes(stdout, replacements)
    result["stderr"] = digest_bytes(stderr, replacements)
    result["stdout_tail"] = normalize(stdout[-2000:], replacements).decode(errors="replace")
    result["stderr_tail"] = normalize(stderr[-2000:], replacements).decode(errors="replace")
    if not keep:
        shutil.rmtree(work_dir, ignore_errors=True)
    return result


def run_app_snapshot(app_binary: str | Path, board: Board, demo_root: Path, work_dir: Path, env: dict, timeout=300, keep=False):
    clean_dir(work_dir)
    out_png = work_dir / "app.png"
    demo_dir = demo_root / board.name
    proj = demo_dir / (board.pcb[:-len(".kicad_pcb")] + ".kicad_pro") if board.pcb else None
    if proj is None or not proj.exists():
        if board.sch:
            proj = demo_dir / (board.sch[:-len(".kicad_sch")] + ".kicad_pro")
        else:
            return None
    if not proj.exists():
        return None
    project_dir = work_dir / "project"
    copy_project(demo_dir, project_dir)
    proj = project_dir / proj.name
    stdout_path = work_dir / "stdout.txt"
    stderr_path = work_dir / "stderr.txt"
    argv = [str(app_binary), "--at", "3", str(proj), "--size", "1440x900", "--scale", "1", "--snap", str(out_png)]
    if sys.platform.startswith("linux"):
        argv = ["xvfb-run", "-a"] + argv
    result = run_process(argv, work_dir, env, stdout_path, stderr_path, timeout=timeout)
    stderr_bytes = stderr_path.read_bytes()
    result["png_exists"] = out_png.exists() and out_png.stat().st_size > 0
    result["png_bytes"] = out_png.stat().st_size if out_png.exists() else 0
    result["png_sha256"] = hashlib.sha256(out_png.read_bytes()).hexdigest() if out_png.exists() else None
    result["opened"] = b" opened: " in stderr_bytes
    result["stdout_tail"] = stdout_path.read_bytes()[-2000:].decode(errors="replace")
    result["stderr_tail"] = stderr_bytes[-4000:].decode(errors="replace")
    if not keep:
        shutil.rmtree(work_dir, ignore_errors=True)
    return result


def variant_env(base_env: dict, home: Path, cache: Path) -> dict:
    env = dict(base_env)
    home.mkdir(parents=True, exist_ok=True)
    cache.mkdir(parents=True, exist_ok=True)
    env["HOME"] = str(home)
    env["USERPROFILE"] = str(home)
    env["APPDATA"] = str(home)
    env["LOCALAPPDATA"] = str(home)
    env["XDG_CONFIG_HOME"] = str(home / ".config")
    env["XDG_CACHE_HOME"] = str(home / ".cache")
    env["KELVIN_CACHE_DIR"] = str(cache)
    env["KELVIN_KICAD_CONFIG"] = str(home / "kicad-config")
    env["KELVIN_OFFLINE"] = "1"
    return env
