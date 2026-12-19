# Security boundaries

BunBlox is a non-executing research prototype, not a sandbox or a secure runtime.
Do not run it with root or expose gpu-host to other users. No credentials are needed.

- The Mach-O inspector bounds metadata allocations but does not fully validate Mach-O semantics.
- The VFS module does lexical path mapping only. Symlinks and races can escape a prefix if a caller
  mistakes the returned path for a safe file handle. It must not authorize filesystem access.
- Page alignment arithmetic does not emulate page permissions or provide isolation.
- Port queues model bounded messages, not Mach capabilities or cross-process access control.
- gpu-host has no GPU driver access, shader compilation, FD passing or guest execution. Its private
  directory checks are diagnostics, not a hardened local IPC authorization scheme.
- SIGTERM may leave a socket file. Remove only a path you own in your private runtime directory;
  the server never replaces an existing socket. Graceful signal handling is not implemented.

Future guest execution needs a separate threat model for memory validation, syscall brokerage,
TOCTOU, descriptor rights, signals, driver access and platform policies before accepting untrusted
code. Do not obtain guest binaries by defeating encryption or other protections.

For a suspected issue, do not include proprietary executables, tokens or account data in reports.
Use minimal authored fixtures and a clear description of the affected module.
