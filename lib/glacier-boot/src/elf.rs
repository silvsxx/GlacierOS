//! ELF64 executable validation for the Glacier Kernel image.
//!
//! This module is pure and safe: it reads little-endian ELF64 headers from a
//! bounded byte slice with checked arithmetic and verifies that the image is a
//! loadable x86_64 executable with a valid Multiboot2 header within the first
//! 32768 bytes. It is host-testable and shared with the image checker tool.

use core::fmt;

use crate::multiboot2::{self, BootError, HEADER_SEARCH_LIMIT};

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const EV_CURRENT: u8 = 1;
pub const ET_EXEC: u16 = 2;
pub const EM_X86_64: u16 = 62;
pub const PT_LOAD: u32 = 1;
pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PF_R: u32 = 4;
pub const ELF64_HEADER_SIZE: usize = 64;
pub const ELF64_PHDR_SIZE: usize = 56;

/// Errors from ELF64 validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfError {
    TooShort,
    BadMagic,
    NotElf64,
    NotLittleEndian,
    BadVersion,
    NotExecutable,
    WrongMachine,
    BadHeaderSize,
    BadProgramHeaderSize,
    ProgramHeaderTableOutOfBounds,
    ProgramHeaderOutOfBounds,
    FileSegmentOutOfBounds,
    MemorySegmentSmallerThanFile,
    EntryNotExecutable,
    Multiboot2(BootError),
}

impl ElfError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooShort => "ELF image is too short",
            Self::BadMagic => "ELF magic is missing",
            Self::NotElf64 => "ELF class is not 64-bit",
            Self::NotLittleEndian => "ELF data encoding is not little-endian",
            Self::BadVersion => "unsupported ELF version",
            Self::NotExecutable => "ELF type is not ET_EXEC",
            Self::WrongMachine => "ELF machine is not EM_X86_64",
            Self::BadHeaderSize => "unexpected ELF header size",
            Self::BadProgramHeaderSize => "unexpected program header entry size",
            Self::ProgramHeaderTableOutOfBounds => "program header table is out of bounds",
            Self::ProgramHeaderOutOfBounds => "program header is out of bounds",
            Self::FileSegmentOutOfBounds => "loadable segment extends beyond the file",
            Self::MemorySegmentSmallerThanFile => "loadable segment memsz is smaller than filesz",
            Self::EntryNotExecutable => "entry point is not inside an executable PT_LOAD segment",
            Self::Multiboot2(_) => "Multiboot2 header is missing or invalid",
        }
    }
}

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Multiboot2(error) => write!(f, "Multiboot2 header: {error}"),
            other => f.write_str(other.as_str()),
        }
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, ElfError> {
    let end = offset.checked_add(2).ok_or(ElfError::TooShort)?;
    let slice = bytes.get(offset..end).ok_or(ElfError::TooShort)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ElfError> {
    let end = offset.checked_add(4).ok_or(ElfError::TooShort)?;
    let slice = bytes.get(offset..end).ok_or(ElfError::TooShort)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, ElfError> {
    let end = offset.checked_add(8).ok_or(ElfError::TooShort)?;
    let slice = bytes.get(offset..end).ok_or(ElfError::TooShort)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

/// Parsed ELF64 header fields relevant to boot validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elf64Header {
    pub elf_type: u16,
    pub machine: u16,
    pub entry: u64,
    pub program_header_offset: u64,
    pub section_header_offset: u64,
    pub flags: u32,
    pub header_size: u16,
    pub program_header_entry_size: u16,
    pub program_header_count: u16,
    pub section_header_entry_size: u16,
    pub section_header_count: u16,
    pub section_name_index: u16,
}

/// One ELF64 program header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramHeader {
    pub segment_type: u32,
    pub flags: u32,
    pub offset: u64,
    pub virtual_address: u64,
    pub physical_address: u64,
    pub file_size: u64,
    pub memory_size: u64,
    pub alignment: u64,
}

/// Validated image summary returned by [`validate_executable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElfValidation {
    pub header: Elf64Header,
    pub program_header_count: usize,
    pub load_segments: usize,
    pub executable_load_segments: usize,
    pub writable_segments: usize,
    pub multiboot2_offset: usize,
    pub multiboot2_length: u32,
    pub lowest_load_address: u64,
    pub highest_load_address: u64,
}

impl ElfValidation {
    /// True when the image contains a writable load segment (needed for BSS).
    pub fn has_writable_segment(&self) -> bool {
        self.writable_segments > 0
    }
}

/// Parse and validate the ELF64 file header.
pub fn parse_header(image: &[u8]) -> Result<Elf64Header, ElfError> {
    if image.len() < ELF64_HEADER_SIZE {
        return Err(ElfError::TooShort);
    }
    if image.get(0..4).ok_or(ElfError::TooShort)? != ELF_MAGIC {
        return Err(ElfError::BadMagic);
    }
    if *image.get(4).ok_or(ElfError::TooShort)? != ELFCLASS64 {
        return Err(ElfError::NotElf64);
    }
    if *image.get(5).ok_or(ElfError::TooShort)? != ELFDATA2LSB {
        return Err(ElfError::NotLittleEndian);
    }
    if *image.get(6).ok_or(ElfError::TooShort)? != EV_CURRENT {
        return Err(ElfError::BadVersion);
    }
    let elf_type = read_u16(image, 16)?;
    if elf_type != ET_EXEC {
        return Err(ElfError::NotExecutable);
    }
    let machine = read_u16(image, 18)?;
    if machine != EM_X86_64 {
        return Err(ElfError::WrongMachine);
    }
    let entry = read_u64(image, 24)?;
    let program_header_offset = read_u64(image, 32)?;
    let section_header_offset = read_u64(image, 40)?;
    let flags = read_u32(image, 48)?;
    let header_size = read_u16(image, 52)?;
    let program_header_entry_size = read_u16(image, 54)?;
    let program_header_count = read_u16(image, 56)?;
    let section_header_entry_size = read_u16(image, 58)?;
    let section_header_count = read_u16(image, 60)?;
    let section_name_index = read_u16(image, 62)?;
    if header_size as usize != ELF64_HEADER_SIZE {
        return Err(ElfError::BadHeaderSize);
    }
    Ok(Elf64Header {
        elf_type,
        machine,
        entry,
        program_header_offset,
        section_header_offset,
        flags,
        header_size,
        program_header_entry_size,
        program_header_count,
        section_header_entry_size,
        section_header_count,
        section_name_index,
    })
}

/// Decode one program header from the file at `offset`.
pub fn parse_program_header(image: &[u8], offset: u64) -> Result<ProgramHeader, ElfError> {
    let offset = usize::try_from(offset).map_err(|_| ElfError::ProgramHeaderOutOfBounds)?;
    let end = offset
        .checked_add(ELF64_PHDR_SIZE)
        .ok_or(ElfError::ProgramHeaderOutOfBounds)?;
    if end > image.len() {
        return Err(ElfError::ProgramHeaderOutOfBounds);
    }
    Ok(ProgramHeader {
        segment_type: read_u32(image, offset)?,
        flags: read_u32(image, offset + 4)?,
        offset: read_u64(image, offset + 8)?,
        virtual_address: read_u64(image, offset + 16)?,
        physical_address: read_u64(image, offset + 24)?,
        file_size: read_u64(image, offset + 32)?,
        memory_size: read_u64(image, offset + 40)?,
        alignment: read_u64(image, offset + 48)?,
    })
}

fn check_program_header_table(image: &[u8], header: &Elf64Header) -> Result<(), ElfError> {
    if header.program_header_count == 0 {
        return Ok(());
    }
    if header.program_header_entry_size as usize != ELF64_PHDR_SIZE {
        return Err(ElfError::BadProgramHeaderSize);
    }
    let table_size = (header.program_header_count as u64)
        .checked_mul(header.program_header_entry_size as u64)
        .ok_or(ElfError::ProgramHeaderTableOutOfBounds)?;
    let table_end = header
        .program_header_offset
        .checked_add(table_size)
        .ok_or(ElfError::ProgramHeaderTableOutOfBounds)?;
    if table_end > image.len() as u64 {
        return Err(ElfError::ProgramHeaderTableOutOfBounds);
    }
    Ok(())
}

fn check_load_segment(image: &[u8], phdr: &ProgramHeader) -> Result<(), ElfError> {
    if phdr.file_size > phdr.memory_size {
        return Err(ElfError::MemorySegmentSmallerThanFile);
    }
    let file_end = phdr
        .offset
        .checked_add(phdr.file_size)
        .ok_or(ElfError::FileSegmentOutOfBounds)?;
    if file_end > image.len() as u64 {
        return Err(ElfError::FileSegmentOutOfBounds);
    }
    let mem_end = phdr
        .virtual_address
        .checked_add(phdr.memory_size)
        .ok_or(ElfError::FileSegmentOutOfBounds)?;
    let _ = mem_end;
    Ok(())
}

/// True when `[start, end)` contains `value`.
fn range_contains(start: u64, end: u64, value: u64) -> bool {
    value >= start && value < end
}

/// Locate and validate the Multiboot2 header within the first 32768 bytes.
pub fn find_multiboot2_header(image: &[u8]) -> Result<(usize, u32), ElfError> {
    let limit = core::cmp::min(image.len(), HEADER_SEARCH_LIMIT);
    let mut offset = 0usize;
    while offset + 16 <= limit {
        if read_u32(image, offset)? == multiboot2::HEADER_MAGIC {
            let length =
                multiboot2::validate_header_at(image, offset).map_err(ElfError::Multiboot2)?;
            return Ok((offset, length));
        }
        offset += 8;
    }
    Err(ElfError::Multiboot2(BootError::BadMagic))
}

/// Validate the full kernel image and locate its Multiboot2 header.
pub fn validate_executable(image: &[u8]) -> Result<ElfValidation, ElfError> {
    let header = parse_header(image)?;
    check_program_header_table(image, &header)?;

    let mut load_segments = 0usize;
    let mut executable_load_segments = 0usize;
    let mut writable_segments = 0usize;
    let mut entry_ok = false;
    let mut lowest = u64::MAX;
    let mut highest = 0u64;

    for index in 0..header.program_header_count as usize {
        let ph_offset = header.program_header_offset
            + (index as u64) * (header.program_header_entry_size as u64);
        let phdr = parse_program_header(image, ph_offset)?;
        if phdr.segment_type != PT_LOAD {
            continue;
        }
        check_load_segment(image, &phdr)?;
        load_segments += 1;
        let is_exec = phdr.flags & PF_X != 0;
        if is_exec {
            executable_load_segments += 1;
        }
        if phdr.flags & PF_W != 0 {
            writable_segments += 1;
        }
        let mem_end = phdr
            .virtual_address
            .checked_add(phdr.memory_size)
            .ok_or(ElfError::FileSegmentOutOfBounds)?;
        if phdr.memory_size > 0 {
            lowest = core::cmp::min(lowest, phdr.virtual_address);
            highest = core::cmp::max(highest, mem_end);
        }
        if is_exec && range_contains(phdr.virtual_address, mem_end, header.entry) {
            entry_ok = true;
        }
    }

    if load_segments == 0 {
        return Err(ElfError::EntryNotExecutable);
    }
    if !entry_ok {
        return Err(ElfError::EntryNotExecutable);
    }
    let (multiboot2_offset, multiboot2_length) = find_multiboot2_header(image)?;
    Ok(ElfValidation {
        header,
        program_header_count: header.program_header_count as usize,
        load_segments,
        executable_load_segments,
        writable_segments,
        multiboot2_offset,
        multiboot2_length,
        lowest_load_address: lowest,
        highest_load_address: highest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    fn write_at(buf: &mut [u8], offset: usize, bytes: &[u8]) {
        buf[offset..offset + bytes.len()].copy_from_slice(bytes);
    }

    /// Build a minimal valid ELF64 x86_64 EXEC image with one RX PT_LOAD at
    /// 0x100000 and a valid Multiboot2 header at file offset 0x100.
    fn valid_image() -> Vec<u8> {
        let mut image = vec![0u8; 0x400];
        image[0..4].copy_from_slice(&ELF_MAGIC);
        image[4] = ELFCLASS64;
        image[5] = ELFDATA2LSB;
        image[6] = EV_CURRENT;
        write_at(&mut image, 16, &ET_EXEC.to_le_bytes());
        write_at(&mut image, 18, &EM_X86_64.to_le_bytes());
        write_at(&mut image, 20, &1u32.to_le_bytes());
        write_at(&mut image, 24, &0x100100u64.to_le_bytes());
        write_at(&mut image, 32, &64u64.to_le_bytes());
        write_at(&mut image, 52, &(ELF64_HEADER_SIZE as u16).to_le_bytes());
        write_at(&mut image, 54, &(ELF64_PHDR_SIZE as u16).to_le_bytes());
        write_at(&mut image, 56, &1u16.to_le_bytes());

        // Program header at offset 64: PT_LOAD RX offset 0 vaddr 0x100000
        // filesz 0x400 memsz 0x400 (covers the header and entry).
        let ph = 64usize;
        write_at(&mut image, ph, &PT_LOAD.to_le_bytes());
        write_at(&mut image, ph + 4, &(PF_R | PF_X).to_le_bytes());
        write_at(&mut image, ph + 8, &0u64.to_le_bytes());
        write_at(&mut image, ph + 16, &0x100000u64.to_le_bytes());
        write_at(&mut image, ph + 24, &0x100000u64.to_le_bytes());
        write_at(&mut image, ph + 32, &0x400u64.to_le_bytes());
        write_at(&mut image, ph + 40, &0x400u64.to_le_bytes());
        write_at(&mut image, ph + 48, &0x1000u64.to_le_bytes());

        // Multiboot2 header at file offset 0x100 (vaddr 0x100100).
        let mb = 0x100usize;
        let length = 24u32;
        let checksum = 0u32
            .wrapping_sub(multiboot2::HEADER_MAGIC)
            .wrapping_sub(multiboot2::HEADER_ARCH_I386)
            .wrapping_sub(length);
        write_at(&mut image, mb, &multiboot2::HEADER_MAGIC.to_le_bytes());
        write_at(
            &mut image,
            mb + 4,
            &multiboot2::HEADER_ARCH_I386.to_le_bytes(),
        );
        write_at(&mut image, mb + 8, &length.to_le_bytes());
        write_at(&mut image, mb + 12, &checksum.to_le_bytes());
        // End tag: type 0, flags 0, size 8.
        image[mb + 16..mb + 24].copy_from_slice(&[0, 0, 0, 0, 8, 0, 0, 0]);
        image
    }

    #[test]
    fn valid_image_passes_validation() {
        let image = valid_image();
        let validation = validate_executable(&image).expect("valid image");
        assert_eq!(validation.header.entry, 0x100100);
        assert_eq!(validation.load_segments, 1);
        assert_eq!(validation.executable_load_segments, 1);
        assert!(!validation.has_writable_segment());
        assert_eq!(validation.multiboot2_offset, 0x100);
        assert_eq!(validation.multiboot2_length, 24);
        assert_eq!(validation.lowest_load_address, 0x100000);
        assert_eq!(validation.highest_load_address, 0x100400);
    }

    #[test]
    fn header_corruption_is_rejected() {
        let mut image = valid_image();
        image[0] = 0;
        assert_eq!(validate_executable(&image), Err(ElfError::BadMagic));

        let mut image = valid_image();
        image[4] = 1;
        assert_eq!(validate_executable(&image), Err(ElfError::NotElf64));

        let mut image = valid_image();
        image[5] = 2;
        assert_eq!(validate_executable(&image), Err(ElfError::NotLittleEndian));

        let mut image = valid_image();
        image[6] = 0;
        assert_eq!(validate_executable(&image), Err(ElfError::BadVersion));

        let mut image = valid_image();
        image[16] = 3;
        assert_eq!(validate_executable(&image), Err(ElfError::NotExecutable));

        let mut image = valid_image();
        write_at(&mut image, 18, &(EM_X86_64.wrapping_add(1)).to_le_bytes());
        assert_eq!(validate_executable(&image), Err(ElfError::WrongMachine));

        let mut image = valid_image();
        write_at(&mut image, 52, &32u16.to_le_bytes());
        assert_eq!(validate_executable(&image), Err(ElfError::BadHeaderSize));

        assert_eq!(validate_executable(&[0u8; 16]), Err(ElfError::TooShort));
    }

    #[test]
    fn program_header_errors_are_rejected() {
        let mut image = valid_image();
        write_at(&mut image, 54, &32u16.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::BadProgramHeaderSize)
        );

        let mut image = valid_image();
        write_at(&mut image, 56, &1000u16.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::ProgramHeaderTableOutOfBounds)
        );

        let mut image = valid_image();
        // filesz > memsz
        write_at(&mut image, 64 + 32, &0x800u64.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::MemorySegmentSmallerThanFile)
        );

        let mut image = valid_image();
        // segment extends past file
        write_at(&mut image, 64 + 32, &0x800u64.to_le_bytes());
        write_at(&mut image, 64 + 40, &0x800u64.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::FileSegmentOutOfBounds)
        );

        let mut image = valid_image();
        // entry outside the executable segment
        write_at(&mut image, 24, &0x200000u64.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::EntryNotExecutable)
        );

        let mut image = valid_image();
        // entry inside segment but segment is not executable
        write_at(&mut image, 64 + 4, &PF_R.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::EntryNotExecutable)
        );
    }

    #[test]
    fn multiboot2_header_must_be_aligned_in_bounds_and_valid() {
        let mut image = valid_image();
        // Move the header to an unaligned offset.
        image[0x100..0x118].fill(0);
        let mb = 0x101usize;
        image[mb..mb + 4].copy_from_slice(&multiboot2::HEADER_MAGIC.to_le_bytes());
        image[mb + 4..mb + 8].copy_from_slice(&multiboot2::HEADER_ARCH_I386.to_le_bytes());
        image[mb + 8..mb + 12].copy_from_slice(&24u32.to_le_bytes());
        image[mb + 12..mb + 16].copy_from_slice(&0u32.to_le_bytes());
        image[mb + 16..mb + 24].copy_from_slice(&[0, 0, 0, 0, 8, 0, 0, 0]);
        assert!(matches!(
            validate_executable(&image),
            Err(ElfError::Multiboot2(BootError::BadMagic))
        ));

        let mut image = valid_image();
        image[0x100..0x118].fill(0);
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::Multiboot2(BootError::BadMagic))
        );

        let mut image = valid_image();
        // Break the checksum.
        image[0x10C] ^= 0x55;
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::Multiboot2(BootError::BadMagic))
        );

        // Header beyond the 32768-byte search window is not found even if the
        // ELF segment that contains it is valid.
        let mut image = valid_image();
        image.resize(0x9000, 0);
        let mb = 0x8000usize;
        let header = &image[0x100..0x118].to_vec();
        image[mb..mb + 24].copy_from_slice(header);
        image[0x100..0x118].fill(0);
        write_at(&mut image, 64 + 32, &0x9000u64.to_le_bytes());
        write_at(&mut image, 64 + 40, &0x9000u64.to_le_bytes());
        assert_eq!(
            validate_executable(&image),
            Err(ElfError::Multiboot2(BootError::BadMagic))
        );
    }
}
