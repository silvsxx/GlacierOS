//! Multiboot2 v2.0 protocol constants, header validation helpers, boot
//! information parser and memory-map normalization.
//!
//! Reference: Multiboot2 Specification version 2.0 (GNU GRUB), sections 3.1,
//! 3.3 and 3.6. This is an original implementation; no third-party code is
//! copied. All parsing operates on byte slices with checked arithmetic.

use core::fmt;

/// Magic value passed in EAX by a Multiboot2-compliant bootloader (spec 3.3).
pub const BOOTLOADER_MAGIC: u32 = 0x36D7_6289;
/// Magic value of the Multiboot2 header in the OS image (spec 3.1.2).
pub const HEADER_MAGIC: u32 = 0xE852_50D6;
/// Header architecture field value for 32-bit protected mode i386 (chosen path).
pub const HEADER_ARCH_I386: u32 = 0;
/// Multiboot2 header must be completely contained in the first 32768 bytes.
pub const HEADER_SEARCH_LIMIT: usize = 32768;
/// Sanity bound for the boot information structure accepted by this parser.
/// Real boot information is a few KiB; this prevents absurd `total_size` values
/// from being trusted.
pub const MAX_BOOT_INFO_SIZE: u32 = 4 * 1024 * 1024;

// Boot information tag types (spec 3.6).
pub const TAG_END: u32 = 0;
pub const TAG_BOOT_COMMAND_LINE: u32 = 1;
pub const TAG_BOOTLOADER_NAME: u32 = 2;
pub const TAG_MODULE: u32 = 3;
pub const TAG_BASIC_MEMORY_INFO: u32 = 4;
pub const TAG_BIOS_BOOT_DEVICE: u32 = 5;
pub const TAG_MEMORY_MAP: u32 = 6;
pub const TAG_VBE_INFO: u32 = 7;
pub const TAG_FRAMEBUFFER_INFO: u32 = 8;
pub const TAG_ELF_SYMBOLS: u32 = 9;
pub const TAG_APM_TABLE: u32 = 10;
pub const TAG_EFI_I386_SYSTEM_TABLE: u32 = 11;
pub const TAG_EFI_AMD64_SYSTEM_TABLE: u32 = 12;
pub const TAG_SMBIOS_TABLES: u32 = 13;
pub const TAG_ACPI_OLD_RSDP: u32 = 14;
pub const TAG_ACPI_NEW_RSDP: u32 = 15;
pub const TAG_NETWORKING_INFO: u32 = 16;
pub const TAG_EFI_MEMORY_MAP: u32 = 17;
pub const TAG_EFI_BOOT_SERVICES_NOT_TERMINATED: u32 = 18;
pub const TAG_EFI_I386_IMAGE_HANDLE: u32 = 19;
pub const TAG_EFI_AMD64_IMAGE_HANDLE: u32 = 20;
pub const TAG_IMAGE_LOAD_BASE: u32 = 21;

// Memory map region types (spec 3.6.8).
pub const MEMORY_TYPE_AVAILABLE: u32 = 1;
pub const MEMORY_TYPE_ACPI_RECLAIMABLE: u32 = 3;
pub const MEMORY_TYPE_HIBERNATION: u32 = 4;
pub const MEMORY_TYPE_DEFECTIVE: u32 = 5;

/// Errors produced by Multiboot2 header/boot-info validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootError {
    BadMagic,
    NullPointer,
    MisalignedPointer,
    PointerOutOfRange,
    TooShort,
    TooLarge,
    Truncated,
    TagOutOfBounds,
    InvalidTagSize,
    MissingEndTag,
    InvalidEndTag,
    UnexpectedTrailingData,
    InvalidUtf8,
    UnterminatedString,
    InvalidMemoryMapEntrySize,
    MemoryMapSizeMismatch,
    MemoryMapOverflow,
    InvalidModuleRange,
    InvalidFramebuffer,
    InvalidAcpiRsdp,
}

impl BootError {
    /// Stable short description used in logs and test failures.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadMagic => "invalid Multiboot2 magic",
            Self::NullPointer => "boot information pointer is null",
            Self::MisalignedPointer => "boot information pointer is not 8-byte aligned",
            Self::PointerOutOfRange => "boot information pointer is out of range",
            Self::TooShort => "boot information is too short",
            Self::TooLarge => "boot information size exceeds the accepted bound",
            Self::Truncated => "boot information is truncated",
            Self::TagOutOfBounds => "tag extends outside boot information bounds",
            Self::InvalidTagSize => "invalid tag size",
            Self::MissingEndTag => "missing terminating tag",
            Self::InvalidEndTag => "invalid terminating tag",
            Self::UnexpectedTrailingData => "unexpected bytes after terminating tag",
            Self::InvalidUtf8 => "string is not valid UTF-8",
            Self::UnterminatedString => "string is not NUL-terminated within tag bounds",
            Self::InvalidMemoryMapEntrySize => "invalid memory map entry_size",
            Self::MemoryMapSizeMismatch => "memory map entries do not match tag size",
            Self::MemoryMapOverflow => "memory map entry base + length overflows",
            Self::InvalidModuleRange => "module end is before module start",
            Self::InvalidFramebuffer => "invalid framebuffer tag contents",
            Self::InvalidAcpiRsdp => "invalid ACPI RSDP tag contents",
        }
    }
}

impl fmt::Display for BootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let slice = bytes.get(offset..end)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

/// Validate the value of the Multiboot2 entry magic (EAX on entry).
pub fn validate_boot_magic(magic: u32) -> Result<(), BootError> {
    if magic == BOOTLOADER_MAGIC {
        Ok(())
    } else {
        Err(BootError::BadMagic)
    }
}

/// Validate the physical address of the boot information structure passed in
/// EBX (32-bit value, 8-byte aligned, non-null, and at least 16 readable bytes
/// below the 4 GiB boundary for the fixed boot information header).
pub fn validate_boot_info_pointer(addr: u32) -> Result<(), BootError> {
    if addr == 0 {
        return Err(BootError::NullPointer);
    }
    if (addr & 7) != 0 {
        return Err(BootError::MisalignedPointer);
    }
    if addr > u32::MAX - 15 {
        return Err(BootError::PointerOutOfRange);
    }
    Ok(())
}

/// Read and sanity-check `total_size` from the first 8 bytes of boot info.
pub fn read_total_size(header: &[u8]) -> Result<u32, BootError> {
    let total = read_u32(header, 0).ok_or(BootError::TooShort)?;
    if total < 16 {
        return Err(BootError::TooShort);
    }
    if total > MAX_BOOT_INFO_SIZE {
        return Err(BootError::TooLarge);
    }
    Ok(total)
}

/// Validate a Multiboot2 header located at `image[offset..]`.
///
/// Rules enforced: 8-byte alignment, magic, architecture `0` (i386 protected
/// mode), header length, 32-bit checksum zero sum, tag bounds and 8-byte tag
/// alignment, and a terminating tag of type 0 size 8 at the exact end.
pub fn validate_header_at(image: &[u8], offset: usize) -> Result<u32, BootError> {
    if (offset & 7) != 0 {
        return Err(BootError::MisalignedPointer);
    }
    let magic = read_u32(image, offset).ok_or(BootError::TooShort)?;
    if magic != HEADER_MAGIC {
        return Err(BootError::BadMagic);
    }
    let arch = read_u32(image, offset + 4).ok_or(BootError::TooShort)?;
    if arch != HEADER_ARCH_I386 {
        return Err(BootError::BadMagic);
    }
    let header_length = read_u32(image, offset + 8).ok_or(BootError::TooShort)?;
    let checksum = read_u32(image, offset + 12).ok_or(BootError::TooShort)?;
    if header_length < 16 {
        return Err(BootError::InvalidTagSize);
    }
    let end = offset
        .checked_add(header_length as usize)
        .ok_or(BootError::PointerOutOfRange)?;
    if end > HEADER_SEARCH_LIMIT || end > image.len() {
        return Err(BootError::Truncated);
    }
    let sum = magic
        .wrapping_add(arch)
        .wrapping_add(header_length)
        .wrapping_add(checksum);
    if sum != 0 {
        return Err(BootError::BadMagic);
    }

    let mut cursor = offset + 16;
    loop {
        let tag_type = read_u16(image, cursor).ok_or(BootError::Truncated)?;
        let tag_size = read_u32(image, cursor + 4).ok_or(BootError::Truncated)?;
        if tag_type == 0 && tag_size != 8 {
            return Err(BootError::InvalidEndTag);
        }
        if tag_size < 8 {
            return Err(BootError::InvalidTagSize);
        }
        let tag_end = cursor
            .checked_add(tag_size as usize)
            .ok_or(BootError::PointerOutOfRange)?;
        if tag_end > end {
            return Err(BootError::TagOutOfBounds);
        }
        if tag_type == 0 {
            if tag_end != end {
                return Err(BootError::UnexpectedTrailingData);
            }
            return Ok(header_length);
        }
        let next = (tag_end + 7) & !7usize;
        if next > end {
            return Err(BootError::TagOutOfBounds);
        }
        cursor = next;
    }
}

/// Validated boot information extracted from a Multiboot2 structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootInfo<'a> {
    pub total_size: u32,
    pub command_line: Option<&'a str>,
    pub bootloader_name: Option<&'a str>,
    pub basic_memory: Option<BasicMemoryInfo>,
    pub memory_map: Option<MemoryMap<'a>>,
    pub module_count: usize,
    pub framebuffer: Option<FramebufferInfo>,
    pub acpi_rsdp_v1: bool,
    pub acpi_rsdp_v2: bool,
    pub efi_i386_system_table: bool,
    pub efi_amd64_system_table: bool,
    pub efi_memory_map: bool,
    pub efi_boot_services_not_terminated: bool,
    pub unknown_tags_ignored: usize,
}

/// Basic memory information tag (type 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicMemoryInfo {
    pub mem_lower_kib: u32,
    pub mem_upper_kib: u32,
}

/// Framebuffer information tag (type 8), validated basic fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramebufferInfo {
    pub addr: u64,
    pub pitch: u32,
    pub width: u32,
    pub height: u32,
    pub bpp: u8,
    pub fb_type: u8,
}

/// A validated memory map entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryMapEntry {
    pub base_addr: u64,
    pub length: u64,
    pub end_addr: u64,
    pub region_type: u32,
}

/// Validated view over the memory map tag payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryMap<'a> {
    entries: &'a [u8],
    entry_size: u32,
    entry_version: u32,
    entry_count: usize,
}

impl<'a> MemoryMap<'a> {
    fn from_payload(payload: &'a [u8]) -> Result<Self, BootError> {
        if payload.len() < 8 {
            return Err(BootError::InvalidTagSize);
        }
        let entry_size = read_u32(payload, 0).ok_or(BootError::TooShort)?;
        let entry_version = read_u32(payload, 4).ok_or(BootError::TooShort)?;
        if entry_size < 24 || (entry_size % 8) != 0 {
            return Err(BootError::InvalidMemoryMapEntrySize);
        }
        let entries = payload.get(8..).ok_or(BootError::TooShort)?;
        let entry_size_usize = entry_size as usize;
        if entries.len() % entry_size_usize != 0 {
            return Err(BootError::MemoryMapSizeMismatch);
        }
        let entry_count = entries.len() / entry_size_usize;
        let map = Self {
            entries,
            entry_size,
            entry_version,
            entry_count,
        };
        for index in 0..entry_count {
            let (base, length, _) = map.raw_entry(index).ok_or(BootError::Truncated)?;
            if base.checked_add(length).is_none() {
                return Err(BootError::MemoryMapOverflow);
            }
        }
        Ok(map)
    }

    /// Number of memory map entries.
    pub fn entry_count(&self) -> usize {
        self.entry_count
    }

    /// True when the memory map tag contains zero entries.
    pub fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    /// `entry_size` field (multiple of 8, at least 24).
    pub fn entry_size(&self) -> u32 {
        self.entry_size
    }

    /// `entry_version` field.
    pub fn entry_version(&self) -> u32 {
        self.entry_version
    }

    fn raw_entry(&self, index: usize) -> Option<(u64, u64, u32)> {
        let offset = index.checked_mul(self.entry_size as usize)?;
        let entry = self
            .entries
            .get(offset..offset.checked_add(self.entry_size as usize)?)?;
        let base = read_u64(entry, 0)?;
        let length = read_u64(entry, 8)?;
        let region_type = read_u32(entry, 16)?;
        Some((base, length, region_type))
    }

    /// Return a validated entry by index.
    pub fn get(&self, index: usize) -> Option<MemoryMapEntry> {
        if index >= self.entry_count {
            return None;
        }
        let (base_addr, length, region_type) = self.raw_entry(index)?;
        let end_addr = base_addr.checked_add(length)?;
        Some(MemoryMapEntry {
            base_addr,
            length,
            end_addr,
            region_type,
        })
    }

    /// Iterate over all validated entries.
    pub fn iter(&self) -> MemoryMapIter<'a> {
        MemoryMapIter {
            map: *self,
            index: 0,
        }
    }
}

/// Iterator over validated memory map entries.
#[derive(Debug, Clone)]
pub struct MemoryMapIter<'a> {
    map: MemoryMap<'a>,
    index: usize,
}

impl Iterator for MemoryMapIter<'_> {
    type Item = MemoryMapEntry;

    fn next(&mut self) -> Option<Self::Item> {
        let entry = self.map.get(self.index)?;
        self.index += 1;
        Some(entry)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.map.entry_count.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for MemoryMapIter<'_> {}

/// Parse and validate a Multiboot2 boot information byte buffer.
///
/// The buffer must contain at least `total_size` bytes as declared in the
/// fixed header; trailing bytes beyond `total_size` are ignored.
pub fn parse(bytes: &[u8]) -> Result<BootInfo<'_>, BootError> {
    let total_size = read_total_size(bytes)?;
    if bytes.len() < total_size as usize {
        return Err(BootError::Truncated);
    }
    let boot = bytes
        .get(..total_size as usize)
        .ok_or(BootError::Truncated)?;

    let mut info = BootInfo {
        total_size,
        command_line: None,
        bootloader_name: None,
        basic_memory: None,
        memory_map: None,
        module_count: 0,
        framebuffer: None,
        acpi_rsdp_v1: false,
        acpi_rsdp_v2: false,
        efi_i386_system_table: false,
        efi_amd64_system_table: false,
        efi_memory_map: false,
        efi_boot_services_not_terminated: false,
        unknown_tags_ignored: 0,
    };

    let mut offset = 8usize;
    loop {
        if offset >= boot.len() {
            return Err(BootError::MissingEndTag);
        }
        let tag_type = read_u32(boot, offset).ok_or(BootError::TagOutOfBounds)?;
        let tag_size = read_u32(boot, offset + 4).ok_or(BootError::TagOutOfBounds)?;
        if tag_size < 8 {
            return Err(BootError::InvalidTagSize);
        }
        let tag_end = offset
            .checked_add(tag_size as usize)
            .ok_or(BootError::TagOutOfBounds)?;
        if tag_end > boot.len() {
            return Err(BootError::TagOutOfBounds);
        }
        let payload = boot
            .get(offset + 8..tag_end)
            .ok_or(BootError::TagOutOfBounds)?;

        if tag_type == TAG_END {
            if tag_size != 8 {
                return Err(BootError::InvalidEndTag);
            }
            if tag_end != boot.len() {
                return Err(BootError::UnexpectedTrailingData);
            }
            break;
        }

        match tag_type {
            TAG_BOOT_COMMAND_LINE => {
                let text = parse_cstr(payload)?;
                if info.command_line.is_none() {
                    info.command_line = Some(text);
                }
            }
            TAG_BOOTLOADER_NAME => {
                let text = parse_cstr(payload)?;
                if info.bootloader_name.is_none() {
                    info.bootloader_name = Some(text);
                }
            }
            TAG_MODULE => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
                let mod_start = read_u32(payload, 0).ok_or(BootError::TooShort)?;
                let mod_end = read_u32(payload, 4).ok_or(BootError::TooShort)?;
                if mod_end < mod_start {
                    return Err(BootError::InvalidModuleRange);
                }
                let name = payload.get(8..).ok_or(BootError::TooShort)?;
                let _ = parse_cstr(name)?;
                info.module_count = info.module_count.saturating_add(1);
            }
            TAG_BASIC_MEMORY_INFO => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
                let mem_lower_kib = read_u32(payload, 0).ok_or(BootError::TooShort)?;
                let mem_upper_kib = read_u32(payload, 4).ok_or(BootError::TooShort)?;
                info.basic_memory = Some(BasicMemoryInfo {
                    mem_lower_kib,
                    mem_upper_kib,
                });
            }
            TAG_BIOS_BOOT_DEVICE => {
                if payload.len() < 12 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_MEMORY_MAP => {
                let map = MemoryMap::from_payload(payload)?;
                info.memory_map = Some(map);
            }
            TAG_VBE_INFO => {
                if payload.len() < 776 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_FRAMEBUFFER_INFO => {
                let fb = parse_framebuffer(payload)?;
                info.framebuffer = Some(fb);
            }
            TAG_ELF_SYMBOLS => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_APM_TABLE => {
                if payload.len() < 20 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_EFI_I386_SYSTEM_TABLE => {
                if payload.len() < 4 {
                    return Err(BootError::InvalidTagSize);
                }
                info.efi_i386_system_table = true;
            }
            TAG_EFI_AMD64_SYSTEM_TABLE => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
                info.efi_amd64_system_table = true;
            }
            TAG_SMBIOS_TABLES => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_ACPI_OLD_RSDP => {
                validate_rsdp(payload, 20)?;
                info.acpi_rsdp_v1 = true;
            }
            TAG_ACPI_NEW_RSDP => {
                validate_rsdp(payload, 36)?;
                info.acpi_rsdp_v2 = true;
            }
            TAG_NETWORKING_INFO => {}
            TAG_EFI_MEMORY_MAP => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
                info.efi_memory_map = true;
            }
            TAG_EFI_BOOT_SERVICES_NOT_TERMINATED => {
                if !payload.is_empty() {
                    return Err(BootError::InvalidTagSize);
                }
                info.efi_boot_services_not_terminated = true;
            }
            TAG_EFI_I386_IMAGE_HANDLE => {
                if payload.len() < 4 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_EFI_AMD64_IMAGE_HANDLE => {
                if payload.len() < 8 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            TAG_IMAGE_LOAD_BASE => {
                if payload.len() < 4 {
                    return Err(BootError::InvalidTagSize);
                }
            }
            _ => {
                info.unknown_tags_ignored = info.unknown_tags_ignored.saturating_add(1);
            }
        }

        let next = (tag_end + 7) & !7usize;
        if next > boot.len() {
            return Err(BootError::TagOutOfBounds);
        }
        offset = next;
    }

    Ok(info)
}

fn parse_cstr(payload: &[u8]) -> Result<&str, BootError> {
    let nul = payload
        .iter()
        .position(|&byte| byte == 0)
        .ok_or(BootError::UnterminatedString)?;
    let text = payload.get(..nul).ok_or(BootError::UnterminatedString)?;
    core::str::from_utf8(text).map_err(|_| BootError::InvalidUtf8)
}

fn parse_framebuffer(payload: &[u8]) -> Result<FramebufferInfo, BootError> {
    if payload.len() < 23 {
        return Err(BootError::InvalidTagSize);
    }
    let addr = read_u64(payload, 0).ok_or(BootError::InvalidFramebuffer)?;
    let pitch = read_u32(payload, 8).ok_or(BootError::InvalidFramebuffer)?;
    let width = read_u32(payload, 12).ok_or(BootError::InvalidFramebuffer)?;
    let height = read_u32(payload, 16).ok_or(BootError::InvalidFramebuffer)?;
    let bpp = *payload.get(20).ok_or(BootError::InvalidFramebuffer)?;
    let fb_type = *payload.get(21).ok_or(BootError::InvalidFramebuffer)?;
    if width == 0 || height == 0 || pitch == 0 || bpp == 0 || bpp > 64 || fb_type > 2 {
        return Err(BootError::InvalidFramebuffer);
    }
    let bytes_per_pixel = u32::from(bpp).div_ceil(8);
    let min_pitch = width
        .checked_mul(bytes_per_pixel)
        .ok_or(BootError::InvalidFramebuffer)?;
    if pitch < min_pitch {
        return Err(BootError::InvalidFramebuffer);
    }
    match fb_type {
        0 => {
            if payload.len() < 23 + 4 {
                return Err(BootError::InvalidFramebuffer);
            }
        }
        1 => {
            if payload.len() < 23 + 6 {
                return Err(BootError::InvalidFramebuffer);
            }
        }
        2 => {
            if bpp != 16 {
                return Err(BootError::InvalidFramebuffer);
            }
        }
        _ => return Err(BootError::InvalidFramebuffer),
    }
    Ok(FramebufferInfo {
        addr,
        pitch,
        width,
        height,
        bpp,
        fb_type,
    })
}

fn validate_rsdp(payload: &[u8], minimum_len: usize) -> Result<(), BootError> {
    if payload.len() < minimum_len {
        return Err(BootError::InvalidTagSize);
    }
    let signature = payload.get(0..8).ok_or(BootError::InvalidAcpiRsdp)?;
    if signature != b"RSD PTR " {
        return Err(BootError::InvalidAcpiRsdp);
    }
    Ok(())
}

/// Normalized memory region kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRegionKind {
    Usable,
    AcpiReclaimable,
    HibernationReserve,
    Defective,
    Reserved,
}

impl MemoryRegionKind {
    /// Map a Multiboot2 memory-map type value to a normalized kind.
    pub fn from_type(region_type: u32) -> Self {
        match region_type {
            MEMORY_TYPE_AVAILABLE => Self::Usable,
            MEMORY_TYPE_ACPI_RECLAIMABLE => Self::AcpiReclaimable,
            MEMORY_TYPE_HIBERNATION => Self::HibernationReserve,
            MEMORY_TYPE_DEFECTIVE => Self::Defective,
            _ => Self::Reserved,
        }
    }
}

/// A normalized memory region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRegion {
    pub base_addr: u64,
    pub length: u64,
    pub kind: MemoryRegionKind,
}

impl MemoryRegion {
    /// Address one byte past the region (validated during construction).
    pub fn end_addr(&self) -> u64 {
        self.base_addr.saturating_add(self.length)
    }
}

/// Memory-map summary produced while normalizing entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemorySummary {
    pub entry_count: usize,
    pub normalized_regions: usize,
    pub zero_length_entries: usize,
    pub usable_bytes: u64,
    pub acpi_reclaimable_bytes: u64,
    pub hibernation_bytes: u64,
    pub defective_bytes: u64,
    pub reserved_bytes: u64,
    pub total_bytes: u64,
}

/// Errors produced by memory-map normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeError {
    RegionCapacity,
    TotalOverflow,
}

impl NormalizeError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RegionCapacity => "normalized region output capacity exceeded",
            Self::TotalOverflow => "memory-map byte totals overflow",
        }
    }
}

impl fmt::Display for NormalizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

fn add_total(total: &mut u64, length: u64) -> Result<(), NormalizeError> {
    *total = total
        .checked_add(length)
        .ok_or(NormalizeError::TotalOverflow)?;
    Ok(())
}

fn add_for_kind(
    summary: &mut MemorySummary,
    kind: MemoryRegionKind,
    length: u64,
) -> Result<(), NormalizeError> {
    match kind {
        MemoryRegionKind::Usable => add_total(&mut summary.usable_bytes, length)?,
        MemoryRegionKind::AcpiReclaimable => {
            add_total(&mut summary.acpi_reclaimable_bytes, length)?
        }
        MemoryRegionKind::HibernationReserve => add_total(&mut summary.hibernation_bytes, length)?,
        MemoryRegionKind::Defective => add_total(&mut summary.defective_bytes, length)?,
        MemoryRegionKind::Reserved => add_total(&mut summary.reserved_bytes, length)?,
    }
    add_total(&mut summary.total_bytes, length)
}

fn normalize_impl(
    map: &MemoryMap<'_>,
    mut out: Option<&mut [MemoryRegion]>,
) -> Result<MemorySummary, NormalizeError> {
    let mut summary = MemorySummary::default();
    for entry in map.iter() {
        summary.entry_count = summary.entry_count.saturating_add(1);
        if entry.length == 0 {
            summary.zero_length_entries = summary.zero_length_entries.saturating_add(1);
            continue;
        }
        let kind = MemoryRegionKind::from_type(entry.region_type);
        add_for_kind(&mut summary, kind, entry.length)?;

        if let Some(regions) = out.as_deref_mut() {
            let mut merged = false;
            if summary.normalized_regions > 0
                && let Some(last) = regions.get_mut(summary.normalized_regions - 1)
                && last.kind == kind
                && last.end_addr() == entry.base_addr
            {
                last.length = last
                    .length
                    .checked_add(entry.length)
                    .ok_or(NormalizeError::TotalOverflow)?;
                merged = true;
            }
            if !merged {
                let region = MemoryRegion {
                    base_addr: entry.base_addr,
                    length: entry.length,
                    kind,
                };
                let slot = regions
                    .get_mut(summary.normalized_regions)
                    .ok_or(NormalizeError::RegionCapacity)?;
                *slot = region;
                summary.normalized_regions = summary.normalized_regions.saturating_add(1);
            }
        } else {
            summary.normalized_regions = summary.normalized_regions.saturating_add(1);
        }
    }
    Ok(summary)
}

/// Normalize a validated memory map into a caller-provided fixed buffer.
///
/// Adjacent entries of the same kind (in ascending map order) are merged.
/// Zero-length entries are counted and skipped. Totals use checked arithmetic.
/// This is not an allocator; reservations and overlap resolution belong to
/// Fusion 2.0.0.
pub fn normalize_memory_map(
    map: &MemoryMap<'_>,
    out: &mut [MemoryRegion],
) -> Result<MemorySummary, NormalizeError> {
    normalize_impl(map, Some(out))
}

/// Summarize a validated memory map without storing normalized regions.
pub fn summarize_memory_map(map: &MemoryMap<'_>) -> Result<MemorySummary, NormalizeError> {
    normalize_impl(map, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    const END_TAG: [u8; 8] = [0, 0, 0, 0, 8, 0, 0, 0];

    fn push_u32(buf: &mut Vec<u8>, value: u32) {
        buf.extend_from_slice(&value.to_le_bytes());
    }

    fn push_u64(buf: &mut Vec<u8>, value: u64) {
        buf.extend_from_slice(&value.to_le_bytes());
    }

    fn minimal_boot_info() -> Vec<u8> {
        let mut buf = Vec::new();
        push_u32(&mut buf, 16);
        push_u32(&mut buf, 0);
        buf.extend_from_slice(&END_TAG);
        buf
    }

    fn add_tag(buf: &mut Vec<u8>, tag_type: u32, payload: &[u8]) {
        let size = 8 + payload.len();
        push_u32(buf, tag_type);
        push_u32(buf, size as u32);
        buf.extend_from_slice(payload);
        while !buf.len().is_multiple_of(8) {
            buf.push(0);
        }
    }

    fn finish_boot_info(buf: &mut Vec<u8>) {
        buf.extend_from_slice(&END_TAG);
        let total = buf.len() as u32;
        buf[0..4].copy_from_slice(&total.to_le_bytes());
    }

    fn memory_map_payload(entry_size: u32, version: u32, entries: &[(u64, u64, u32)]) -> Vec<u8> {
        let mut payload = Vec::new();
        push_u32(&mut payload, entry_size);
        push_u32(&mut payload, version);
        for &(base, length, region_type) in entries {
            push_u64(&mut payload, base);
            push_u64(&mut payload, length);
            push_u32(&mut payload, region_type);
            push_u32(&mut payload, 0);
            let mut pad = (entry_size as usize).saturating_sub(24);
            while pad > 0 {
                payload.push(0);
                pad -= 1;
            }
        }
        payload
    }

    #[test]
    fn magic_and_pointer_validation() {
        assert_eq!(validate_boot_magic(BOOTLOADER_MAGIC), Ok(()));
        assert_eq!(validate_boot_magic(0x2BADB002), Err(BootError::BadMagic));
        assert_eq!(validate_boot_info_pointer(0), Err(BootError::NullPointer));
        assert_eq!(
            validate_boot_info_pointer(0x1004),
            Err(BootError::MisalignedPointer)
        );
        assert_eq!(
            validate_boot_info_pointer(0xFFFF_FFF8),
            Err(BootError::PointerOutOfRange)
        );
        assert_eq!(validate_boot_info_pointer(0x100000), Ok(()));
    }

    #[test]
    fn minimal_boot_info_parses() {
        let buf = minimal_boot_info();
        let info = parse(&buf).expect("minimal boot info must parse");
        assert_eq!(info.total_size, 16);
        assert!(info.command_line.is_none());
        assert!(info.memory_map.is_none());
        assert_eq!(info.module_count, 0);
        assert_eq!(info.unknown_tags_ignored, 0);
    }

    #[test]
    fn efi_tags_are_reported() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_EFI_AMD64_SYSTEM_TABLE, &[0u8; 8]);
        add_tag(&mut buf, TAG_EFI_MEMORY_MAP, &[0u8; 8]);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("EFI boot info must parse");
        assert!(info.efi_amd64_system_table);
        assert!(!info.efi_i386_system_table);
        assert!(info.efi_memory_map);
        assert!(!info.efi_boot_services_not_terminated);

        let mut i386 = Vec::new();
        push_u32(&mut i386, 0);
        push_u32(&mut i386, 0);
        add_tag(&mut i386, TAG_EFI_I386_SYSTEM_TABLE, &[0u8; 4]);
        finish_boot_info(&mut i386);
        let info = parse(&i386).expect("EFI i386 boot info must parse");
        assert!(info.efi_i386_system_table);
        assert!(!info.efi_amd64_system_table);
        assert!(!info.efi_memory_map);
    }

    #[test]
    fn total_size_errors() {
        assert_eq!(parse(&[0u8; 4]), Err(BootError::TooShort));
        let mut buf = minimal_boot_info();
        buf[0..4].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::TooShort));
        let mut buf = minimal_boot_info();
        buf[0..4].copy_from_slice(&0x00FF_FFFFu32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::TooLarge));
        let mut buf = minimal_boot_info();
        buf[0..4].copy_from_slice(&64u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::Truncated));
    }

    #[test]
    fn tag_size_and_terminator_validation() {
        let mut buf = minimal_boot_info();
        buf.truncate(12);
        buf[0..4].copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::TooShort));

        let mut buf = minimal_boot_info();
        let total = buf.len() as u32;
        buf[0..4].copy_from_slice(&(total + 8).to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::Truncated));

        let mut buf = minimal_boot_info();
        buf[8..12].copy_from_slice(&1u32.to_le_bytes());
        buf[12..16].copy_from_slice(&4u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::InvalidTagSize));

        let mut buf = minimal_boot_info();
        buf[12..16].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::TagOutOfBounds));

        // Unknown tag followed by no terminator: end tag is missing.
        let mut buf = minimal_boot_info();
        buf[8..12].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::MissingEndTag));

        // Valid terminator followed by trailing bytes inside total_size.
        let mut buf = Vec::new();
        push_u32(&mut buf, 32);
        push_u32(&mut buf, 0);
        buf.extend_from_slice(&END_TAG);
        buf.extend_from_slice(&[0u8; 8]);
        buf[0..4].copy_from_slice(&24u32.to_le_bytes());
        assert_eq!(parse(&buf), Err(BootError::UnexpectedTrailingData));

        let mut buf = Vec::new();
        push_u32(&mut buf, 16);
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 1);
        push_u32(&mut buf, 7);
        assert_eq!(parse(&buf), Err(BootError::InvalidTagSize));

        let mut buf = Vec::new();
        push_u32(&mut buf, 20);
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 12);
        buf.extend_from_slice(&[0u8; 4]);
        assert_eq!(parse(&buf), Err(BootError::InvalidEndTag));
    }

    #[test]
    fn strings_are_bounded_and_utf8() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(
            &mut buf,
            TAG_BOOT_COMMAND_LINE,
            b"root=glacier console=ttyS0\0",
        );
        add_tag(&mut buf, TAG_BOOTLOADER_NAME, b"GRUB 2.12\0");
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid strings");
        assert_eq!(info.command_line, Some("root=glacier console=ttyS0"));
        assert_eq!(info.bootloader_name, Some("GRUB 2.12"));

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_BOOT_COMMAND_LINE, b"no-nul");
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::UnterminatedString));

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_BOOTLOADER_NAME, &[0xFF, 0xFE, 0x00]);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidUtf8));
    }

    #[test]
    fn unknown_tag_is_ignored_per_spec() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, 0x1234, &[1, 2, 3, 4, 5]);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("unknown tag must be ignored");
        assert_eq!(info.unknown_tags_ignored, 1);
    }

    #[test]
    fn modules_are_validated_and_counted() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let mut payload = Vec::new();
        push_u32(&mut payload, 0x200000);
        push_u32(&mut payload, 0x201000);
        payload.extend_from_slice(b"initrd\0");
        add_tag(&mut buf, TAG_MODULE, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid module");
        assert_eq!(info.module_count, 1);

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let mut payload = Vec::new();
        push_u32(&mut payload, 0x300000);
        push_u32(&mut payload, 0x200000);
        payload.extend_from_slice(b"bad\0");
        add_tag(&mut buf, TAG_MODULE, &payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidModuleRange));

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let mut payload = Vec::new();
        push_u32(&mut payload, 0x200000);
        push_u32(&mut payload, 0x201000);
        payload.extend_from_slice(b"no-nul");
        add_tag(&mut buf, TAG_MODULE, &payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::UnterminatedString));
    }

    #[test]
    fn basic_memory_and_ignored_tags() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let mut payload = Vec::new();
        push_u32(&mut payload, 640);
        push_u32(&mut payload, 261_120);
        add_tag(&mut buf, TAG_BASIC_MEMORY_INFO, &payload);
        add_tag(&mut buf, TAG_BIOS_BOOT_DEVICE, &[0; 12]);
        add_tag(&mut buf, TAG_VBE_INFO, &[0; 776]);
        add_tag(&mut buf, TAG_ELF_SYMBOLS, &[0; 8]);
        add_tag(&mut buf, TAG_APM_TABLE, &[0; 20]);
        add_tag(&mut buf, TAG_EFI_I386_SYSTEM_TABLE, &[0; 4]);
        add_tag(&mut buf, TAG_EFI_AMD64_SYSTEM_TABLE, &[0; 8]);
        add_tag(&mut buf, TAG_SMBIOS_TABLES, &[0; 8]);
        add_tag(&mut buf, TAG_EFI_MEMORY_MAP, &[0; 8]);
        add_tag(&mut buf, TAG_EFI_I386_IMAGE_HANDLE, &[0; 4]);
        add_tag(&mut buf, TAG_EFI_AMD64_IMAGE_HANDLE, &[0; 8]);
        add_tag(&mut buf, TAG_IMAGE_LOAD_BASE, &[0; 4]);
        add_tag(&mut buf, TAG_NETWORKING_INFO, &[0; 3]);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid known tags");
        let basic = info.basic_memory.expect("basic memory parsed");
        assert_eq!(basic.mem_lower_kib, 640);
        assert_eq!(basic.mem_upper_kib, 261_120);
        assert_eq!(info.unknown_tags_ignored, 0);
    }

    #[test]
    fn memory_map_parses_and_normalizes() {
        let entries = [
            (0u64, 0x9FC00u64, 1u32),
            (0x9FC00, 0x400, 2),
            (0x100000, 0x1000000, 1),
            (0x1100000, 0x1000, 1),
            (0x1101000, 0x1000, 3),
            (0x1102000, 0x1000, 4),
            (0x1103000, 0x1000, 5),
            (0x1104000, 0x1000, 0xFF),
            (0x2000000, 0, 1),
        ];
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(24, 0, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid memory map");
        let map = info.memory_map.expect("memory map present");
        assert_eq!(map.entry_count(), 9);
        assert_eq!(map.entry_size(), 24);
        assert_eq!(map.entry_version(), 0);
        assert_eq!(map.get(0).expect("entry 0").base_addr, 0);
        assert_eq!(map.get(0).expect("entry 0").end_addr, 0x9FC00);

        let mut regions = [MemoryRegion {
            base_addr: 0,
            length: 0,
            kind: MemoryRegionKind::Reserved,
        }; 16];
        let summary = normalize_memory_map(&map, &mut regions).expect("normalize");
        assert_eq!(summary.entry_count, 9);
        assert_eq!(summary.zero_length_entries, 1);
        assert_eq!(summary.usable_bytes, 0x9FC00 + 0x1000000 + 0x1000);
        assert_eq!(summary.reserved_bytes, 0x400 + 0x1000);
        assert_eq!(summary.acpi_reclaimable_bytes, 0x1000);
        assert_eq!(summary.hibernation_bytes, 0x1000);
        assert_eq!(summary.defective_bytes, 0x1000);
        assert_eq!(
            summary.total_bytes,
            0x9FC00 + 0x400 + 0x1000000 + 0x1000 + 0x1000 + 0x1000 + 0x1000 + 0x1000
        );
        // The two adjacent usable entries at 0x100000 and 0x1100000 merge
        // into the third normalized region (after usable low memory and the
        // reserved hole at 0x9FC00).
        assert_eq!(summary.normalized_regions, 7);
        assert_eq!(regions[2].base_addr, 0x100000);
        assert_eq!(regions[2].length, 0x1001000);
        assert_eq!(regions[2].kind, MemoryRegionKind::Usable);
    }

    #[test]
    fn memory_map_entry_size_variants_and_errors() {
        let entries = [(0x100000u64, 0x1000u64, 1u32)];
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(32, 7, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("entry_size 32 with extra bytes is valid");
        let map = info.memory_map.expect("map");
        assert_eq!(map.entry_count(), 1);
        assert_eq!(map.entry_size(), 32);

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(16, 0, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidMemoryMapEntrySize));

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let entries = [(0x100000u64, 0x1000u64, 1u32)];
        let mut payload = memory_map_payload(24, 0, &entries);
        payload.push(0);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::MemoryMapSizeMismatch));
    }

    #[test]
    fn empty_memory_map_is_parseable_but_has_no_usable_memory() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(24, 0, &[]);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("empty map parses");
        let map = info.memory_map.expect("map present");
        assert!(map.is_empty());
        assert_eq!(map.entry_count(), 0);
        let summary = summarize_memory_map(&map).expect("summarize empty");
        assert_eq!(summary.usable_bytes, 0);
        assert_eq!(summary.entry_count, 0);
    }

    #[test]
    fn memory_map_overflow_is_rejected() {
        let entries = [(u64::MAX - 0x0FFF, 0x2000u64, 1u32)];
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(24, 0, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::MemoryMapOverflow));
    }

    #[test]
    fn memory_totals_overflow_is_reported() {
        let entries = [
            (0u64, 0x8000_0000_0000_0000u64, 1u32),
            (0u64, 0x8000_0000_0000_0000u64, 1u32),
        ];
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(24, 0, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("each entry fits u64");
        let map = info.memory_map.expect("map");
        assert_eq!(
            summarize_memory_map(&map),
            Err(NormalizeError::TotalOverflow)
        );

        let mut regions = [MemoryRegion {
            base_addr: 0,
            length: 0,
            kind: MemoryRegionKind::Reserved,
        }; 1];
        assert_eq!(
            normalize_memory_map(&map, &mut regions),
            Err(NormalizeError::TotalOverflow)
        );
    }

    #[test]
    fn region_capacity_is_enforced() {
        let entries = [
            (0x100000u64, 0x1000u64, 1u32),
            (0x200000u64, 0x1000u64, 1u32),
        ];
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let payload = memory_map_payload(24, 0, &entries);
        add_tag(&mut buf, TAG_MEMORY_MAP, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid");
        let map = info.memory_map.expect("map");
        let mut one = [MemoryRegion {
            base_addr: 0,
            length: 0,
            kind: MemoryRegionKind::Reserved,
        }; 1];
        assert_eq!(
            normalize_memory_map(&map, &mut one),
            Err(NormalizeError::RegionCapacity)
        );
    }

    #[test]
    fn framebuffer_tag_is_validated() {
        let mut payload = Vec::new();
        push_u64(&mut payload, 0xE000_0000);
        push_u32(&mut payload, 4 * 1024);
        push_u32(&mut payload, 1024);
        push_u32(&mut payload, 768);
        payload.push(32);
        payload.push(1);
        payload.push(0);
        payload.extend_from_slice(&[0; 6]);
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_FRAMEBUFFER_INFO, &payload);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid framebuffer");
        let fb = info.framebuffer.expect("framebuffer present");
        assert_eq!(fb.addr, 0xE000_0000);
        assert_eq!(fb.width, 1024);
        assert_eq!(fb.bpp, 32);
        assert_eq!(fb.fb_type, 1);

        let mut bad_payload = payload.clone();
        bad_payload[20] = 32;
        bad_payload[21] = 5;
        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_FRAMEBUFFER_INFO, &bad_payload);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidFramebuffer));
    }

    #[test]
    fn acpi_and_efi_tags() {
        let mut rsdp_v1 = vec![0u8; 20];
        rsdp_v1[..8].copy_from_slice(b"RSD PTR ");
        let mut rsdp_v2 = vec![0u8; 36];
        rsdp_v2[..8].copy_from_slice(b"RSD PTR ");

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_ACPI_OLD_RSDP, &rsdp_v1);
        add_tag(&mut buf, TAG_ACPI_NEW_RSDP, &rsdp_v2);
        add_tag(&mut buf, TAG_EFI_BOOT_SERVICES_NOT_TERMINATED, &[]);
        finish_boot_info(&mut buf);
        let info = parse(&buf).expect("valid tags");
        assert!(info.acpi_rsdp_v1);
        assert!(info.acpi_rsdp_v2);
        assert!(info.efi_boot_services_not_terminated);

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        let mut bad_rsdp = rsdp_v1.clone();
        bad_rsdp[0] = b'X';
        add_tag(&mut buf, TAG_ACPI_OLD_RSDP, &bad_rsdp);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidAcpiRsdp));

        let mut buf = Vec::new();
        push_u32(&mut buf, 0);
        push_u32(&mut buf, 0);
        add_tag(&mut buf, TAG_ACPI_OLD_RSDP, &rsdp_v1[..16]);
        finish_boot_info(&mut buf);
        assert_eq!(parse(&buf), Err(BootError::InvalidTagSize));
    }

    #[test]
    fn header_validation_accepts_valid_and_rejects_corruption() {
        let mut header = Vec::new();
        push_u32(&mut header, HEADER_MAGIC);
        push_u32(&mut header, HEADER_ARCH_I386);
        push_u32(&mut header, 24);
        push_u32(&mut header, 0);
        header.extend_from_slice(&END_TAG);
        let sum = HEADER_MAGIC.wrapping_add(HEADER_ARCH_I386).wrapping_add(24);
        header[12..16].copy_from_slice(&(0u32.wrapping_sub(sum)).to_le_bytes());
        assert_eq!(validate_header_at(&header, 0), Ok(24));

        let mut bad = header.clone();
        bad[12] ^= 1;
        assert_eq!(validate_header_at(&bad, 0), Err(BootError::BadMagic));

        let mut bad = header.clone();
        bad[4..8].copy_from_slice(&4u32.to_le_bytes());
        assert_eq!(validate_header_at(&bad, 0), Err(BootError::BadMagic));

        let mut bad = header.clone();
        bad[16..24].copy_from_slice(&[0; 8]);
        let sum = HEADER_MAGIC.wrapping_add(HEADER_ARCH_I386).wrapping_add(24);
        bad[12..16].copy_from_slice(&(0u32.wrapping_sub(sum)).to_le_bytes());
        assert_eq!(validate_header_at(&bad, 0), Err(BootError::InvalidEndTag));

        // A tag that extends beyond the declared header_length is rejected.
        let mut big = vec![0u8; 64];
        big[..16].copy_from_slice(&header[..16]);
        big[8..12].copy_from_slice(&40u32.to_le_bytes());
        big[16..20].copy_from_slice(&1u32.to_le_bytes());
        big[20..24].copy_from_slice(&40u32.to_le_bytes());
        let sum = HEADER_MAGIC.wrapping_add(HEADER_ARCH_I386).wrapping_add(40);
        big[12..16].copy_from_slice(&(0u32.wrapping_sub(sum)).to_le_bytes());
        assert_eq!(validate_header_at(&big, 0), Err(BootError::TagOutOfBounds));

        // A header beyond the 32768-byte limit is rejected.
        let mut too_late = vec![0u8; 40000];
        too_late[32768..32768 + 24].copy_from_slice(&header);
        assert_eq!(
            validate_header_at(&too_late, 32768),
            Err(BootError::Truncated)
        );
    }
}
