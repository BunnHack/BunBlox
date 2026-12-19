#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run only authored native Linux/AArch64 BRK probes; never guest SVC code."""
import argparse
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "target/arm64-signal")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "aarch64":
        parser.error("native Linux/aarch64 required; no emulation or silent skip")
    if os.geteuid() == 0:
        parser.error("run this experiment as an ordinary user, not root")
    out = args.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    log = []

    def run(command, expected=0, marker=None):
        log.append("$ " + shlex.join(map(str, command)))
        try:
            result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT, text=True, timeout=20)
        except subprocess.TimeoutExpired as error:
            log.append(f"FAIL: command exceeded 20-second deadline: {error}")
            raise RuntimeError("probe timeout") from error
        log.append(result.stdout)
        log.append(f"exit={result.returncode}, expected={expected}")
        if result.returncode != expected or (marker and marker not in result.stdout):
            raise RuntimeError("unexpected probe result (see probe.log)")

    try:
        log.append("BRK-only native signal-context experiment; NOT Darwin SVC interception")
        log.append(str(platform.uname()))
        log.append(f"page_size={os.sysconf('SC_PAGESIZE')}")
        compiler = shlex.split(os.environ.get("CC", "cc"))
        if not compiler:
            raise RuntimeError("CC must name a compiler")
        run(compiler + ["--version"])
        for optimization in ("-O0", "-O2"):
            binary = out / f"probe-{optimization[1:]}"
            run(compiler + ["-std=c11", optimization, "-g", "-Wall", "-Wextra", "-Werror",
                            "-fno-omit-frame-pointer", "experiments/arm64-signal/probe.c",
                            "experiments/arm64-signal/probe.S", "-o", str(binary)])
            # Repeat the actual register resume checks, not just process exit.
            for _ in range(3):
                run([str(binary)], marker="PASS: 3 owned BRK probes")
            run([str(binary), "--reject-unknown"], expected=2,
                marker="REJECT: unsupported x16")
            run([str(binary), "--reject-pc"], expected=2,
                marker="REJECT: unexpected trap PC or signal")
        log.append("PASS: O0/O2 native BRK probes, repeated resumes and fail-closed negative cases")
        print(log[-1])
        print(f"Raw experiment log: {out / 'probe.log'}")
    finally:
        (out / "probe.log").write_text("\n".join(log), encoding="utf-8")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"arm64-signal: {error}", file=sys.stderr)
        sys.exit(1)
