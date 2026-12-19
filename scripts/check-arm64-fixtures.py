#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build and statically check authored Mach-O fixtures. Never execute guest code."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# Independent expected A64 encodings, in fixture symbol order. Checking the entire
# section catches changed x8/x16, NZCV, SVC immediate and stop instructions.
EXPECTED_TEXT = bytes.fromhex(
    "002080d2 212080d2 881580d2 900280d2 090080d2 09421bd5 011000d4 206021d4 "
    "004080d2 214080d2 c81580d2 70038092 0900a4d2 09421bd5 011000d4 406021d4 "
    "006080d2 216080d2 881580d2 f0ff8fd2 090080d2 09421bd5 011000d4 606021d4 "
    "006021d4 ffffff17"
)


def check_image(data):
    """Strict checks for this generated fixture, NOT a general Mach-O validator."""
    def require(condition, message):
        if not condition:
            raise ValueError(message)

    require(len(data) >= 32, "truncated header")
    header = struct.unpack_from("<8I", data)
    require(header[:4] == (0xFEEDFACF, 0x0100000C, 0, 2), "wrong Mach-O target/type")
    count, size = header[4:6]
    end = 32 + size
    require(count <= 64 and end <= len(data), "invalid command table")
    cursor = 32
    text = None
    entry = None
    for _ in range(count):
        require(cursor + 8 <= end, "truncated command")
        command, length = struct.unpack_from("<II", data, cursor)
        require(length >= 8 and length % 8 == 0 and cursor + length <= end,
                "invalid command size")
        # No external dylibs, UUID nondeterminism or signing/protection metadata.
        require(command not in (0xC, 0x18, 0x80000018, 0x8000001F, 0x80000023,
                                0x20, 0x21, 0x2C, 0x1B, 0x1D),
                "unexpected dependency, UUID, signature or encryption command")
        if command == 0x19:  # LC_SEGMENT_64
            require(length >= 72, "short segment")
            sections = struct.unpack_from("<I", data, cursor + 64)[0]
            require(72 + sections * 80 == length, "invalid section table")
            for index in range(sections):
                section = cursor + 72 + index * 80
                names = struct.unpack_from("<16s16s", data, section)
                require(names == (b"__text".ljust(16, b"\0"),
                                  b"__TEXT".ljust(16, b"\0")),
                        "unexpected section")
                require(text is None, "duplicate text")
                address, text_size, offset = struct.unpack_from("<QQI", data, section + 32)
                require(offset >= end and offset + text_size <= len(data), "text out of bounds")
                text = (address, offset, data[offset:offset + text_size])
        if command == 0x80000028:  # LC_MAIN
            require(length == 24 and entry is None, "invalid LC_MAIN")
            entry = struct.unpack_from("<Q", data, cursor + 8)[0]
        cursor += length
    require(cursor == end and text is not None, "missing text or mismatched commands")
    require(text[2] == EXPECTED_TEXT, "fixture instruction bytes changed")
    require(entry == text[1] + 96, "entry must point to _start BRK, not a syscall case")
    return text[1]


def negative_checks(data, text_offset):
    # These checks run on every build, independently of the Rust inspector.
    for length in (0, 8, 31, 32):
        try:
            check_image(data[:length])
        except ValueError:
            continue
        raise ValueError("checker accepted truncated fixture")
    # Mutate x8, x16, NZCV write, SVC and default entry BRK separately.
    for offset in (8, 12, 20, 24, 96):
        changed = bytearray(data)
        changed[text_offset + offset] ^= 1
        try:
            check_image(changed)
        except ValueError:
            continue
        raise ValueError("checker accepted changed fixture instructions")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "target/m1-fixtures")
    args = parser.parse_args()
    tools = {name: os.environ.get(env, default) for name, env, default in (
        ("clang", "CLANG", "clang-18"),
        ("linker", "LD64_LLD", "ld64.lld-18"),
        ("objdump", "LLVM_OBJDUMP", "llvm-objdump-18"),
        ("nm", "LLVM_NM", "llvm-nm-18"),
    )}
    for tool in tools.values():
        if shutil.which(tool) is None:
            parser.error(f"missing tool: {tool}; install LLVM 18 or set tool environment variables")
    out = args.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    log = []

    def run(command):
        result = subprocess.run(command, cwd=ROOT, text=True, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, check=False)
        log.append("$ " + " ".join(map(str, command)) + "\n" + result.stdout)
        result.check_returncode()
        return result.stdout

    try:
        for tool in tools.values():
            run([tool, "--version"])
        images = []
        with tempfile.TemporaryDirectory(prefix="build-", dir=out) as directory:
            build = Path(directory)
            # Different paths ensure no accidental object path dependence.
            for name in ("first", "second"):
                obj = build / f"{name}.o"
                image = build / f"{name}.macho"
                run([tools["clang"], "-target", "arm64-apple-macos11", "-c",
                     "fixtures/arm64/traps.s", "-o", str(obj)])
                run([tools["linker"], "-arch", "arm64", "-platform_version", "macos",
                     "11.0", "11.0", "-e", "_start", "-no_uuid", "-no_adhoc_codesign",
                     "-o", str(image), str(obj)])
                data = image.read_bytes()
                text_offset = check_image(data)
                negative_checks(data, text_offset)
                if run([tools["nm"], "--undefined-only", str(image)]).strip():
                    raise ValueError("fixture has undefined symbols")
                images.append(data)
            if images[0] != images[1]:
                raise ValueError("two fixture builds are not byte-identical")
            run([tools["objdump"], "--macho", "--private-headers", "--disassemble",
                 str(build / "first.macho")])
        destination = out / "traps.macho"
        destination.write_bytes(images[0])
        digest = hashlib.sha256(images[0]).hexdigest()
        log.append(f"PASS: instruction bytes, entry, negative checks, no undefined symbols, "
                   f"two identical builds\nSHA256 {digest}\nGuest execution: NOT tested\n")
        print(log[-1], end="")
        print(f"Fixture: {destination}\nLog: {out / 'build.log'}")
    finally:
        (out / "build.log").write_text("\n".join(log), encoding="utf-8")


if __name__ == "__main__":
    main()
