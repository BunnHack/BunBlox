//! Pure-data M1 mock backend, NOT a native trap interceptor or CPU emulator.
//!
//! Callers supply a synthetic general-register snapshot and instruction word.
//! No guest bytes, host syscalls, seccomp, signals or executable memory are used.
//! SIMD/FP registers and TLS are outside this model. PSTATE is opaque apart from C.
use crate::trap::{classify_arm64_x16, Trap};
use std::fmt;

pub const CARRY: u64 = 1 << 29;
pub const DARWIN_SVC: u32 = 0xd400_1001; // svc #0x80
pub const MOCK_PID: u64 = 0x4242;
pub const MOCK_TASK: u64 = 0x1234;
pub const MOCK_ERRNO: u64 = 78; // Chosen Darwin ENOSYS test value, not a kernel observation.

/// General-purpose state only; not an OS signal frame or FFI structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arm64State {
    pub x: [u64; 31],
    pub sp: u64,
    pub pc: u64,
    pub pstate: u64,
}

/// Explicitly supplied by a future capture adapter, never inferred from the PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcConvention {
    AtSvc,
    AfterSvc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockError {
    UnalignedPc,
    PcOverflow,
    PcUnderflow,
    NotDarwinSvc(u32),
    UnsupportedTrap(i64),
}
impl fmt::Display for MockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnalignedPc => write!(f, "trap PC is not 4-byte aligned"),
            Self::PcOverflow => write!(f, "resume PC overflows"),
            Self::PcUnderflow => write!(f, "SVC PC underflows"),
            Self::NotDarwinSvc(word) => write!(f, "expected svc #0x80, got {word:#010x}"),
            Self::UnsupportedTrap(number) => write!(f, "no mock response for x16={number}"),
        }
    }
}
impl std::error::Error for MockError {}

/// A validated synthetic snapshot. Validation is arithmetic/encoding only:
/// it does not prove an instruction was fetched or a trap was captured.
#[derive(Debug)]
pub struct MockCapture {
    raw: Arm64State,
    svc_pc: u64,
    resume_pc: u64,
}
impl MockCapture {
    pub fn new(
        raw: Arm64State,
        convention: PcConvention,
        instruction: u32,
    ) -> Result<Self, MockError> {
        if raw.pc % 4 != 0 {
            return Err(MockError::UnalignedPc);
        }
        if instruction != DARWIN_SVC {
            return Err(MockError::NotDarwinSvc(instruction));
        }
        let (svc_pc, resume_pc) = match convention {
            PcConvention::AtSvc => (raw.pc, raw.pc.checked_add(4).ok_or(MockError::PcOverflow)?),
            PcConvention::AfterSvc => {
                (raw.pc.checked_sub(4).ok_or(MockError::PcUnderflow)?, raw.pc)
            }
        };
        Ok(Self {
            raw,
            svc_pc,
            resume_pc,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockReply {
    BsdSuccess { x0: u64, x1: u64 },
    BsdError { errno: u64 },
    Mach { x0: u64 },
}

/// An in-memory diagnostic record, never evidence of native execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockTrace {
    /// PC exactly as supplied by the caller, before normalization.
    pub before: Arm64State,
    pub svc_pc: u64,
    pub resume_pc: u64,
    pub reply: MockReply,
    pub after: Arm64State,
}

/// Respond only to the three authored fixture numbers using x16, never x8.
/// Unknown requests fail closed without mutating the caller's snapshot.
///
/// Contract: BSD success sets x0/x1 and clears C; BSD error sets x0 and C,
/// preserving x1. Mach sets only x0, preserving x1 and all PSTATE bits.
/// All other GPRs, SP and non-C PSTATE bits are preserved in every case.
pub fn respond(capture: MockCapture) -> Result<MockTrace, MockError> {
    let number = capture.raw.x[16] as i64;
    let reply = match classify_arm64_x16(number) {
        Trap::Bsd(20) => MockReply::BsdSuccess {
            x0: MOCK_PID,
            x1: 0,
        },
        Trap::Bsd(0x7fff) => MockReply::BsdError { errno: MOCK_ERRNO },
        Trap::Mach(28) => MockReply::Mach { x0: MOCK_TASK },
        _ => return Err(MockError::UnsupportedTrap(number)),
    };
    let mut after = capture.raw;
    match reply {
        MockReply::BsdSuccess { x0, x1 } => {
            after.x[0] = x0;
            after.x[1] = x1;
            after.pstate &= !CARRY;
        }
        MockReply::BsdError { errno } => {
            after.x[0] = errno;
            after.pstate |= CARRY;
        }
        MockReply::Mach { x0 } => after.x[0] = x0,
    }
    after.pc = capture.resume_pc;
    Ok(MockTrace {
        before: capture.raw,
        svc_pc: capture.svc_pc,
        resume_pc: capture.resume_pc,
        reply,
        after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(number: i64, pstate: u64) -> Arm64State {
        let mut x = std::array::from_fn(|i| 0xaaaa_0000_0000_0000 | i as u64);
        x[16] = number as u64;
        Arm64State {
            x,
            sp: 0x8000,
            pc: 0x1000,
            pstate,
        }
    }

    fn reply(state: Arm64State, convention: PcConvention) -> MockTrace {
        respond(MockCapture::new(state, convention, DARWIN_SVC).unwrap()).unwrap()
    }

    #[test]
    fn bsd_success_clears_only_carry_and_sets_both_return_registers() {
        // Exhaust all NZCV combinations and preserve opaque non-NZCV bits.
        for nzcv in 0..16 {
            let before = snapshot(20, (nzcv << 28) | 0x805);
            let trace = reply(before, PcConvention::AtSvc);
            let mut expected = before;
            expected.x[0] = MOCK_PID;
            expected.x[1] = 0;
            expected.pc += 4;
            expected.pstate &= !CARRY;
            assert_eq!(trace.before, before);
            assert_eq!(trace.after, expected);
            assert_eq!(trace.svc_pc, before.pc);
            assert_eq!(trace.resume_pc, before.pc + 4);
            assert_eq!(
                trace.reply,
                MockReply::BsdSuccess {
                    x0: MOCK_PID,
                    x1: 0
                }
            );
        }
    }

    #[test]
    fn bsd_error_sets_carry_preserving_x1_and_every_other_bit() {
        for nzcv in 0..16 {
            let before = snapshot(0x7fff, (nzcv << 28) | 0x805);
            let trace = reply(before, PcConvention::AtSvc);
            let mut expected = before;
            expected.x[0] = MOCK_ERRNO;
            expected.pc += 4;
            expected.pstate |= CARRY;
            assert_eq!(trace.after, expected);
            assert_eq!(trace.reply, MockReply::BsdError { errno: MOCK_ERRNO });
        }
    }

    #[test]
    fn mach_preserves_x1_and_entire_pstate_including_carry() {
        for nzcv in 0..16 {
            let before = snapshot(-28, (nzcv << 28) | 0x805);
            let trace = reply(before, PcConvention::AtSvc);
            let mut expected = before;
            expected.x[0] = MOCK_TASK;
            expected.pc += 4;
            assert_eq!(trace.after, expected);
            assert_eq!(trace.reply, MockReply::Mach { x0: MOCK_TASK });
        }
    }

    #[test]
    fn explicit_pc_conventions_produce_same_resume_without_double_advance() {
        let before = snapshot(20, 0);
        let at = reply(before, PcConvention::AtSvc);
        let mut after_svc = before;
        after_svc.pc += 4;
        let after = reply(after_svc, PcConvention::AfterSvc);
        assert_eq!(at.after, after.after);
        assert_eq!(at.svc_pc, after.svc_pc);
        assert_eq!(at.resume_pc, after.resume_pc);
        assert_eq!(after.before.pc, after_svc.pc);
    }

    #[test]
    fn dispatch_depends_on_x16_and_never_on_linux_x8() {
        for number in [20, -28, 0x7fff] {
            let before = snapshot(number, 0);
            let expected_reply = reply(before, PcConvention::AtSvc).reply;
            for x8 in [0, 20, 172, 174, (-28i64) as u64, u64::MAX] {
                let mut changed = before;
                changed.x[8] = x8;
                let trace = reply(changed, PcConvention::AtSvc);
                assert_eq!(trace.reply, expected_reply);
                assert_eq!(trace.after.x[8], x8);
            }
        }
    }

    #[test]
    fn unknown_x16_fails_even_if_x8_matches_a_fixture() {
        for number in [0, 4, 172, -31, 0x8000, 0x8000_0000, i64::MIN, i64::MAX] {
            let mut before = snapshot(number, CARRY);
            before.x[8] = 20;
            let copy = before;
            let capture = MockCapture::new(before, PcConvention::AtSvc, DARWIN_SVC).unwrap();
            assert_eq!(respond(capture), Err(MockError::UnsupportedTrap(number)));
            assert_eq!(before, copy);
        }
    }

    #[test]
    fn rejects_wrong_svc_and_non_svc_words() {
        for word in [0xd400_0001, 0xd400_1021, 0xd420_0000, 0, u32::MAX] {
            let result = MockCapture::new(snapshot(20, 0), PcConvention::AtSvc, word);
            assert_eq!(result.unwrap_err(), MockError::NotDarwinSvc(word));
        }
    }

    #[test]
    fn rejects_unaligned_and_wrapping_pc_for_both_conventions() {
        for convention in [PcConvention::AtSvc, PcConvention::AfterSvc] {
            for pc in [1, 2, 3, u64::MAX] {
                let mut before = snapshot(20, 0);
                before.pc = pc;
                let result = MockCapture::new(before, convention, DARWIN_SVC);
                assert_eq!(result.unwrap_err(), MockError::UnalignedPc);
            }
        }
        for (pc, convention, error) in [
            (u64::MAX - 3, PcConvention::AtSvc, MockError::PcOverflow),
            (0, PcConvention::AfterSvc, MockError::PcUnderflow),
        ] {
            let mut before = snapshot(20, 0);
            before.pc = pc;
            assert_eq!(
                MockCapture::new(before, convention, DARWIN_SVC).unwrap_err(),
                error
            );
        }
    }

    #[test]
    fn authored_fixture_snapshots_match_fixed_contracts() {
        for (x0, x8, x16, nzcv, pc, result_x0, result_x1, result_flags) in [
            (0x100, 172, 20i64, 0, 0x1018, 0x4242, 0, 0),
            (
                0x200,
                174,
                -28,
                0x2000_0000,
                0x1038,
                0x1234,
                0x201,
                0x2000_0000,
            ),
            (0x300, 172, 0x7fff, 0, 0x1058, 78, 0x301, 0x2000_0000),
        ] {
            let mut before = snapshot(x16, nzcv);
            before.x[0] = x0;
            before.x[1] = x0 + 1;
            before.x[8] = x8;
            before.x[9] = nzcv;
            before.pc = pc;
            let trace = reply(before, PcConvention::AtSvc);
            let mut expected = before;
            expected.x[0] = result_x0;
            expected.x[1] = result_x1;
            expected.pstate = result_flags;
            expected.pc = pc + 4;
            assert_eq!(trace.before, before);
            assert_eq!(trace.after, expected);
        }
    }

    #[test]
    fn accepts_nonwrapping_pc_boundaries_without_address_space_claims() {
        for (pc, convention, svc_pc, resume_pc) in [
            (0, PcConvention::AtSvc, 0, 4),
            (4, PcConvention::AfterSvc, 0, 4),
            (
                u64::MAX - 7,
                PcConvention::AtSvc,
                u64::MAX - 7,
                u64::MAX - 3,
            ),
            (
                u64::MAX - 3,
                PcConvention::AfterSvc,
                u64::MAX - 7,
                u64::MAX - 3,
            ),
        ] {
            let mut before = snapshot(20, 0);
            before.pc = pc;
            let trace = reply(before, convention);
            assert_eq!(trace.svc_pc, svc_pc);
            assert_eq!(trace.after.pc, resume_pc);
        }
    }

    #[test]
    fn interleaved_snapshots_have_no_shared_register_state() {
        // Pure-data isolation only; this is not a thread/TLS execution test.
        let first = snapshot(20, CARRY);
        let mut second = snapshot(-28, 0x9000_0000);
        second.sp = 0x9000;
        second.x[30] = 0xfeed;
        let expected = reply(first, PcConvention::AtSvc);
        let other = reply(second, PcConvention::AtSvc);
        assert_eq!(reply(first, PcConvention::AtSvc), expected);
        assert_eq!(other.after.sp, second.sp);
        assert_eq!(other.after.x[30], second.x[30]);
        assert_eq!(other.before, second);
    }
}
