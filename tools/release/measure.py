#!/usr/bin/env python3
import argparse
import hashlib
import json
import os
import shutil
import statistics
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_jobs import (
    DEFAULT_TIMING_ROWS, JOBS, MEASURED_BOARDS, PCB_JOB_NAMES, SCH_JOB_NAMES,
    TRAINING_BOARDS, digest_bytes, run_app_snapshot, run_job, variant_env,
)

ALL_BOARDS = TRAINING_BOARDS + MEASURED_BOARDS


def parse_binaries(values):
    result = []
    for value in values:
        name, path = value.split("=", 1)
        result.append((name, Path(path).resolve()))
    return result


def parse_envs(values):
    result = {}
    for value in values:
        name, spec = value.split("=", 1)
        overrides = {}
        for item in spec.split(","):
            if not item:
                continue
            key, val = item.split("=", 1)
            overrides[key] = val
        result[name] = overrides
    return result


def all_jobs_for(board, selected):
    names = []
    if board.pcb:
        names.extend(PCB_JOB_NAMES)
    if board.sch:
        names.extend(SCH_JOB_NAMES)
    if selected:
        names = [name for name in names if name in selected]
    return names


def signature(result):
    return {
        "rc": result["rc"],
        "timed_out": result["timed_out"],
        "stdout": result["stdout"],
        "stderr": result["stderr"],
        "dirs": result["dirs"],
    }


def differences(first, second):
    diff = []
    for key in ("timed_out", "rc", "stdout", "stderr"):
        if first[key] != second[key]:
            diff.append(key)
    files = sorted(set(first["dirs"]) | set(second["dirs"]))
    changed = [name for name in files if first["dirs"].get(name) != second["dirs"].get(name)]
    if changed:
        diff.append("files:" + ",".join(changed[:8]))
    return diff


def command_compare(args):
    binaries = parse_binaries(args.binary)
    baseline = args.baseline or binaries[0][0]
    demo_root = Path(args.demos).resolve()
    boards = MEASURED_BOARDS
    if args.boards:
        wanted = set(args.boards.split(","))
        boards = [b for b in ALL_BOARDS if b.name in wanted]
    selected_jobs = set(args.jobs.split(",")) if args.jobs else None
    work_root = Path(args.work).resolve() if args.work else Path("measure-work").resolve()
    compare_root = work_root / "compare"
    if compare_root.exists():
        shutil.rmtree(compare_root)
    compare_root.mkdir(parents=True)
    env_overrides = parse_envs(args.env)
    envs = {}
    for name, _ in binaries:
        env = variant_env(dict(os.environ), work_root / "home" / name, work_root / "cache" / name)
        env.update(env_overrides.get(name, {}))
        envs[name] = env
    failures = []
    noisy = []
    compared = 0
    by_job = {}
    base_signatures = {}
    baseline_failed = []
    for board in boards:
        for job_name in all_jobs_for(board, selected_jobs):
            job = JOBS[job_name]
            run_dirs = {}
            for name, binary in binaries:
                run_dir = compare_root / board.name / job_name / name
                run_dirs[name] = run_dir
                result = run_job(binary, job, board, demo_root, run_dir, envs[name], timeout=args.timeout)
                base_signatures[(board.name, job_name, name)] = signature(result)
                if name == baseline and (result["rc"] != 0 or result["timed_out"]):
                    baseline_failed.append({
                        "board": board.name, "job": job_name,
                        "rc": result["rc"], "timed_out": result["timed_out"],
                        "stderr": result["stderr_tail"][-300:],
                    })
            reference = base_signatures[(board.name, job_name, baseline)]
            for name, _ in binaries:
                if name == baseline:
                    continue
                compared += 1
                by_job[job_name] = by_job.get(job_name, 0) + 1
                current = base_signatures[(board.name, job_name, name)]
                if current == reference:
                    continue
                noisy_run = False
                for index in range(args.noisy_reruns):
                    rerun_dir = compare_root / board.name / job_name / f"{baseline}-repeat{index}"
                    rerun = run_job(binaries[[n for n, _ in binaries].index(baseline)][1], job, board, demo_root, rerun_dir, envs[baseline], timeout=args.timeout)
                    if signature(rerun) != reference:
                        noisy_run = True
                        break
                if noisy_run:
                    noisy.append({"board": board.name, "job": job_name, "variant": name, "kind": "noisy"})
                    print(f"noisy {board.name} {job_name} {name}", flush=True)
                else:
                    diff = differences(reference, current)
                    failures.append({"board": board.name, "job": job_name, "variant": name, "diff": diff})
                    print(f"DIFFERENT {board.name} {job_name} {name}: {diff}", flush=True)
    print(f"compared {compared} outputs on {len(boards)} boards, DIFFERENT {len(failures)}, noisy {len(noisy)}, baseline non-zero {len(baseline_failed)}; per job {by_job}", flush=True)
    for entry in baseline_failed:
        print(f"base-failed {entry['board']} {entry['job']} rc={entry['rc']} timed_out={entry['timed_out']} {entry['stderr'][-150:]!r}", flush=True)
    payload = {
        "mode": "compare",
        "baseline": baseline,
        "variants": [name for name, _ in binaries],
        "boards": [b.name for b in boards],
        "compared": compared,
        "different": failures,
        "noisy": noisy,
        "baseline_failed": baseline_failed,
        "by_job": by_job,
    }
    if args.out:
        Path(args.out).write_text(json.dumps(payload, indent=2))
    return 1 if failures else 0


def summarize(values):
    if not values:
        return {}
    return {
        "n": len(values),
        "min_s": min(values),
        "median_s": statistics.median(values),
        "max_s": max(values),
    }


def command_time(args):
    binaries = parse_binaries(args.binary)
    baseline = args.baseline or binaries[0][0]
    demo_root = Path(args.demos).resolve()
    env_overrides = parse_envs(args.env)
    board_map = {b.name: b for b in ALL_BOARDS}
    rows = DEFAULT_TIMING_ROWS
    if args.rows:
        rows = []
        for item in args.rows.split(","):
            board_name, job_name = item.split(":")
            rows.append((board_name, job_name))
    work_root = Path(args.work).resolve() if args.work else Path("measure-work").resolve()
    time_root = work_root / "time"
    if time_root.exists():
        shutil.rmtree(time_root)
    time_root.mkdir(parents=True)
    envs = {}
    for name, _ in binaries:
        env = variant_env(dict(os.environ), work_root / "home" / name, work_root / "cache" / name)
        env.update(env_overrides.get(name, {}))
        envs[name] = env
    binary_map = dict(binaries)
    results = []
    for board_name, job_name in rows:
        board = board_map[board_name]
        job = JOBS[job_name]
        row = {"board": board_name, "job": job_name, "variants": {}}
        samples = {name: [] for name, _ in binaries}
        for warm in range(args.warmups):
            for name, binary in binaries:
                run_job(binary, job, board, demo_root, time_root / board_name / job_name / name / f"warm{warm}", envs[name], timeout=args.timeout)
        for rep in range(args.reps):
            order = list(binaries)
            if rep % 2 == 1:
                order.reverse()
            for name, binary in order:
                result = run_job(binary, job, board, demo_root, time_root / board_name / job_name / name / f"rep{rep}", envs[name], timeout=args.timeout)
                output = hashlib.sha256(json.dumps(signature(result), sort_keys=True).encode()).hexdigest()
                samples[name].append({
                    "wall_s": result["wall_s"], "cpu_s": result["cpu_s"],
                    "peak_bytes": result["peak_bytes"], "rc": result["rc"], "timed_out": result["timed_out"],
                    "output": output,
                })
        for name, _ in binaries:
            entries = samples[name]
            row["variants"][name] = {
                "runs": entries,
                "wall": summarize([e["wall_s"] for e in entries if not e["timed_out"] and e["rc"] == 0]),
                "cpu": summarize([e["cpu_s"] for e in entries if not e["timed_out"] and e["rc"] == 0]),
                "peak_bytes_max": max([e["peak_bytes"] for e in entries], default=0),
                "peak_bytes_median": statistics.median([e["peak_bytes"] for e in entries]) if entries else 0,
                "statuses": sorted({("timeout" if e["timed_out"] else f"exit {e['rc']}") for e in entries}),
                "outputs": sorted({e["output"] for e in entries if not e["timed_out"] and e["rc"] == 0}),
            }
        base = row["variants"][baseline]
        for name, _ in binaries:
            if name == baseline:
                continue
            other = row["variants"][name]
            output_same = bool(set(other["outputs"]) <= set(base["outputs"])) and bool(base["outputs"])
            if not output_same:
                print(f"OUTPUT DIFFERS {board_name} {job_name} {name}", flush=True)
            if base["wall"].get("median_s") and other["wall"].get("median_s"):
                row.setdefault("ratio", {})[name] = {
                    "wall_median": other["wall"]["median_s"] / base["wall"]["median_s"],
                    "wall_min": other["wall"]["min_s"] / base["wall"]["min_s"],
                    "cpu_median": (other["cpu"].get("median_s", 0) / base["cpu"]["median_s"]) if base["cpu"].get("median_s") else None,
                    "peak_max": (other["peak_bytes_max"] / base["peak_bytes_max"]) if base["peak_bytes_max"] else None,
                    "output_same": output_same,
                }
        results.append(row)
        shown = " ".join(
            f"{name} wall {row['variants'][name]['wall'].get('median_s', -1):.3f}s"
            for name, _ in binaries
        )
        print(f"{board_name} {job_name}: {shown}", flush=True)
    print("=== timing table ===", flush=True)
    print(f"{'board':32}{'job':10}{'variant':14}{'wall med':>10}{'wall min':>10}{'cpu med':>10}{'peak MB':>10}", flush=True)
    for row in results:
        for name, _ in binaries:
            v = row["variants"][name]
            print(
                f"{row['board']:32}{row['job']:10}{name:14}"
                f"{v['wall'].get('median_s', float('nan')):10.3f}"
                f"{v['wall'].get('min_s', float('nan')):10.3f}"
                f"{v['cpu'].get('median_s', float('nan')):10.3f}"
                f"{v['peak_bytes_max'] / 1e6:10.1f}",
                flush=True,
            )
    payload = {"mode": "time", "baseline": baseline, "variants": [n for n, _ in binaries], "rows": results}
    if args.out:
        Path(args.out).write_text(json.dumps(payload, indent=2))
    return 0


def decode_png(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a png")
    pos = 8
    idat = bytearray()
    width = height = color_type = None
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        chunk = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, depth, color_type, compression, filter_method, interlace = struct.unpack(">IIBBBBB", chunk)
            if depth != 8 or interlace != 0 or compression != 0 or filter_method != 0:
                raise ValueError(f"unsupported png depth={depth} color={color_type} interlace={interlace}")
        elif kind == b"IDAT":
            idat.extend(chunk)
        elif kind == b"IEND":
            break
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(color_type)
    if channels is None:
        raise ValueError(f"unsupported png color type {color_type}")
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    pixels = bytearray(height * stride)
    previous = bytearray(stride)
    offset = 0
    for y in range(height):
        method = raw[offset]
        offset += 1
        row = bytearray(raw[offset:offset + stride])
        offset += stride
        if method == 1:
            for i in range(channels, stride):
                row[i] = (row[i] + row[i - channels]) & 0xFF
        elif method == 2:
            for i in range(stride):
                row[i] = (row[i] + previous[i]) & 0xFF
        elif method == 3:
            for i in range(stride):
                left = row[i - channels] if i >= channels else 0
                row[i] = (row[i] + ((left + previous[i]) >> 1)) & 0xFF
        elif method == 4:
            for i in range(stride):
                a = row[i - channels] if i >= channels else 0
                b = previous[i]
                c = previous[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                predictor = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                row[i] = (row[i] + predictor) & 0xFF
        elif method != 0:
            raise ValueError(f"bad png filter {method}")
        pixels[y * stride:(y + 1) * stride] = row
        previous = row
    return width, height, channels, bytes(pixels)


def diff_png_bytes(first, second):
    w1, h1, c1, p1 = decode_png(first)
    w2, h2, c2, p2 = decode_png(second)
    if (w1, h1, c1) != (w2, h2, c2):
        return {"size_differs": True, "first": [w1, h1, c1], "second": [w2, h2, c2]}
    differing = 0
    max_delta = 0
    total_delta = 0
    left, top, right, bottom = w1, h1, -1, -1
    for y in range(h1):
        row = y * w1 * c1
        for x in range(w1):
            i = row + x * c1
            if p1[i:i + c1] == p2[i:i + c1]:
                continue
            delta = max(abs(p1[i + k] - p2[i + k]) for k in range(c1))
            differing += 1
            total_delta += delta
            if delta > max_delta:
                max_delta = delta
            if x < left:
                left = x
            if x > right:
                right = x
            if y < top:
                top = y
            if y > bottom:
                bottom = y
    return {
        "pixels": w1 * h1,
        "differing_pixels": differing,
        "max_channel_delta": max_delta,
        "mean_delta_of_differing": round(total_delta / differing, 3) if differing else 0,
        "bbox": [left, top, right, bottom] if differing else None,
    }


def command_app(args):
    binaries = parse_binaries(args.binary)
    baseline = args.baseline or binaries[0][0]
    demo_root = Path(args.demos).resolve()
    board_map = {b.name: b for b in MEASURED_BOARDS}
    names = args.boards.split(",") if args.boards else ["tiny_tapeout", "interf_u"]
    work_root = Path(args.work).resolve() if args.work else Path("measure-work").resolve()
    png_dir = Path(args.png_dir).resolve() if args.png_dir else None
    if png_dir:
        png_dir.mkdir(parents=True, exist_ok=True)
    app_root = work_root / "app"
    if app_root.exists():
        shutil.rmtree(app_root)
    app_root.mkdir(parents=True)
    envs = {}
    for name, _ in binaries:
        envs[name] = variant_env(dict(os.environ), work_root / "home" / name, work_root / "cache" / name)
    failures = []
    nondeterministic = []
    results = []
    for board_name in names:
        board = board_map[board_name]
        row = {"board": board_name, "variants": {}}
        snapshots = {}
        bytes_by_variant = {}
        for name, binary in binaries:
            captured = {}
            for attempt in ("check", "repeat"):
                run_dir = app_root / attempt / board_name / name
                result = run_app_snapshot(binary, board, demo_root, run_dir, envs[name], timeout=args.timeout, keep=True)
                png = run_dir / "app.png"
                if result is not None and png.is_file():
                    captured[attempt] = result
                    bytes_by_variant.setdefault(name, {})[attempt] = png.read_bytes()
                    if png_dir:
                        shutil.copyfile(png, png_dir / f"{board_name}-{name}-{attempt}.png")
                    if not result.get("opened"):
                        failures.append({"board": board_name, "variant": name, "error": "app did not open the project", "stderr": result["stderr_tail"][-600:]})
                        break
                elif result is None:
                    failures.append({"board": board_name, "variant": name, "error": "no project"})
                    break
                else:
                    failures.append({"board": board_name, "variant": name, "error": "no png", "stderr": result["stderr_tail"][-500:]})
                    break
            if not captured:
                continue
            snapshots[name] = captured
            first = captured.get("check") or captured.get("repeat")
            second = captured.get("repeat")
            row["variants"][name] = {
                "png_sha256": first["png_sha256"],
                "png_sha256_repeat": second["png_sha256"] if second else None,
                "png_bytes": first["png_bytes"],
                "png_bytes_repeat": second["png_bytes"] if second else None,
                "rc": first["rc"],
                "timed_out": first["timed_out"],
                "opened": first.get("opened"),
                "stderr_tail": first["stderr_tail"][-400:],
            }
            if second and first["png_sha256"] != second["png_sha256"]:
                nondeterministic.append({"board": board_name, "variant": name})
                if name == baseline:
                    failures.append({"board": board_name, "variant": name, "error": "baseline png differs between identical runs"})
        if baseline in snapshots:
            reference = snapshots[baseline].get("check") or snapshots[baseline].get("repeat")
            for name in snapshots:
                if name == baseline:
                    continue
                current = snapshots[name].get("check") or snapshots[name].get("repeat")
                if current["png_sha256"] != reference["png_sha256"]:
                    failure = {"board": board_name, "variant": name, "error": "png differs"}
                    base_bytes = bytes_by_variant.get(baseline, {}).get("check") or bytes_by_variant.get(baseline, {}).get("repeat")
                    other_bytes = bytes_by_variant.get(name, {}).get("check") or bytes_by_variant.get(name, {}).get("repeat")
                    if base_bytes and other_bytes:
                        try:
                            failure["diff"] = diff_png_bytes(base_bytes, other_bytes)
                        except Exception as error:
                            failure["diff_error"] = str(error)
                    failures.append(failure)
        timing = {name: [] for name, _ in binaries}
        for rep in range(args.reps):
            order = list(binaries)
            if rep % 2 == 1:
                order.reverse()
            for name, binary in order:
                result = run_app_snapshot(binary, board, demo_root, app_root / "time" / board_name / name / f"rep{rep}", envs[name], timeout=args.timeout)
                if result is not None:
                    timing[name].append({"wall_s": result["wall_s"], "cpu_s": result["cpu_s"], "peak_bytes": result["peak_bytes"], "rc": result["rc"], "png_exists": result["png_exists"]})
        for name, _ in binaries:
            entries = timing[name]
            row["variants"].setdefault(name, {})
            row["variants"][name].update({
                "runs": entries,
                "wall": summarize([e["wall_s"] for e in entries if e["png_exists"]]),
                "cpu": summarize([e["cpu_s"] for e in entries if e["png_exists"]]),
                "peak_bytes_max": max([e["peak_bytes"] for e in entries], default=0),
            })
        results.append(row)
        shown = []
        for name, _ in binaries:
            variant = row["variants"][name]
            shown.append(
                f"{name} {variant['wall'].get('median_s', -1):.3f}s peak {variant.get('peak_bytes_max', 0) / 1e6:.1f} MB"
            )
        print(f"app snapshot {board_name}: " + "; ".join(shown), flush=True)
    payload = {
        "mode": "app",
        "baseline": baseline,
        "variants": [n for n, _ in binaries],
        "rows": results,
        "failures": failures,
        "nondeterministic": nondeterministic,
    }
    if args.out:
        Path(args.out).write_text(json.dumps(payload, indent=2))
    print(f"app snapshot failures {len(failures)}", flush=True)
    for failure in failures:
        print(failure, flush=True)
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="mode", required=True)
    for name in ("compare", "time", "app"):
        p = sub.add_parser(name)
        p.add_argument("--demos", required=True)
        p.add_argument("--binary", action="append", required=True)
        p.add_argument("--baseline")
        p.add_argument("--boards")
        p.add_argument("--jobs")
        p.add_argument("--rows")
        p.add_argument("--env", action="append", default=[])
        p.add_argument("--reps", type=int, default=5)
        p.add_argument("--png-dir")
        p.add_argument("--warmups", type=int, default=1)
        p.add_argument("--noisy-reruns", type=int, default=3)
        p.add_argument("--timeout", type=int, default=600)
        p.add_argument("--work")
        p.add_argument("--out")
    args = parser.parse_args()
    if args.mode == "compare":
        return command_compare(args)
    if args.mode == "time":
        return command_time(args)
    return command_app(args)


if __name__ == "__main__":
    raise SystemExit(main())
