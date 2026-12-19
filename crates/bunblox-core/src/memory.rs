//! Alignment arithmetic only: this module does not map or protect host memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLayout {
    pub guest: u64,
    pub host: u64,
}

impl PageLayout {
    pub fn new(guest: u64, host: u64) -> Result<Self, &'static str> {
        if !matches!(guest, 4096 | 16384) || !matches!(host, 4096 | 16384 | 65536) {
            return Err("unsupported page size");
        }
        Ok(Self { guest, host })
    }

    /// Host-aligned range containing a guest range. No permissions are implied.
    pub fn covering_host_range(&self, address: u64, length: u64) -> Option<(u64, u64)> {
        if length == 0 {
            return None;
        }
        let start = address & !(self.host - 1);
        let end = address.checked_add(length)?;
        let aligned_end = end.checked_add(self.host - 1)? & !(self.host - 1);
        Some((start, aligned_end.checked_sub(start)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_guest_subpages_without_claiming_isolation() {
        let pages = PageLayout::new(4096, 16384).unwrap();
        assert_eq!(pages.covering_host_range(4096, 4096), Some((0, 16384)));
        assert_eq!(
            pages.covering_host_range(16384, 16384),
            Some((16384, 16384))
        );
    }
    #[test]
    fn rejects_overflow_and_empty_ranges() {
        let pages = PageLayout::new(16384, 4096).unwrap();
        assert_eq!(pages.covering_host_range(u64::MAX, 1), None);
        assert_eq!(pages.covering_host_range(0, 0), None);
        assert!(PageLayout::new(8192, 4096).is_err());
    }
}
