// SPDX-License-Identifier: GPL-3.0-or-later
// Owned Linux/AArch64 BRK signal-context experiment, not a Darwin SVC backend.
#define _GNU_SOURCE
#include <inttypes.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/utsname.h>
#include <ucontext.h>
#include <unistd.h>

#if !defined(__linux__) || !defined(__aarch64__)
#error "This experiment requires native Linux/AArch64; no fallback backend"
#endif

#define CARRY UINT64_C(0x20000000)
#define NZCV UINT64_C(0xf0000000)

struct snapshot {
    uint64_t x[31];
    uint64_t sp;
    uint64_t pc;
    uint64_t flags;
};
_Static_assert(offsetof(struct snapshot, sp) == 248, "assembly SP offset");
_Static_assert(offsetof(struct snapshot, pc) == 256, "assembly PC offset");
_Static_assert(offsetof(struct snapshot, flags) == 264, "assembly NZCV offset");
_Static_assert(sizeof(struct snapshot) == 272, "assembly snapshot size");

#define DECLARE(name) \
    extern void name(struct snapshot *); \
    extern const char name##_trap[]; \
    extern const char name##_after[]
DECLARE(probe_bsd_success);
DECLARE(probe_mach);
DECLARE(probe_bsd_error);
DECLARE(probe_unknown);

struct test_case {
    const char *name;
    void (*enter)(struct snapshot *);
    const char *trap;
    const char *resume;
    uint64_t first;
    uint64_t linux_number;
    int64_t darwin_number;
    uint64_t flags;
};
static const struct test_case cases[] = {
    {"bsd-success", probe_bsd_success, probe_bsd_success_trap, probe_bsd_success_after,
     0x100, 172, 20, 0xf0000000},
    {"mach", probe_mach, probe_mach_trap, probe_mach_after,
     0x200, 174, -28, 0xb0000000},
    {"bsd-error", probe_bsd_error, probe_bsd_error_trap, probe_bsd_error_after,
     0x300, 172, 0x7fff, 0xd0000000},
    {"unknown", probe_unknown, probe_unknown_trap, probe_unknown_after,
     0x400, 172, 4, 0},
};

// Only one single-threaded, synchronous owned probe is active at a time.
// Volatile prevents signal-visible state from being cached across the fixture call.
// This is not a multi-threaded signal broker or a public process-context API.
static const struct test_case *volatile active;
static volatile sig_atomic_t captured;
static volatile struct snapshot before;
static volatile struct snapshot patched;

static void reject(const char *message, size_t size) {
    // write and _exit are async-signal-safe. No stdio/allocation in the handler.
    ssize_t written = write(STDERR_FILENO, message, size);
    (void)written; // Rejection still exits if the diagnostic cannot be written.
    _exit(2);
}
#define REJECT(message) reject(message "\n", sizeof(message "\n") - 1)

static void handle_trap(int signal_number, siginfo_t *info, void *context) {
    const struct test_case *test = active;
    ucontext_t *uc = context;
    if (signal_number != SIGTRAP || !test || captured || info->si_code != TRAP_BRKPT ||
        uc->uc_mcontext.pc != (uintptr_t)test->trap) {
        REJECT("REJECT: unexpected trap PC or signal");
    }
    // Explicit PC convention for this BRK-only experiment, checked again in main.
    // No inference about Linux SVC/seccomp PC conventions is made here.
    for (size_t i = 0; i < 31; ++i) {
        before.x[i] = uc->uc_mcontext.regs[i];
    }
    before.sp = uc->uc_mcontext.sp;
    before.pc = uc->uc_mcontext.pc;
    before.flags = uc->uc_mcontext.pstate;

    // Fixed mock values, deliberately independent of x8 and of host resources.
    // x16 is interpreted as a signed 64-bit Darwin-style number.
    switch ((int64_t)uc->uc_mcontext.regs[16]) {
    case 20:
        uc->uc_mcontext.regs[0] = 0x4242;
        uc->uc_mcontext.regs[1] = 0;
        uc->uc_mcontext.pstate &= ~CARRY;
        break;
    case -28:
        uc->uc_mcontext.regs[0] = 0x1234;
        break;
    case 0x7fff:
        uc->uc_mcontext.regs[0] = 78;
        uc->uc_mcontext.pstate |= CARRY;
        break;
    default:
        REJECT("REJECT: unsupported x16");
    }
    uc->uc_mcontext.pc = (uintptr_t)test->resume;
    for (size_t i = 0; i < 31; ++i) {
        patched.x[i] = uc->uc_mcontext.regs[i];
    }
    patched.sp = uc->uc_mcontext.sp;
    patched.pc = uc->uc_mcontext.pc;
    patched.flags = uc->uc_mcontext.pstate;
    captured = 1;
}

static int check(uint64_t actual, uint64_t expected, const char *field) {
    if (actual == expected) {
        return 0;
    }
    fprintf(stderr, "FAIL: %s actual=%#" PRIx64 " expected=%#" PRIx64 "\n",
            field, actual, expected);
    return 1;
}

static int run_case(const struct test_case *test) {
    struct snapshot resumed = {0};
    captured = 0;
    active = test;
    test->enter(&resumed);
    active = NULL;
    int errors = check((uint64_t)captured, 1, "one signal captured");
    errors += check(before.pc, (uintptr_t)test->trap, "raw trap PC");
    errors += check((uintptr_t)test->resume, (uintptr_t)test->trap + 4, "resume label");
    errors += check(patched.pc, (uintptr_t)test->resume, "patched PC");
    errors += check(resumed.pc, patched.pc, "actual resume PC");
    errors += check(before.sp % 16, 0, "SP alignment");
    errors += check(patched.sp, before.sp, "patched SP");
    errors += check(resumed.sp, before.sp, "resumed SP");
    errors += check(before.flags & NZCV, test->flags, "captured NZCV");
    uint64_t expected_flags = before.flags;
    if (test->darwin_number == 20) {
        expected_flags &= ~CARRY;
    } else if (test->darwin_number == 0x7fff) {
        expected_flags |= CARRY;
    }
    errors += check(patched.flags, expected_flags, "patched full PSTATE");
    errors += check(resumed.flags, expected_flags & NZCV, "actual resumed NZCV");
    printf("case=%s raw_pc=%#" PRIx64 " resume_pc=%#" PRIx64
           " sp=%#" PRIx64 " before_pstate=%#" PRIx64
           " patched_pstate=%#" PRIx64 " resumed_nzcv=%#" PRIx64 "\n",
           test->name, before.pc, resumed.pc, resumed.sp, before.flags,
           patched.flags, resumed.flags);
    for (size_t i = 0; i < 31; ++i) {
        uint64_t expected = 0x100 + i;
        if (i == 0 || i == 1) {
            expected = test->first + i;
        } else if (i == 8) {
            expected = test->linux_number;
        } else if (i == 9) {
            expected = test->flags;
        } else if (i == 16) {
            expected = (uint64_t)test->darwin_number;
        }
        char field[64];
        (void)snprintf(field, sizeof(field), "before x%zu", i);
        errors += check(before.x[i], expected, field);
        if (i == 0) {
            expected = test->darwin_number == 20 ? 0x4242 :
                       test->darwin_number == -28 ? 0x1234 : 78;
        } else if (i == 1 && test->darwin_number == 20) {
            expected = 0;
        }
        (void)snprintf(field, sizeof(field), "patched x%zu", i);
        errors += check(patched.x[i], expected, field);
        (void)snprintf(field, sizeof(field), "resumed x%zu", i);
        errors += check(resumed.x[i], expected, field);
        printf("  x%02zu before=%#018" PRIx64 " patched=%#018" PRIx64
               " resumed=%#018" PRIx64 "\n", i, before.x[i], patched.x[i], resumed.x[i]);
    }
    return errors;
}

int main(int argc, char **argv) {
    if (argc > 2 || (argc == 2 && strcmp(argv[1], "--reject-unknown") != 0 &&
                     strcmp(argv[1], "--reject-pc") != 0)) {
        fprintf(stderr, "usage: %s [--reject-unknown|--reject-pc]\n", argv[0]);
        return 2;
    }
    // A stuck/repeated signal must terminate, not hang a CI runner indefinitely.
    alarm(5);
    struct sigaction action = {0};
    action.sa_sigaction = handle_trap;
    action.sa_flags = SA_SIGINFO;
    if (sigemptyset(&action.sa_mask) != 0 || sigaction(SIGTRAP, &action, NULL) != 0) {
        perror("sigaction");
        return 2;
    }
    if (argc == 2) {
        struct snapshot unused = {0};
        if (strcmp(argv[1], "--reject-unknown") == 0) {
            active = &cases[3];
            probe_unknown(&unused);
        } else {
            active = &cases[0];
            probe_mach(&unused); // Owned but unexpected PC: must reject before patching.
        }
        fprintf(stderr, "FAIL: negative probe unexpectedly resumed\n");
        return 1;
    }
    struct utsname host;
    if (uname(&host) != 0) {
        perror("uname");
        return 2;
    }
    printf("NATIVE BRK ONLY: %s %s %s; page_size=%ld\n",
           host.sysname, host.release, host.machine, sysconf(_SC_PAGESIZE));
    puts("No SVC, Mach-O execution, seccomp filter, syscall forwarding or policy changes.");
    int errors = 0;
    for (size_t i = 0; i < 3; ++i) {
        errors += run_case(&cases[i]);
    }
    alarm(0);
    if (errors != 0) {
        return 1;
    }
    puts("PASS: 3 owned BRK probes; x0-x30/SP/PC/NZCV capture, patch and native resume");
    return 0;
}
