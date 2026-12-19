# Native ARM64 BRK signal-context experiment

This is an opt-in, Linux/AArch64-only C + assembly experiment, separate from the
Rust workspace. It executes only authored ELF fixture functions containing `BRK`.
It does **not** execute Darwin `SVC`, load Mach-O, install seccomp filters, forward
syscalls, change system policy, or claim to be a sandbox. Run as an ordinary user.

```sh
python3 experiments/arm64-signal/check.py
```

Requirements: native AArch64 Linux with glibc `ucontext_t`, Python 3.8+, and a C
compiler (`CC`, default `cc`). Other architectures and root are rejected, not
silently skipped. The GitHub Actions job uses `ubuntu-24.04-arm`.

## What is measured

- Assembly saves the host callee-saved registers and initializes x0–x30 with known
  sentinels, including intentionally distinct x8 and signed Darwin-style x16.
- A synchronous, owned `brk #0xb10` delivers SIGTRAP. A SA_SIGINFO handler checks
  `TRAP_BRKPT` and an exact allowlisted PC before reading or changing the context.
- Three cases use the same fixed replies as `trap_mock`: BSD success x0=0x4242,
  x1=0, carry clear; Mach x0=0x1234, x1/PSTATE preserved; BSD error x0=78, x1
  preserved, carry set. No value is taken from a host syscall.
- The handler records all 31 GPRs, SP, raw PC and full exposed PSTATE, then changes
  only the declared results/carry and PC to the owned instruction after BRK.
- Resumed assembly snapshots the actual GPRs, SP and NZCV without changing flags,
  before restoring the host function-call state. C compares every captured,
  patched and resumed field to expectations. Resume PC is checked via the label
  reached in resumed assembly, not by claiming PC is a general register.
- Both `-O0` and `-O2` are tested, with three repetitions each. Two separate-process
  negative cases must reject unknown x16 and unexpected owned PC with exit 2.
- The probe has a 5-second alarm; the wrapper has a 20-second subprocess deadline.
  Logs and binaries are written under `target/arm64-signal/` and uploaded by CI.

## Limits

The handler is Linux/glibc-specific, single-threaded, and synchronous. Its volatile
snapshot storage is not a portable C signal interface or thread-safe broker. It
uses no stdio/allocation inside the handler; rejection uses write and _exit only.
It neither replaces nor validates the kernel's signal-return mechanism.

Only NZCV is read back after resume; other PSTATE bits are compared in the patched
context, not proven restored by hardware. SIMD/FP/SVE, TLS, alternate signal stack,
nested/asynchronous signals, concurrent threads and Darwin SVC PC conventions are
not tested. This is not the Mach-O syscall fixture and cannot satisfy M1 trap
interception acceptance on its own. Never infer seccomp or Android compatibility
from a BRK-only pass. The Rust workspace's `unsafe_code = "forbid"` is unchanged.

For authoritative execution status, see `docs/VALIDATION.md` and the linked CI run;
adding this experiment alone is not evidence that it ran successfully.
