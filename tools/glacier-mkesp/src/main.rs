//! `glacier-mkesp` - deterministic FAT16 EFI System Partition image builder.
//!
//! Usage:
//!   glacier-mkesp --source <directory> --output <image.img>
//!                 [--size-mib <n>] [--sectors-per-cluster <n>]
//!
//! The builder writes a fixed 8 MiB FAT16 image (override with --size-mib) with
//! fixed timestamps so identical inputs produce identical bytes. Long file
//! names are stored as VFAT LFN entries before the 8.3 short entry. Symlinks,
//! special files and names longer than the VFAT limit are rejected.
//!
//! This is a host utility; it is never linked into the freestanding kernel.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const SECTOR: usize = 512;
const RESERVED_SECTORS: u16 = 1;
const NUM_FATS: u8 = 2;
const ROOT_ENTRIES: u16 = 512;
const ROOT_DIR_SECTORS: usize = (ROOT_ENTRIES as usize * 32) / SECTOR;
const DEFAULT_TOTAL_SECTORS: u32 = 16384; // 8 MiB
const DEFAULT_SECTORS_PER_CLUSTER: u8 = 2;
const FAT16_MIN_CLUSTERS: u32 = 4085;
const FAT16_MAX_CLUSTERS: u32 = 65524;
const FIXED_DATE: u16 = 0x0021; // 1980-01-01
const FIXED_TIME: u16 = 0;
const VOLUME_ID: u32 = 0x1234_5678;

const HELP: &str = "\
glacier-mkesp - deterministic FAT16 EFI System Partition image builder

USAGE:
    glacier-mkesp --source <directory> --output <image.img>
                  [--size-mib <n>] [--sectors-per-cluster <n>]

OPTIONS:
    --source <directory>        root directory tree to place in the image
    --output <image.img>        destination FAT16 image file
    --size-mib <n>              image size in MiB (default 8)
    --sectors-per-cluster <n>   FAT cluster size (power of two, default 2)
    --help                      show this help
";

#[derive(Debug, Clone)]
enum EntryKind {
    File(Vec<u8>),
    Dir(Vec<Entry>),
}

#[derive(Debug, Clone)]
struct Entry {
    name: String,
    kind: EntryKind,
    short11: [u8; 11],
    lfn_entries: Vec<[u8; 32]>,
    first_cluster: u16,
}

impl Entry {
    fn is_dir(&self) -> bool {
        matches!(self.kind, EntryKind::Dir(_))
    }

    fn size(&self) -> u32 {
        match &self.kind {
            EntryKind::File(data) => data.len() as u32,
            EntryKind::Dir(_) => 0,
        }
    }

    fn dir_children(&self) -> Option<&[Entry]> {
        match &self.kind {
            EntryKind::Dir(children) => Some(children),
            EntryKind::File(_) => None,
        }
    }

    fn dir_children_mut(&mut self) -> Option<&mut Vec<Entry>> {
        match &mut self.kind {
            EntryKind::Dir(children) => Some(children),
            EntryKind::File(_) => None,
        }
    }

    fn entry_count(&self) -> Result<usize, String> {
        let mut count: usize = if self.name.is_empty() { 0 } else { 2 };
        if let Some(children) = self.dir_children() {
            for child in children {
                count = count
                    .checked_add(1)
                    .and_then(|value| value.checked_add(child.lfn_entries.len()))
                    .ok_or_else(|| "directory entry count overflow".to_string())?;
            }
        }
        Ok(count)
    }
}

#[derive(Debug)]
struct Geometry {
    total_sectors: u32,
    sectors_per_cluster: u8,
    fat_sectors: u32,
    data_start_sector: u32,
    cluster_count: u32,
    cluster_bytes: usize,
}

impl Geometry {
    fn new(total_sectors: u32, sectors_per_cluster: u8) -> Result<Self, String> {
        if sectors_per_cluster == 0
            || !sectors_per_cluster.is_power_of_two()
            || sectors_per_cluster > 128
        {
            return Err(format!(
                "invalid sectors-per-cluster {sectors_per_cluster} (must be a power of two in 1..=128)"
            ));
        }
        let minimum_overhead = RESERVED_SECTORS as u32 + ROOT_DIR_SECTORS as u32 + NUM_FATS as u32;
        if total_sectors <= minimum_overhead + u32::from(sectors_per_cluster) {
            return Err(format!("image too small: {total_sectors} sectors"));
        }

        let mut fat_sectors = 1u32;
        let (cluster_count, final_fat_sectors) = loop {
            let overhead = RESERVED_SECTORS as u32
                + ROOT_DIR_SECTORS as u32
                + u32::from(NUM_FATS) * fat_sectors;
            if overhead >= total_sectors {
                return Err(format!(
                    "image too small for FAT metadata: {total_sectors} sectors"
                ));
            }
            let data_sectors = total_sectors - overhead;
            let clusters = data_sectors / u32::from(sectors_per_cluster);
            let needed = ((clusters + 2) * 2).div_ceil(SECTOR as u32);
            if needed == fat_sectors {
                break (clusters, fat_sectors);
            }
            fat_sectors = needed;
            if fat_sectors > 65535 {
                return Err("FAT table exceeds 16-bit sector limit".to_string());
            }
        };

        if cluster_count < FAT16_MIN_CLUSTERS {
            return Err(format!(
                "cluster count {cluster_count} is below the FAT16 minimum ({FAT16_MIN_CLUSTERS}); increase image size or lower sectors-per-cluster"
            ));
        }
        if cluster_count > FAT16_MAX_CLUSTERS {
            return Err(format!(
                "cluster count {cluster_count} exceeds the FAT16 maximum ({FAT16_MAX_CLUSTERS}); shrink image size or increase sectors-per-cluster"
            ));
        }

        let data_start_sector = RESERVED_SECTORS as u32
            + u32::from(NUM_FATS) * final_fat_sectors
            + ROOT_DIR_SECTORS as u32;
        let cluster_bytes = usize::from(sectors_per_cluster) * SECTOR;

        Ok(Self {
            total_sectors,
            sectors_per_cluster,
            fat_sectors: final_fat_sectors,
            data_start_sector,
            cluster_count,
            cluster_bytes,
        })
    }

    fn cluster_offset(&self, cluster: u16) -> Result<usize, String> {
        if cluster < 2 || u32::from(cluster) >= self.cluster_count + 2 {
            return Err(format!("cluster {cluster} out of range"));
        }
        Ok((self.data_start_sector as usize
            + (usize::from(cluster) - 2) * usize::from(self.sectors_per_cluster))
            * SECTOR)
    }
}

struct Allocator {
    fat: Vec<u16>,
    next_cluster: u16,
}

impl Allocator {
    fn new(cluster_count: u32) -> Self {
        let mut fat = vec![0u16; cluster_count as usize + 2];
        fat[0] = 0xFFF8;
        fat[1] = 0xFFFF;
        Self {
            fat,
            next_cluster: 2,
        }
    }

    fn allocate(&mut self, count: usize) -> Result<Vec<u16>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let start = usize::from(self.next_cluster);
        let end = start
            .checked_add(count)
            .ok_or_else(|| "cluster allocation overflow".to_string())?;
        if end > self.fat.len() {
            return Err("ESP image is out of clusters".to_string());
        }
        let mut clusters = Vec::with_capacity(count);
        for index in 0..count {
            let cluster = (start + index) as u16;
            clusters.push(cluster);
            self.fat[start + index] = if index + 1 == count {
                0xFFFF
            } else {
                cluster + 1
            };
        }
        self.next_cluster = end as u16;
        Ok(clusters)
    }
}

fn valid_short_char(byte: u8) -> bool {
    byte.is_ascii_uppercase()
        || byte.is_ascii_digit()
        || matches!(
            byte,
            b'$' | b'%'
                | b'\''
                | b'-'
                | b'_'
                | b'@'
                | b'~'
                | b'`'
                | b'!'
                | b'('
                | b')'
                | b'{'
                | b'}'
                | b'^'
                | b'#'
                | b'&'
        )
}

fn split_83(name: &str) -> Option<(&str, &str)> {
    let mut parts = name.split('.');
    let base = parts.next()?;
    let ext = parts.next().unwrap_or("");
    if parts.next().is_some() {
        return None;
    }
    Some((base, ext))
}

fn exact_short_name(name: &str) -> Option<[u8; 11]> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.iter().any(|byte| *byte > 0x7F) {
        return None;
    }
    let (base, ext) = split_83(name)?;
    if base.is_empty() || base.len() > 8 || ext.len() > 3 {
        return None;
    }
    if !base.bytes().all(valid_short_char) || !ext.bytes().all(valid_short_char) {
        return None;
    }
    let mut short = [b' '; 11];
    short[..base.len()].copy_from_slice(base.as_bytes());
    short[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Some(short)
}

fn assign_short_names(children: &mut [Entry], is_root: bool) -> Result<(), String> {
    let mut used: Vec<[u8; 11]> = Vec::new();
    if !is_root {
        used.push(*b".          ");
        used.push(*b"..         ");
    }

    let mut needs_lfn = vec![true; children.len()];
    for (index, child) in children.iter().enumerate() {
        if let Some(short) = exact_short_name(&child.name)
            && !used.contains(&short)
        {
            used.push(short);
            needs_lfn[index] = false;
        }
    }

    for (index, child) in children.iter_mut().enumerate() {
        if !needs_lfn[index] {
            let short = exact_short_name(&child.name).ok_or_else(|| {
                format!(
                    "internal error: missing exact short name for {}",
                    child.name
                )
            })?;
            child.short11 = short;
            child.lfn_entries.clear();
            continue;
        }

        let upper = child.name.to_ascii_uppercase();
        let (base, ext) = split_83(&upper).ok_or_else(|| {
            format!(
                "unsupported file name '{}' (multiple dots are not allowed in generated short names)",
                child.name
            )
        })?;
        let clean_base: String = base
            .bytes()
            .filter(|byte| {
                *byte == b'_' || *byte == b'-' || byte.is_ascii_uppercase() || byte.is_ascii_digit()
            })
            .map(char::from)
            .collect();
        let clean_base = if clean_base.is_empty() {
            "FILE".to_string()
        } else {
            clean_base
        };
        let clean_ext: String = ext
            .bytes()
            .filter(|byte| {
                *byte == b'_' || *byte == b'-' || byte.is_ascii_uppercase() || byte.is_ascii_digit()
            })
            .map(char::from)
            .take(3)
            .collect();

        let mut sequence = 1u32;
        let short = loop {
            let suffix = format!("~{sequence}");
            let keep = 8usize.saturating_sub(suffix.len());
            let stem: String = clean_base.chars().take(keep).collect();
            let mut candidate = [b' '; 11];
            let short_base = format!("{stem}{suffix}");
            let short_bytes = short_base.as_bytes();
            let base_len = short_bytes.len().min(8);
            candidate[..base_len].copy_from_slice(&short_bytes[..base_len]);
            let ext_bytes = clean_ext.as_bytes();
            let ext_len = ext_bytes.len().min(3);
            candidate[8..8 + ext_len].copy_from_slice(&ext_bytes[..ext_len]);
            if !used.contains(&candidate) {
                used.push(candidate);
                break candidate;
            }
            sequence += 1;
            if sequence > 999_999 {
                return Err(format!(
                    "cannot generate a unique short name for '{}'",
                    child.name
                ));
            }
        };

        child.short11 = short;
        child.lfn_entries = build_lfn_entries(&child.name, &short)?;
    }
    Ok(())
}

fn lfn_checksum(short: &[u8; 11]) -> u8 {
    let mut sum = 0u8;
    for byte in short {
        sum = (((sum & 1) << 7) | (sum >> 1)).wrapping_add(*byte);
    }
    sum
}

fn build_lfn_entries(name: &str, short: &[u8; 11]) -> Result<Vec<[u8; 32]>, String> {
    let mut units: Vec<u16> = name.encode_utf16().collect();
    if units.is_empty() || units.len() > 255 {
        return Err(format!(
            "file name '{name}' length is outside the VFAT 1..=255 UTF-16 unit range"
        ));
    }
    if name.contains('\0') || name.contains('/') || name.contains('\\') {
        return Err(format!("file name '{name}' contains an invalid character"));
    }

    let entry_count = units.len().div_ceil(13);
    if !units.len().is_multiple_of(13) {
        units.push(0);
        while !units.len().is_multiple_of(13) {
            units.push(0xFFFF);
        }
    }
    let checksum = lfn_checksum(short);
    let mut result = Vec::with_capacity(entry_count);
    for chunk_index in (0..entry_count).rev() {
        let mut entry = [0u8; 32];
        let sequence = (chunk_index + 1) as u8;
        entry[0] = if chunk_index + 1 == entry_count {
            sequence | 0x40
        } else {
            sequence
        };
        let chunk = &units[chunk_index * 13..(chunk_index + 1) * 13];
        for (slot, unit) in chunk[..5].iter().enumerate() {
            entry[1 + slot * 2..3 + slot * 2].copy_from_slice(&unit.to_le_bytes());
        }
        entry[11] = 0x0F;
        entry[12] = 0;
        entry[13] = checksum;
        for (slot, unit) in chunk[5..11].iter().enumerate() {
            entry[14 + slot * 2..16 + slot * 2].copy_from_slice(&unit.to_le_bytes());
        }
        entry[26] = 0;
        entry[27] = 0;
        for (slot, unit) in chunk[11..13].iter().enumerate() {
            entry[28 + slot * 2..30 + slot * 2].copy_from_slice(&unit.to_le_bytes());
        }
        result.push(entry);
    }
    Ok(result)
}

fn load_directory(path: &Path) -> Result<Vec<Entry>, String> {
    let read = fs::read_dir(path)
        .map_err(|error| format!("cannot read directory {}: {error}", path.display()))?;
    let mut names = Vec::new();
    for item in read {
        let item = item.map_err(|error| {
            format!("cannot read directory entry in {}: {error}", path.display())
        })?;
        let file_type = item
            .file_type()
            .map_err(|error| format!("cannot stat {}: {error}", item.path().display()))?;
        if file_type.is_symlink() {
            return Err(format!(
                "symlinks are not supported: {}",
                item.path().display()
            ));
        }
        if !file_type.is_file() && !file_type.is_dir() {
            return Err(format!(
                "special files are not supported in ESP staging: {}",
                item.path().display()
            ));
        }
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| format!("non-UTF-8 file name in {}", path.display()))?;
        names.push((name, item.path(), file_type.is_dir()));
    }
    names.sort_by(|left, right| left.0.cmp(&right.0));

    let mut children = Vec::with_capacity(names.len());
    for (name, child_path, is_dir) in names {
        let kind = if is_dir {
            EntryKind::Dir(load_directory(&child_path)?)
        } else {
            let data = fs::read(&child_path)
                .map_err(|error| format!("cannot read {}: {error}", child_path.display()))?;
            if data.len() > u32::MAX as usize {
                return Err(format!(
                    "file is too large for FAT32-less ESP: {}",
                    child_path.display()
                ));
            }
            EntryKind::File(data)
        };
        children.push(Entry {
            name,
            kind,
            short11: [b' '; 11],
            lfn_entries: Vec::new(),
            first_cluster: 0,
        });
    }

    assign_names_recursive(&mut children, true)?;
    Ok(children)
}

fn assign_names_recursive(children: &mut [Entry], is_root: bool) -> Result<(), String> {
    assign_short_names(children, is_root)?;
    for child in children {
        if let Some(grandchildren) = child.dir_children_mut() {
            assign_names_recursive(grandchildren, false)?;
        }
    }
    Ok(())
}

fn directory_entry(short11: &[u8; 11], attr: u8, first_cluster: u16, size: u32) -> [u8; 32] {
    let mut entry = [0u8; 32];
    entry[..11].copy_from_slice(short11);
    entry[11] = attr;
    entry[12] = 0;
    entry[13] = 0;
    entry[14..16].copy_from_slice(&FIXED_TIME.to_le_bytes());
    entry[16..18].copy_from_slice(&FIXED_DATE.to_le_bytes());
    entry[18..20].copy_from_slice(&FIXED_DATE.to_le_bytes());
    entry[20..22].copy_from_slice(&0u16.to_le_bytes());
    entry[22..24].copy_from_slice(&FIXED_TIME.to_le_bytes());
    entry[24..26].copy_from_slice(&FIXED_DATE.to_le_bytes());
    entry[26..28].copy_from_slice(&first_cluster.to_le_bytes());
    entry[28..32].copy_from_slice(&size.to_le_bytes());
    entry
}

fn allocate_tree(
    root: &mut Entry,
    geometry: &Geometry,
    allocator: &mut Allocator,
) -> Result<(), String> {
    let count = root.entry_count()?;
    let bytes = count
        .checked_mul(32)
        .ok_or_else(|| "directory size overflow".to_string())?;
    if root.name.is_empty() {
        if bytes > ROOT_DIR_SECTORS * SECTOR {
            return Err(format!(
                "root directory needs {bytes} bytes, exceeding fixed root area {} bytes",
                ROOT_DIR_SECTORS * SECTOR
            ));
        }
    } else {
        let clusters = bytes.div_ceil(geometry.cluster_bytes).max(1);
        let chain = allocator.allocate(clusters)?;
        root.first_cluster = *chain
            .first()
            .ok_or_else(|| "directory allocation returned no clusters".to_string())?;
    }

    if let Some(children) = root.dir_children_mut() {
        for child in children.iter_mut() {
            match &mut child.kind {
                EntryKind::File(data) => {
                    let clusters = data.len().div_ceil(geometry.cluster_bytes).max(1);
                    let chain = allocator.allocate(clusters)?;
                    child.first_cluster = *chain
                        .first()
                        .ok_or_else(|| "file allocation returned no clusters".to_string())?;
                }
                EntryKind::Dir(_) => allocate_tree(child, geometry, allocator)?,
            }
        }
    }
    Ok(())
}

fn serialize_directory(dir: &Entry, parent_cluster: Option<u16>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    if !dir.name.is_empty() {
        out.extend_from_slice(&directory_entry(b".          ", 0x10, dir.first_cluster, 0));
        out.extend_from_slice(&directory_entry(
            b"..         ",
            0x10,
            parent_cluster.unwrap_or(0),
            0,
        ));
    }
    if let Some(children) = dir.dir_children() {
        for child in children {
            for lfn in &child.lfn_entries {
                out.extend_from_slice(lfn);
            }
            let attr = if child.is_dir() { 0x10 } else { 0x20 };
            out.extend_from_slice(&directory_entry(
                &child.short11,
                attr,
                child.first_cluster,
                child.size(),
            ));
        }
    }
    Ok(out)
}

fn write_tree(
    dir: &Entry,
    parent_cluster: Option<u16>,
    geometry: &Geometry,
    image: &mut [u8],
) -> Result<(), String> {
    let dir_bytes = serialize_directory(dir, parent_cluster)?;
    if dir.name.is_empty() {
        let root_offset = (RESERVED_SECTORS as usize
            + usize::from(NUM_FATS) * geometry.fat_sectors as usize)
            * SECTOR;
        if dir_bytes.len() > ROOT_DIR_SECTORS * SECTOR {
            return Err("root directory overflows fixed root area".to_string());
        }
        image[root_offset..root_offset + dir_bytes.len()].copy_from_slice(&dir_bytes);
    } else {
        write_cluster_data(dir.first_cluster, &dir_bytes, geometry, image)?;
    }

    if let Some(children) = dir.dir_children() {
        for child in children {
            match &child.kind {
                EntryKind::Dir(_) => write_tree(child, Some(dir.first_cluster), geometry, image)?,
                EntryKind::File(data) => {
                    write_cluster_data(child.first_cluster, data, geometry, image)?;
                }
            }
        }
    }
    Ok(())
}

fn write_cluster_data(
    start_cluster: u16,
    data: &[u8],
    geometry: &Geometry,
    image: &mut [u8],
) -> Result<(), String> {
    if data.is_empty() {
        return Ok(());
    }
    let cluster_bytes = geometry.cluster_bytes;
    let mut offset = 0usize;
    let mut cluster = start_cluster;
    while offset < data.len() {
        let end = (offset + cluster_bytes).min(data.len());
        let image_offset = geometry.cluster_offset(cluster)?;
        let length = end - offset;
        image[image_offset..image_offset + length].copy_from_slice(&data[offset..end]);
        offset = end;
        if offset < data.len() {
            cluster = next_cluster_from_fat(image, geometry, cluster)?;
        }
    }
    Ok(())
}

fn next_cluster_from_fat(image: &[u8], geometry: &Geometry, cluster: u16) -> Result<u16, String> {
    let fat_offset = RESERVED_SECTORS as usize * SECTOR + usize::from(cluster) * 2;
    let low = image
        .get(fat_offset)
        .copied()
        .ok_or_else(|| "FAT entry out of range".to_string())?;
    let high = image
        .get(fat_offset + 1)
        .copied()
        .ok_or_else(|| "FAT entry out of range".to_string())?;
    let next = u16::from_le_bytes([low, high]);
    if next < 2 || u32::from(next) >= geometry.cluster_count + 2 {
        return Err(format!("unexpected end of cluster chain after {cluster}"));
    }
    Ok(next)
}

fn write_fat(allocator: &Allocator, geometry: &Geometry, image: &mut [u8]) {
    for (cluster, value) in allocator.fat.iter().enumerate() {
        for fat_index in 0..usize::from(NUM_FATS) {
            let offset = (RESERVED_SECTORS as usize + fat_index * geometry.fat_sectors as usize)
                * SECTOR
                + cluster * 2;
            image[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        }
    }
}

fn write_boot_sector(geometry: &Geometry, image: &mut [u8]) {
    let boot = &mut image[..SECTOR];
    boot[0] = 0xEB;
    boot[1] = 0x3C;
    boot[2] = 0x90;
    boot[3..11].copy_from_slice(b"GLACIER ");
    boot[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes());
    boot[13] = geometry.sectors_per_cluster;
    boot[14..16].copy_from_slice(&RESERVED_SECTORS.to_le_bytes());
    boot[16] = NUM_FATS;
    boot[17..19].copy_from_slice(&ROOT_ENTRIES.to_le_bytes());
    let total16 = if geometry.total_sectors < 65536 {
        geometry.total_sectors as u16
    } else {
        0
    };
    boot[19..21].copy_from_slice(&total16.to_le_bytes());
    boot[21] = 0xF8;
    boot[22..24].copy_from_slice(&(geometry.fat_sectors as u16).to_le_bytes());
    boot[24..26].copy_from_slice(&32u16.to_le_bytes());
    boot[26..28].copy_from_slice(&64u16.to_le_bytes());
    boot[28..32].copy_from_slice(&0u32.to_le_bytes());
    let total32 = if geometry.total_sectors >= 65536 {
        geometry.total_sectors
    } else {
        0
    };
    boot[32..36].copy_from_slice(&total32.to_le_bytes());

    // Extended boot record, FAT16.
    boot[36] = 0x80;
    boot[37] = 0;
    boot[38] = 0x29;
    boot[39..43].copy_from_slice(&VOLUME_ID.to_le_bytes());
    boot[43..54].copy_from_slice(b"GLACIERESP ");
    boot[54..62].copy_from_slice(b"FAT16   ");
    boot[510] = 0x55;
    boot[511] = 0xAA;
}

fn build_image_from_tree(
    children: Vec<Entry>,
    total_sectors: u32,
    sectors_per_cluster: u8,
) -> Result<Vec<u8>, String> {
    let geometry = Geometry::new(total_sectors, sectors_per_cluster)?;
    let mut root = Entry {
        name: String::new(),
        kind: EntryKind::Dir(children),
        short11: [b' '; 11],
        lfn_entries: Vec::new(),
        first_cluster: 0,
    };
    assign_names_recursive(
        root.dir_children_mut()
            .ok_or_else(|| "root is not a directory".to_string())?,
        true,
    )?;

    let mut allocator = Allocator::new(geometry.cluster_count);
    allocate_tree(&mut root, &geometry, &mut allocator)?;

    let mut image = vec![0u8; geometry.total_sectors as usize * SECTOR];
    write_boot_sector(&geometry, &mut image);
    write_fat(&allocator, &geometry, &mut image);
    write_tree(&root, None, &geometry, &mut image)?;
    Ok(image)
}

fn build_image_from_directory(
    source: &Path,
    total_sectors: u32,
    sectors_per_cluster: u8,
) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(source)
        .map_err(|error| format!("cannot access source {}: {error}", source.display()))?;
    if !metadata.is_dir() {
        return Err(format!("source is not a directory: {}", source.display()));
    }
    let children = load_directory(source)?;
    build_image_from_tree(children, total_sectors, sectors_per_cluster)
}

fn parse_u32_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<u32, String> {
    let value = args
        .next()
        .ok_or_else(|| format!("{flag} requires a value"))?;
    value
        .parse::<u32>()
        .map_err(|_| format!("invalid integer for {flag}: {value}"))
}

fn parse_u8_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<u8, String> {
    let value = args
        .next()
        .ok_or_else(|| format!("{flag} requires a value"))?;
    value
        .parse::<u8>()
        .map_err(|_| format!("invalid integer for {flag}: {value}"))
}

fn run() -> Result<(), String> {
    let mut source: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut size_mib: u32 = DEFAULT_TOTAL_SECTORS / 2048;
    let mut sectors_per_cluster = DEFAULT_SECTORS_PER_CLUSTER;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return Ok(());
            }
            "--source" => {
                source = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--source requires a path".to_string())?,
                ));
            }
            "--output" => {
                output = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--output requires a path".to_string())?,
                ));
            }
            "--size-mib" => {
                size_mib = parse_u32_arg(&mut args, "--size-mib")?;
            }
            "--sectors-per-cluster" => {
                sectors_per_cluster = parse_u8_arg(&mut args, "--sectors-per-cluster")?;
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }

    let source = source.ok_or_else(|| "--source <directory> is required".to_string())?;
    let output = output.ok_or_else(|| "--output <image.img> is required".to_string())?;
    if size_mib == 0 {
        return Err("--size-mib must be at least 1".to_string());
    }
    let total_sectors = size_mib
        .checked_mul(2048)
        .ok_or_else(|| "--size-mib is too large".to_string())?;
    let image = build_image_from_directory(&source, total_sectors, sectors_per_cluster)?;
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "cannot create output directory {}: {error}",
                parent.display()
            )
        })?;
    }
    fs::write(&output, &image)
        .map_err(|error| format!("cannot write {}: {error}", output.display()))?;
    println!(
        "ESP IMAGE: {} ({} bytes, FAT16, {} sectors, {} clusters of {} bytes)",
        output.display(),
        image.len(),
        total_sectors,
        Geometry::new(total_sectors, sectors_per_cluster)?.cluster_count,
        usize::from(sectors_per_cluster) * SECTOR
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("glacier-mkesp: {error}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "glacier-mkesp-test-{tag}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp test dir");
        path
    }

    fn sample_tree() -> Vec<Entry> {
        let bootx64 = b"MZ-EFI-TEST-BINARY".to_vec();
        let grub_cfg = b"set timeout=0\n".to_vec();
        let kernel = vec![0xA5u8; 5000];
        vec![
            Entry {
                name: "EFI".to_string(),
                kind: EntryKind::Dir(vec![
                    Entry {
                        name: "BOOT".to_string(),
                        kind: EntryKind::Dir(vec![Entry {
                            name: "BOOTX64.EFI".to_string(),
                            kind: EntryKind::File(bootx64),
                            short11: [b' '; 11],
                            lfn_entries: Vec::new(),
                            first_cluster: 0,
                        }]),
                        short11: [b' '; 11],
                        lfn_entries: Vec::new(),
                        first_cluster: 0,
                    },
                    Entry {
                        name: "ubuntu".to_string(),
                        kind: EntryKind::Dir(vec![
                            Entry {
                                name: "grub.cfg".to_string(),
                                kind: EntryKind::File(grub_cfg),
                                short11: [b' '; 11],
                                lfn_entries: Vec::new(),
                                first_cluster: 0,
                            },
                            Entry {
                                name: "empty.bin".to_string(),
                                kind: EntryKind::File(Vec::new()),
                                short11: [b' '; 11],
                                lfn_entries: Vec::new(),
                                first_cluster: 0,
                            },
                        ]),
                        short11: [b' '; 11],
                        lfn_entries: Vec::new(),
                        first_cluster: 0,
                    },
                ]),
                short11: [b' '; 11],
                lfn_entries: Vec::new(),
                first_cluster: 0,
            },
            Entry {
                name: "boot".to_string(),
                kind: EntryKind::Dir(vec![Entry {
                    name: "glacier-kernel.elf".to_string(),
                    kind: EntryKind::File(kernel),
                    short11: [b' '; 11],
                    lfn_entries: Vec::new(),
                    first_cluster: 0,
                }]),
                short11: [b' '; 11],
                lfn_entries: Vec::new(),
                first_cluster: 0,
            },
        ]
    }

    #[test]
    fn exact_short_names_are_detected() {
        let short = exact_short_name("BOOTX64.EFI").expect("valid 8.3 name");
        assert_eq!(&short[..8], b"BOOTX64 ");
        assert_eq!(&short[8..], b"EFI");
        assert!(exact_short_name("bootx64.efi").is_none());
        assert!(exact_short_name("grub.cfg").is_none());
        assert!(exact_short_name("x86_64-efi").is_none());
        assert!(exact_short_name("toolongname.txt").is_none());
    }

    #[test]
    fn lfn_checksum_matches_fat_spec_example() {
        let short = *b"THEQUI~1TXT";
        assert_eq!(lfn_checksum(&short), 0x0B);
        let entries = build_lfn_entries("The quick brown fox jumps over the lazy dog.txt", &short)
            .expect("lfn entries");
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0][0], 0x40 | 4);
        assert_eq!(entries[0][11], 0x0F);
        assert_eq!(entries[0][13], 0x0B);
        assert_eq!(entries[3][0], 1);
    }

    #[test]
    fn generated_fat16_geometry_is_valid() {
        let image = build_image_from_tree(sample_tree(), DEFAULT_TOTAL_SECTORS, 2).expect("image");
        assert_eq!(image.len(), DEFAULT_TOTAL_SECTORS as usize * SECTOR);
        assert_eq!(&image[3..11], b"GLACIER ");
        assert_eq!(u16::from_le_bytes([image[11], image[12]]), 512);
        assert_eq!(image[13], 2);
        assert_eq!(u16::from_le_bytes([image[14], image[15]]), 1);
        assert_eq!(image[16], 2);
        assert_eq!(u16::from_le_bytes([image[17], image[18]]), 512);
        assert_eq!(&image[54..62], b"FAT16   ");
        assert_eq!(&image[510..512], &[0x55, 0xAA]);
        let geometry = Geometry::new(DEFAULT_TOTAL_SECTORS, 2).expect("geometry");
        assert!(geometry.cluster_count >= FAT16_MIN_CLUSTERS);
        assert!(geometry.cluster_count <= FAT16_MAX_CLUSTERS);
        let fat0 = u16::from_le_bytes([image[SECTOR], image[SECTOR + 1]]);
        let fat1 = u16::from_le_bytes([image[SECTOR + 2], image[SECTOR + 3]]);
        assert_eq!(fat0, 0xFFF8);
        assert_eq!(fat1, 0xFFFF);
    }

    #[test]
    fn building_is_deterministic_and_contains_file_payloads() {
        let first = build_image_from_tree(sample_tree(), DEFAULT_TOTAL_SECTORS, 2).expect("first");
        let second =
            build_image_from_tree(sample_tree(), DEFAULT_TOTAL_SECTORS, 2).expect("second");
        assert_eq!(first, second);
        assert!(first.windows(15).any(|window| window == b"MZ-EFI-TEST-BIN"));
        assert!(first.windows(13).any(|window| window == b"set timeout=0"));
        let geometry = Geometry::new(DEFAULT_TOTAL_SECTORS, 2).expect("geometry");
        let kernel = vec![0xA5u8; 5000];
        let expected_chunks = kernel
            .chunks(geometry.cluster_bytes)
            .filter(|chunk| chunk.len() > 1 || chunk[0] == 0xA5)
            .count();
        assert!(expected_chunks >= 1);
        assert!(
            first
                .windows(256)
                .any(|window| window.iter().all(|byte| *byte == 0xA5))
        );
    }

    #[test]
    fn small_image_is_rejected_as_not_fat16() {
        let error = build_image_from_tree(sample_tree(), 2048, 2).expect_err("too small");
        assert!(error.contains("FAT16 minimum"), "unexpected error: {error}");
    }

    #[test]
    fn invalid_cluster_size_is_rejected() {
        let error = Geometry::new(DEFAULT_TOTAL_SECTORS, 3).expect_err("invalid spc");
        assert!(error.contains("power of two"), "unexpected error: {error}");
        let error = Geometry::new(DEFAULT_TOTAL_SECTORS, 0).expect_err("zero spc");
        assert!(error.contains("power of two"), "unexpected error: {error}");
    }

    #[test]
    fn oversized_root_directory_is_rejected() {
        let children: Vec<Entry> = (0..600)
            .map(|index| Entry {
                name: format!("file{index:04}.bin"),
                kind: EntryKind::File(Vec::new()),
                short11: [b' '; 11],
                lfn_entries: Vec::new(),
                first_cluster: 0,
            })
            .collect();
        let error = build_image_from_tree(children, DEFAULT_TOTAL_SECTORS, 2)
            .expect_err("root overflow expected");
        assert!(
            error.contains("root directory"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn directory_load_and_image_write_roundtrip() {
        let dir = temp_dir("roundtrip");
        let nested = dir.join("EFI").join("BOOT");
        fs::create_dir_all(&nested).expect("nested dirs");
        fs::write(nested.join("BOOTX64.EFI"), b"BOOTDATA").expect("write efi");
        fs::write(dir.join("kernel.elf"), b"KERNELDATA").expect("write kernel");
        let image = build_image_from_directory(&dir, DEFAULT_TOTAL_SECTORS, 2).expect("image");
        assert_eq!(image.len(), DEFAULT_TOTAL_SECTORS as usize * SECTOR);
        assert!(image.windows(8).any(|window| window == b"BOOTDATA"));
        assert!(image.windows(10).any(|window| window == b"KERNELDATA"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
