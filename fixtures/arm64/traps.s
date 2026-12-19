// SPDX-License-Identifier: GPL-3.0-or-later
// Authored BunBlox fixtures. No SDK, libc, dyld or third-party code.
// NOT host executables. Enter individual symbols only in a future controlled harness.
.section __TEXT,__text,regular,pure_instructions
.p2align 2

// BSD getpid (20) deliberately differs from Linux x8 getpid (172).
// A future backend must intercept before any host syscall is dispatched.
.globl _bsd_getpid
_bsd_getpid:
    mov x0, #0x100
    mov x1, #0x101
    mov x8, #172
    mov x16, #20
    mov x9, #0
    msr NZCV, x9
.globl _bsd_getpid_trap
_bsd_getpid_trap:
    svc #0x80
.globl _bsd_getpid_after
_bsd_getpid_after:
    brk #0xb01

// Mach mach_task_self (-28), with an unrelated Linux x8 getuid (174).
.p2align 2
.globl _mach_task_self
_mach_task_self:
    mov x0, #0x200
    mov x1, #0x201
    mov x8, #174
    mov x16, #-28
    mov x9, #0x20000000
    msr NZCV, x9
.globl _mach_task_self_trap
_mach_task_self_trap:
    svc #0x80
.globl _mach_task_self_after
_mach_task_self_after:
    brk #0xb02

// Deliberately unsupported Darwin number: a future test backend must synthesize
// the chosen test error; this source does not assume a particular kernel errno.
.p2align 2
.globl _bsd_error
_bsd_error:
    mov x0, #0x300
    mov x1, #0x301
    mov x8, #172
    mov x16, #0x7fff
    mov x9, #0
    msr NZCV, x9
.globl _bsd_error_trap
_bsd_error_trap:
    svc #0x80
.globl _bsd_error_after
_bsd_error_after:
    brk #0xb03

// Default entry intentionally cannot reach SVC. Fixtures are not console apps.
.p2align 2
.globl _start
_start:
    brk #0xb00
    b _start
