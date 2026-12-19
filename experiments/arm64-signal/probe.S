// SPDX-License-Identifier: GPL-3.0-or-later
// Linux/AArch64 ELF fixtures, NOT a Mach-O loader or Darwin SVC interceptor.
// Each function takes a snapshot output pointer in x0, executes one owned BRK,
// then records resumed registers before restoring the host callee-saved state.
.text
.p2align 2
.macro PROBE name, first, linux_number, darwin_number, flags
.global \name
.type \name, %function
\name:
    sub sp, sp, #112
    stp x19, x20, [sp, #0]
    stp x21, x22, [sp, #16]
    stp x23, x24, [sp, #32]
    stp x25, x26, [sp, #48]
    stp x27, x28, [sp, #64]
    stp x29, x30, [sp, #80]
    str x0, [sp, #96]

    mov x0, #\first
    mov x1, #(\first + 1)
    mov x2, #0x102
    mov x3, #0x103
    mov x4, #0x104
    mov x5, #0x105
    mov x6, #0x106
    mov x7, #0x107
    mov x8, #\linux_number
    mov x9, #\flags
    mov x10, #0x10a
    mov x11, #0x10b
    mov x12, #0x10c
    mov x13, #0x10d
    mov x14, #0x10e
    mov x15, #0x10f
    mov x16, #\darwin_number
    mov x17, #0x111
    mov x18, #0x112
    mov x19, #0x113
    mov x20, #0x114
    mov x21, #0x115
    mov x22, #0x116
    mov x23, #0x117
    mov x24, #0x118
    mov x25, #0x119
    mov x26, #0x11a
    mov x27, #0x11b
    mov x28, #0x11c
    mov x29, #0x11d
    mov x30, #0x11e
    msr nzcv, x9
.global \name\()_trap
\name\()_trap:
    brk #0xb10
.global \name\()_after
\name\()_after:
    // Do not change flags or lose x0/x1 while recovering the output pointer.
    sub sp, sp, #16
    stp x0, x1, [sp]
    ldr x0, [sp, #112]
    stp x2, x3, [x0, #16]
    stp x4, x5, [x0, #32]
    stp x6, x7, [x0, #48]
    stp x8, x9, [x0, #64]
    stp x10, x11, [x0, #80]
    stp x12, x13, [x0, #96]
    stp x14, x15, [x0, #112]
    stp x16, x17, [x0, #128]
    stp x18, x19, [x0, #144]
    stp x20, x21, [x0, #160]
    stp x22, x23, [x0, #176]
    stp x24, x25, [x0, #192]
    stp x26, x27, [x0, #208]
    stp x28, x29, [x0, #224]
    str x30, [x0, #240]
    ldr x1, [sp]
    str x1, [x0]
    ldr x1, [sp, #8]
    str x1, [x0, #8]
    add x1, sp, #16
    str x1, [x0, #248]
    adr x1, \name\()_after
    str x1, [x0, #256]
    mrs x1, nzcv
    str x1, [x0, #264]
    add sp, sp, #16

    ldp x19, x20, [sp, #0]
    ldp x21, x22, [sp, #16]
    ldp x23, x24, [sp, #32]
    ldp x25, x26, [sp, #48]
    ldp x27, x28, [sp, #64]
    ldp x29, x30, [sp, #80]
    add sp, sp, #112
    ret
.size \name, .-\name
.endm

// BSD success starts with C set to exercise clearing it. N/Z/V are sentinels.
PROBE probe_bsd_success, 0x100, 172, 20, 0xf0000000
// Mach starts with C set: no BSD carry/errno rule may leak into this case.
PROBE probe_mach, 0x200, 174, -28, 0xb0000000
// BSD error starts with C clear to exercise setting it while preserving N/Z/V.
PROBE probe_bsd_error, 0x300, 172, 0x7fff, 0xd0000000
// Negative case: supported PC but no registered x16 response.
PROBE probe_unknown, 0x400, 172, 4, 0

.section .note.GNU-stack,"",%progbits
