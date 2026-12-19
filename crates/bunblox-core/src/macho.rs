//! Bounded metadata inspection, never mapping or executing guest bytes.
use std::io::{Read, Seek, SeekFrom};

const ARM64: u32 = 0x0100_000c;
const MAX_COMMAND_BYTES: u32 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub slice_offset: u64,
    pub slice_size: u64,
    pub cpu_subtype: u32,
    pub file_type: u32,
    pub command_count: u32,
    pub flags: u32,
    pub entry_file_offset: Option<u64>,
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn be_word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn wide(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

pub fn inspect<R: Read + Seek>(reader: &mut R) -> Result<Image, String> {
    let length = reader.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    reader.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut magic = [0; 8];
    reader
        .read_exact(&mut magic)
        .map_err(|_| "truncated Mach-O header")?;
    let (offset, size) = match magic[..4] {
        [0xcf, 0xfa, 0xed, 0xfe] => (0, length),
        [0xca, 0xfe, 0xba, 0xbe] => {
            let count = be_word(&magic, 4) as usize;
            if count == 0 || count > 64 {
                return Err("invalid fat architecture count (limit 64)".into());
            }
            let table_end = 8 + count as u64 * 20;
            if table_end > length {
                return Err("truncated fat table".into());
            }
            let mut table = vec![0; count * 20];
            reader.read_exact(&mut table).map_err(|e| e.to_string())?;
            let mut selected = None;
            let mut ranges = Vec::new();
            for entry in table.chunks_exact(20) {
                let offset = u64::from(be_word(entry, 8));
                let size = u64::from(be_word(entry, 12));
                let align = be_word(entry, 16);
                let end = offset.checked_add(size).ok_or("fat range overflow")?;
                if offset < table_end
                    || size < 32
                    || end > length
                    || align > 31
                    || offset % (1u64 << align) != 0
                {
                    return Err("invalid fat slice range or alignment".into());
                }
                if ranges
                    .iter()
                    .any(|&(start, stop)| offset < stop && end > start)
                {
                    return Err("overlapping fat slices".into());
                }
                ranges.push((offset, end));
                if be_word(entry, 0) == ARM64 && be_word(entry, 4) == 0 && selected.is_none() {
                    selected = Some((offset, size));
                }
            }
            selected.ok_or("no plain ARM64 slice (arm64e is not supported)")?
        }
        _ => {
            return Err("expected little-endian 64-bit Mach-O or big-endian fat32 container".into())
        }
    };
    if size < 32 {
        return Err("truncated 64-bit header".into());
    }
    reader
        .seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let mut header = [0; 32];
    reader.read_exact(&mut header).map_err(|e| e.to_string())?;
    if word(&header, 0) != 0xfeed_facf || word(&header, 4) != ARM64 {
        return Err("slice is not a little-endian ARM64 Mach-O".into());
    }
    let subtype = word(&header, 8);
    if subtype != 0 {
        return Err("only plain ARM64 subtype 0 is supported; arm64e/PAC is not supported".into());
    }
    let count = word(&header, 16);
    let command_bytes = word(&header, 20);
    if count > 65536
        || command_bytes > MAX_COMMAND_BYTES
        || u64::from(command_bytes) + 32 > size
        || u64::from(count) * 8 > u64::from(command_bytes)
    {
        return Err("invalid or excessive load command table".into());
    }
    let mut commands = vec![0; command_bytes as usize];
    reader
        .read_exact(&mut commands)
        .map_err(|e| e.to_string())?;
    let mut cursor = 0usize;
    let mut entry_file_offset = None;
    for _ in 0..count {
        if commands.len() - cursor < 8 {
            return Err("truncated load command".into());
        }
        let command = word(&commands, cursor);
        let command_size = word(&commands, cursor + 4) as usize;
        if command_size < 8 || command_size % 8 != 0 || command_size > commands.len() - cursor {
            return Err("invalid load command size".into());
        }
        if command == 0x8000_0028 {
            if command_size != 24 || entry_file_offset.is_some() {
                return Err("invalid or duplicate LC_MAIN".into());
            }
            let entry = wide(&commands, cursor + 8);
            if entry >= size {
                return Err("LC_MAIN entry outside slice".into());
            }
            entry_file_offset = Some(entry);
        }
        cursor += command_size;
    }
    if cursor != commands.len() {
        return Err("load command count/size mismatch".into());
    }
    Ok(Image {
        slice_offset: offset,
        slice_size: size,
        cpu_subtype: subtype,
        file_type: word(&header, 12),
        command_count: count,
        flags: word(&header, 24),
        entry_file_offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn thin() -> Vec<u8> {
        [0xfeed_facf, ARM64, 0, 2, 0, 0, 0, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect()
    }
    #[test]
    fn inspects_plain_arm64_header() {
        let image = inspect(&mut Cursor::new(thin())).unwrap();
        assert_eq!(image.slice_size, 32);
        assert_eq!(image.file_type, 2);
        assert_eq!(image.entry_file_offset, None);
    }
    #[test]
    fn checks_main_entry() {
        let mut bytes = thin();
        bytes[16..20].copy_from_slice(&1u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&24u32.to_le_bytes());
        bytes.extend(0x8000_0028u32.to_le_bytes());
        bytes.extend(24u32.to_le_bytes());
        bytes.extend(32u64.to_le_bytes());
        bytes.extend(0u64.to_le_bytes());
        assert_eq!(
            inspect(&mut Cursor::new(&bytes)).unwrap().entry_file_offset,
            Some(32)
        );
        bytes[36..40].copy_from_slice(&0u32.to_le_bytes());
        assert!(inspect(&mut Cursor::new(bytes)).is_err());
    }
    #[test]
    fn selects_fat32_arm64_slice() {
        let mut bytes: Vec<u8> = [0xcafe_babe, 1, ARM64, 0, 32, 32, 2]
            .into_iter()
            .flat_map(u32::to_be_bytes)
            .collect();
        bytes.resize(32, 0);
        bytes.extend(thin());
        assert_eq!(inspect(&mut Cursor::new(&bytes)).unwrap().slice_offset, 32);
        bytes[16..20].copy_from_slice(&8u32.to_be_bytes());
        assert!(inspect(&mut Cursor::new(bytes)).is_err());
    }
    #[test]
    fn rejects_truncation_wrong_cpu_pac_and_unbounded_tables() {
        let original = thin();
        for length in 0..32 {
            assert!(inspect(&mut Cursor::new(&original[..length])).is_err());
        }
        for (offset, value) in [(4, 0x0100_0007), (8, 2), (16, u32::MAX), (20, u32::MAX)] {
            let mut bytes = thin();
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(inspect(&mut Cursor::new(bytes)).is_err());
        }
    }
}
