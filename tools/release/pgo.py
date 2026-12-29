#!/usr/bin/env python3
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_jobs import (
    JOBS, PCB_JOB_NAMES, SCH_JOB_NAMES, TRAINING_BOARDS,
    run_app_snapshot, run_job, variant_env,
)

SCHEMA = 1
FINGERPRINT_PATHS = ["Cargo.toml", "Cargo.lock", "crates", "vendor", "build", "assets", ".cargo/config.toml"]
TRAINING_APP_BOARDS = ["pic_programmer", "video", "ecc83"]


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def run_checked(argv, cwd=None, env=None, capture=True, timeout=None):
    return subprocess.run(argv, cwd=str(cwd) if cwd else None, env=env, check=True,
                          capture_output=capture, text=True, timeout=timeout)


def rustc_version(rustc="rustc"):
    return run_checked([rustc, "-vV"]).stdout.strip()


def host_triple(info: str) -> str:
    for line in info.splitlines():
        if line.startswith("host: "):
            return line.split(": ", 1)[1].strip()
    raise SystemExit("pgo: rustc -vV has no host line")


def source_fingerprint(root: Path) -> str:
    hasher = hashlib.sha256()
    files = []
    for relative in FINGERPRINT_PATHS:
        path = root / relative
        if path.is_file():
            files.append((relative, path))
        elif path.is_dir():
            for child in path.rglob("*"):
                if child.is_file():
                    files.append((child.relative_to(root).as_posix(), child))
    files.sort(key=lambda item: item[0])
    for relative, path in files:
        hasher.update(relative.encode("utf-8"))
        hasher.update(b"\0")
        hasher.update(path.read_bytes())
        hasher.update(b"\0")
    return hasher.hexdigest()


def find_llvm_profdata(rustc="rustc"):
    sysroot = run_checked([rustc, "--print", "sysroot"]).stdout.strip()
    info = rustc_version(rustc)
    triple = host_triple(info)
    suffix = ".exe" if os.name == "nt" else ""
    candidates = [
        Path(sysroot) / "lib" / "rustlib" / triple / "bin" / f"llvm-profdata{suffix}",
        Path(sysroot) / "lib" / "rustlib" / f"x86_64-unknown-linux-gnu" / "bin" / "llvm-profdata",
    ]
    found = shutil.which("llvm-profdata")
    if found:
        candidates.append(Path(found))
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise SystemExit(
        "pgo: llvm-profdata not found; install it with `rustup component add llvm-tools-preview --toolchain stable`"
    )


def profile_paths(profile_dir: Path, triple: str):
    return profile_dir / f"{triple}.profdata", profile_dir / f"{triple}.json"


def verify(root: Path, profile_dir: Path, triple: str, rustc: str, verbose: bool = True):
    profile, manifest_path = profile_paths(profile_dir, triple)
    if not profile.is_file():
        return False, f"PGO profile missing for {triple}: {profile}\nTrain it on this source tree with `python3 tools/release/pgo.py train --demos <kicad/demos> --work <dir>` before releasing."
    if not manifest_path.is_file():
        return False, f"PGO manifest missing for {triple}: {manifest_path}\nRetrain the profile with `python3 tools/release/pgo.py train`."
    try:
        manifest = json.loads(manifest_path.read_text())
    except Exception as error:
        return False, f"PGO manifest unreadable for {triple}: {manifest_path}: {error}"
    if manifest.get("schema") != SCHEMA:
        return False, f"PGO manifest schema changed for {triple}; retrain the profile."
    if manifest.get("target") != triple:
        return False, f"PGO profile target is {manifest.get('target')}, expected {triple}; retrain the profile."
    current_rustc = rustc_version(rustc)
    if manifest.get("rustc") != current_rustc:
        return False, (
            f"PGO profile is stale for {triple}: trained with a different rustc.\n"
            f"profile: {manifest.get('rustc', '').splitlines()[0] if manifest.get('rustc') else '?'}\n"
            f"current: {current_rustc.splitlines()[0]}\nRetrain the profile with `python3 tools/release/pgo.py train`."
        )
    current_source = source_fingerprint(root)
    if manifest.get("source_sha256") != current_source:
        return False, (
            f"PGO profile is stale for {triple}: source changed since training.\n"
            f"profile source: {manifest.get('source_sha256', '?')[:16]}\n"
            f"current source: {current_source[:16]}\nRetrain the profile with `python3 tools/release/pgo.py train`."
        )
    data = profile.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != manifest.get("profile_sha256") or len(data) != manifest.get("profile_bytes"):
        return False, (
            f"PGO profile is stale or corrupt for {triple}: {profile} does not match its manifest.\n"
            "Retrain the profile with `python3 tools/release/pgo.py train`."
        )
    if len(data) < 1024:
        return False, f"PGO profile for {triple} is too small ({len(data)} bytes); retrain it."
    if verbose:
        print(f"PGO profile ok: {profile} ({len(data)} bytes, source {current_source[:16]}, functions {manifest.get('functions', '?')})", file=sys.stderr)
    return True, ""


def command_check(args):
    root = Path(args.root).resolve() if args.root else repo_root()
    profile_dir = Path(args.profile_dir).resolve() if args.profile_dir else root / "tools" / "release" / "pgo"
    rustc = args.rustc
    info = rustc_version(rustc)
    triple = args.target or host_triple(info)
    ok, message = verify(root, profile_dir, triple, rustc, verbose=not args.quiet)
    if not ok:
        print(message, file=sys.stderr)
        return 1
    return 0


def command_flags(args):
    root = Path(args.root).resolve() if args.root else repo_root()
    profile_dir = Path(args.profile_dir).resolve() if args.profile_dir else root / "tools" / "release" / "pgo"
    rustc = args.rustc
    info = rustc_version(rustc)
    triple = args.target or host_triple(info)
    ok, message = verify(root, profile_dir, triple, rustc, verbose=True)
    if not ok:
        print(message, file=sys.stderr)
        return 1
    profile, _ = profile_paths(profile_dir, triple)
    print(f"-Cprofile-use={profile.as_posix()}")
    return 0


def command_train(args):
    root = Path(args.root).resolve() if args.root else repo_root()
    profile_dir = Path(args.profile_dir).resolve() if args.profile_dir else root / "tools" / "release" / "pgo"
    demos = Path(args.demos).resolve()
    work = Path(args.work).resolve()
    rustc = args.rustc
    cargo = args.cargo
    info = rustc_version(rustc)
    triple = args.target or host_triple(info)
    if not demos.is_dir():
        print(f"pgo: demos directory not found: {demos}", file=sys.stderr)
        return 1
    profraw_dir = work / "profraw"
    if profraw_dir.exists():
        shutil.rmtree(profraw_dir)
    profraw_dir.mkdir(parents=True)
    target_dir = work / "target-instrumented"
    extra = os.environ.get("RUSTFLAGS", "").strip()
    flags = (extra + " " if extra else "") + f"-Cprofile-generate={profraw_dir.as_posix()}"
    build_env = dict(os.environ)
    build_env["RUSTFLAGS"] = flags
    build_env["CARGO_TARGET_DIR"] = str(target_dir)
    build_env["CARGO_INCREMENTAL"] = "0"
    build_env["CARGO_PROFILE_RELEASE_LTO"] = os.environ.get("KELVIN_PGO_TRAIN_LTO", "thin")
    build_env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"] = os.environ.get("KELVIN_PGO_TRAIN_CGU", "16")
    started = time.time()
    print(f"pgo: building instrumented kelvin and kelvin-app for {triple} with `{flags}`", file=sys.stderr, flush=True)
    build = subprocess.run(
        [cargo, "build", "--release", "--locked", "--target", triple,
         "-p", "kelvin-cli", "-p", "kelvin-app", "--bin", "kelvin", "--bin", "kelvin-app"],
        cwd=str(root), env=build_env,
    )
    if build.returncode != 0:
        print("pgo: instrumented build failed", file=sys.stderr)
        return 1
    build_seconds = time.time() - started
    print(f"pgo: instrumented build took {build_seconds:.0f} s", file=sys.stderr, flush=True)
    suffix = ".exe" if os.name == "nt" else ""
    binary_dir = target_dir / triple / "release"
    kelvin = binary_dir / f"kelvin{suffix}"
    app = binary_dir / f"kelvin-app{suffix}"
    if not kelvin.is_file() or not app.is_file():
        print(f"pgo: instrumented binaries not found under {binary_dir}", file=sys.stderr)
        return 1
    base_env = variant_env(dict(os.environ), work / "home", work / "cache")
    cli_profile_env = dict(base_env, LLVM_PROFILE_FILE=str(profraw_dir / "kelvin-%p-%m.profraw"))
    app_profile_env = dict(base_env, LLVM_PROFILE_FILE=str(profraw_dir / "kelvin-app-%p-%m.profraw"))
    cli_runs = 0
    cli_ok = 0
    for board in TRAINING_BOARDS:
        job_names = []
        if board.pcb:
            job_names.extend(PCB_JOB_NAMES)
        if board.sch:
            job_names.extend(SCH_JOB_NAMES)
        for job_name in job_names:
            job = JOBS[job_name]
            run_dir = work / "train" / board.name / job_name / "kelvin"
            result = run_job(kelvin, job, board, demos, run_dir, cli_profile_env, timeout=args.job_timeout)
            cli_runs += 1
            if not result["timed_out"] and result["rc"] == 0:
                cli_ok += 1
            if result["timed_out"]:
                print(f"pgo: training timeout: kelvin {job_name} on {board.name}", file=sys.stderr, flush=True)
        print(f"pgo: trained kelvin on {board.name}", file=sys.stderr, flush=True)
    version_run = subprocess.run([str(app), "--version"], cwd=str(work), env=app_profile_env, capture_output=True, text=True, timeout=120)
    app_success = 0
    app_total = 0
    board_map = {b.name: b for b in TRAINING_BOARDS}
    for board_name in TRAINING_APP_BOARDS:
        board = board_map.get(board_name)
        if board is None or not board.pcb:
            continue
        app_total += 1
        result = run_app_snapshot(app, board, demos, work / "train-app" / board.name, app_profile_env, timeout=args.app_timeout)
        if result is not None and result["png_exists"]:
            app_success += 1
            print(f"pgo: trained kelvin-app snapshot on {board.name} ({result['wall_s']:.1f} s)", file=sys.stderr, flush=True)
        else:
            tail = result["stderr_tail"][-600:] if result else "no project"
            print(f"pgo: kelvin-app snapshot failed on {board.name}: {tail}", file=sys.stderr, flush=True)
    if app_success == 0:
        print("pgo: kelvin-app training ran no successful snapshot; the profile would not cover the app", file=sys.stderr)
        return 1
    profraws = sorted(profraw_dir.glob("*.profraw"))
    if not profraws:
        print(f"pgo: no .profraw files were written to {profraw_dir}", file=sys.stderr)
        return 1
    profdata_tool = find_llvm_profdata(rustc)
    merged = work / f"{triple}.profdata"
    print(f"pgo: merging {len(profraws)} profile files with {profdata_tool}", file=sys.stderr, flush=True)
    merge = subprocess.run(
        [str(profdata_tool), "merge", "-sparse", "-o", str(merged)] + [str(p) for p in profraws],
        capture_output=True, text=True,
    )
    if merge.returncode != 0:
        print(f"pgo: llvm-profdata merge failed: {merge.stderr}", file=sys.stderr)
        return 1
    show = subprocess.run([str(profdata_tool), "show", str(merged)], capture_output=True, text=True)
    functions = 0
    for line in show.stdout.splitlines():
        if line.startswith("Total functions:"):
            try:
                functions = int(line.split(":", 1)[1].strip())
            except ValueError:
                pass
    if functions <= 0:
        print(f"pgo: merged profile has no functions:\n{show.stdout[:1000]}\n{show.stderr[:1000]}", file=sys.stderr)
        return 1
    profile_dir.mkdir(parents=True, exist_ok=True)
    profile, manifest_path = profile_paths(profile_dir, triple)
    shutil.copyfile(merged, profile)
    data = profile.read_bytes()
    manifest = {
        "schema": SCHEMA,
        "target": triple,
        "rustc": info,
        "source_sha256": source_fingerprint(root),
        "profile_sha256": hashlib.sha256(data).hexdigest(),
        "profile_bytes": len(data),
        "functions": functions,
        "trained_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "training_boards": [b.name for b in TRAINING_BOARDS],
        "cli_runs": cli_runs,
        "cli_ok": cli_ok,
        "app_snapshots": app_success,
        "app_snapshots_attempted": app_total,
        "instrumented_build_seconds": round(build_seconds, 1),
        "instrumented_lto": build_env["CARGO_PROFILE_RELEASE_LTO"],
        "instrumented_codegen_units": int(build_env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"]),
        "instrumented_kelvin_bytes": kelvin.stat().st_size,
        "instrumented_kelvin_app_bytes": app.stat().st_size,
    }
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"pgo: wrote {profile} ({len(data)} bytes, {functions} functions)", file=sys.stderr, flush=True)
    print(f"pgo: wrote {manifest_path}", file=sys.stderr, flush=True)
    return 0


def main():
    parser = argparse.ArgumentParser(description="Check, flag and train Kelvin PGO profiles.")
    sub = parser.add_subparsers(dest="command")
    common = dict()
    for name in ("check", "flags", "train"):
        p = sub.add_parser(name)
        p.add_argument("--root", help="repository root (default: this script's repository)")
        p.add_argument("--profile-dir", help="directory with <triple>.profdata and <triple>.json")
        p.add_argument("--target", help="target triple (default: rustc host)")
        p.add_argument("--rustc", default="rustc")
        p.add_argument("--quiet", action="store_true")
        if name == "train":
            p.add_argument("--cargo", default="cargo")
            p.add_argument("--demos", required=True)
            p.add_argument("--work", required=True)
            p.add_argument("--job-timeout", type=int, default=180)
            p.add_argument("--app-timeout", type=int, default=300)
    args = parser.parse_args()
    if args.command in (None, "check"):
        return command_check(args) if args.command else command_check(parser.parse_args(["check"]))
    if args.command == "flags":
        return command_flags(args)
    return command_train(args)


if __name__ == "__main__":
    raise SystemExit(main())
