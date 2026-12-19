//! Darwin ARM64 uses x16 for its trap number; Linux AArch64 uses x8.
//! Classifying a captured register is NOT syscall interception or translation.
#[derive(Debug, PartialEq, Eq)]
pub enum Trap {
    Bsd(u32),
    Mach(u32),
    Platform,
    Unsupported(i64),
}

pub fn classify_arm64_x16(number: i64) -> Trap {
    match number {
        i64::MIN..=-1 => match number.checked_neg().and_then(|n| u32::try_from(n).ok()) {
            Some(n) => Trap::Mach(n),
            None => Trap::Unsupported(number),
        },
        0..=0x7fff => Trap::Bsd(number as u32),
        0x8000_0000 => Trap::Platform,
        _ => Trap::Unsupported(number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_trap_namespaces() {
        assert_eq!(classify_arm64_x16(4), Trap::Bsd(4));
        assert_eq!(classify_arm64_x16(-31), Trap::Mach(31));
        assert_eq!(classify_arm64_x16(0x8000_0000), Trap::Platform);
        assert_eq!(classify_arm64_x16(i64::MIN), Trap::Unsupported(i64::MIN));
        assert_eq!(
            classify_arm64_x16(0x0200_0004),
            Trap::Unsupported(0x0200_0004)
        );
    }

    #[test]
    fn classifies_authored_fixture_numbers() {
        // Values loaded into x16 by fixtures/arm64/traps.s, not Linux x8.
        assert_eq!(classify_arm64_x16(20), Trap::Bsd(20));
        assert_eq!(classify_arm64_x16(-28), Trap::Mach(28));
        // Classification does not mean a syscall is implemented or valid.
        assert_eq!(classify_arm64_x16(0x7fff), Trap::Bsd(0x7fff));
    }

    #[test]
    fn bounds_namespace_values_without_truncation() {
        assert_eq!(classify_arm64_x16(0), Trap::Bsd(0));
        assert_eq!(classify_arm64_x16(-1), Trap::Mach(1));
        assert_eq!(
            classify_arm64_x16(-i64::from(u32::MAX)),
            Trap::Mach(u32::MAX)
        );
        for number in [-i64::from(u32::MAX) - 1, 0x8000, 0x8000_0001, i64::MAX] {
            assert_eq!(classify_arm64_x16(number), Trap::Unsupported(number));
        }
    }
}
