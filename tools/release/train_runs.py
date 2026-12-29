#!/usr/bin/env python3
import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_jobs import (
    JOBS, PCB_JOB_NAMES, SCH_JOB_NAMES, TRAINING_BOARDS,
    run_app_snapshot, run_job, variant_env,
)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--demos", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--binary", action="append", default=[])
    parser.add_argument("--app", action="append", default=[])
    parser.add_argument("--app-boards", default="pic_programmer,video,ecc83")
    parser.add_argument("--env", action="append", default=[])
    parser.add_argument("--job-timeout", type=int, default=180)
    parser.add_argument("--app-timeout", type=int, default=300)
    args = parser.parse_args()
    demos = Path(args.demos).resolve()
    work = Path(args.work).resolve()
    extra = {}
    for item in args.env:
        key, value = item.split("=", 1)
        extra[key] = value
    base_env = variant_env(dict(os.environ), work / "home", work / "cache")
    base_env.update(extra)
    failed = 0
    for spec in args.binary:
        name, path = spec.split("=", 1)
        binary = Path(path).resolve()
        runs = 0
        ok = 0
        for board in TRAINING_BOARDS:
            names = []
            if board.pcb:
                names.extend(PCB_JOB_NAMES)
            if board.sch:
                names.extend(SCH_JOB_NAMES)
            for job_name in names:
                result = run_job(binary, JOBS[job_name], board, demos, work / name / board.name / job_name, base_env, timeout=args.job_timeout)
                runs += 1
                if result["rc"] == 0 and not result["timed_out"]:
                    ok += 1
                if result["timed_out"]:
                    print(f"train: timeout {name} {job_name} {board.name}", flush=True)
            print(f"train: ran {name} on {board.name}", flush=True)
        print(f"train: {name} runs {runs} ok {ok}", flush=True)
        if runs == 0:
            failed += 1
    app_boards = [name for name in args.app_boards.split(",") if name]
    board_map = {b.name: b for b in TRAINING_BOARDS}
    for spec in args.app:
        name, path = spec.split("=", 1)
        binary = Path(path).resolve()
        successes = 0
        for board_name in app_boards:
            board = board_map.get(board_name)
            if board is None or not board.pcb:
                continue
            result = run_app_snapshot(binary, board, demos, work / (name + "-app") / board.name, base_env, timeout=args.app_timeout)
            if result is not None and result["png_exists"]:
                successes += 1
                print(f"train: {name} snapshot {board_name} ok ({result['wall_s']:.1f} s)", flush=True)
            else:
                tail = result["stderr_tail"][-500:] if result else "no project"
                print(f"train: {name} snapshot {board_name} failed: {tail}", flush=True)
        print(f"train: {name} snapshots ok {successes}", flush=True)
        if successes == 0:
            failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
