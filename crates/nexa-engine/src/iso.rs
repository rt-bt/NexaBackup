use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const SECTOR_SIZE: usize = 2048;

struct IsoNode {
    children: BTreeMap<String, IsoNode>,
    file_path: Option<std::path::PathBuf>,
    size: u32,
    extent_lba: u32,
}

impl IsoNode {
    fn new_dir() -> Self {
        Self {
            children: BTreeMap::new(),
            file_path: None,
            size: 0,
            extent_lba: 0,
        }
    }

    fn insert(&mut self, rel_parts: &[&str], abs_path: &Path, size: u32) {
        if rel_parts.is_empty() {
            return;
        }
        if rel_parts.len() == 1 {
            let name = rel_parts[0].to_string();
            self.children.insert(
                name,
                Self {
                    children: BTreeMap::new(),
                    file_path: Some(abs_path.to_path_buf()),
                    size,
                    extent_lba: 0,
                },
            );
        } else {
            let dir = self
                .children
                .entry(rel_parts[0].to_string())
                .or_insert_with(Self::new_dir);
            dir.insert(&rel_parts[1..], abs_path, size);
        }
    }
}

/// Writes a standard ISO-9660 image (with Joliet UTF-16BE long-filename support)
/// so Windows Explorer can mount and browse the exact folder/file hierarchy.
pub fn write_iso_image(iso_path: &Path, files: &[(std::path::PathBuf, String, u64)]) -> std::io::Result<()> {
    let mut root = IsoNode::new_dir();
    for (abs, rel, sz) in files {
        let clamped_size = (*sz).min(u32::MAX as u64) as u32;
        let parts: Vec<&str> = rel
            .split(['/', '\\'])
            .filter(|s| !s.is_empty())
            .collect();
        root.insert(&parts, abs, clamped_size);
    }

    // Reserve sectors:
    // 0..16: System area (zeros)
    // 16: Primary Volume Descriptor (PVD)
    // 17: Joliet Supplementary Volume Descriptor (SVD)
    // 18: Volume Descriptor Set Terminator (VDST)
    let mut next_lba: u32 = 19;

    // Assign LBAs for directories (Joliet tree) and files
    assign_dir_lbas(&mut root, &mut next_lba);
    let root_lba = root.extent_lba;
    let root_size = root.size;
    assign_file_lbas(&mut root, &mut next_lba);
    let total_sectors = next_lba;

    let mut out = File::create(iso_path)?;
    // Write system area + placeholders
    let zero_sector = [0u8; SECTOR_SIZE];
    for _ in 0..total_sectors {
        out.write_all(&zero_sector)?;
    }

    // Write PVD (sector 16)
    let mut pvd = [0u8; SECTOR_SIZE];
    pvd[0] = 1;
    pvd[1..6].copy_from_slice(b"CD001");
    pvd[6] = 1;
    write_padded_ascii(&mut pvd[8..40], "WINDOWS");
    write_padded_ascii(&mut pvd[40..72], "GEMTECH_BACKUP");
    write_both_u32(&mut pvd[80..88], total_sectors);
    write_both_u16(&mut pvd[120..124], 1);
    write_both_u16(&mut pvd[124..128], 1);
    write_both_u16(&mut pvd[128..132], SECTOR_SIZE as u16);
    write_root_record(&mut pvd[156..190], root_lba, root_size);
    pvd[881] = 1;
    out.seek(SeekFrom::Start(16 * SECTOR_SIZE as u64))?;
    out.write_all(&pvd)?;

    // Write Joliet SVD (sector 17)
    let mut svd = [0u8; SECTOR_SIZE];
    svd[0] = 2;
    svd[1..6].copy_from_slice(b"CD001");
    svd[6] = 1;
    write_padded_utf16be(&mut svd[8..40], "WINDOWS");
    write_padded_utf16be(&mut svd[40..72], "GEMTECH_BACKUP");
    write_both_u32(&mut svd[80..88], total_sectors);
    svd[88..91].copy_from_slice(&[0x25, 0x2F, 0x45]); // Joliet UCS-2 Level 3
    write_both_u16(&mut svd[120..124], 1);
    write_both_u16(&mut svd[124..128], 1);
    write_both_u16(&mut svd[128..132], SECTOR_SIZE as u16);
    write_root_record(&mut svd[156..190], root_lba, root_size);
    svd[881] = 1;
    out.seek(SeekFrom::Start(17 * SECTOR_SIZE as u64))?;
    out.write_all(&svd)?;

    // Write VDST (sector 18)
    let mut vdst = [0u8; SECTOR_SIZE];
    vdst[0] = 255;
    vdst[1..6].copy_from_slice(b"CD001");
    vdst[6] = 1;
    out.seek(SeekFrom::Start(18 * SECTOR_SIZE as u64))?;
    out.write_all(&vdst)?;

    // Write directory sectors & file extents
    write_dir_tree(&mut out, &root, root_lba)?;
    write_file_extents(&mut out, &root)?;

    out.flush()?;
    Ok(())
}

fn dir_sector_count(node: &IsoNode) -> u32 {
    let mut bytes = 34 + 34; // '.' and '..'
    for name in node.children.keys() {
        let name_bytes = name.encode_utf16().count() * 2;
        let rec_len = 33 + name_bytes + usize::from(name_bytes % 2 == 0);
        if (bytes % SECTOR_SIZE) + rec_len > SECTOR_SIZE {
            bytes += SECTOR_SIZE - (bytes % SECTOR_SIZE);
        }
        bytes += rec_len;
    }
    ((bytes + SECTOR_SIZE - 1) / SECTOR_SIZE).max(1) as u32
}

fn assign_dir_lbas(node: &mut IsoNode, next_lba: &mut u32) {
    if node.file_path.is_some() {
        return;
    }
    let sectors = dir_sector_count(node);
    node.extent_lba = *next_lba;
    node.size = sectors * SECTOR_SIZE as u32;
    *next_lba += sectors;
    for child in node.children.values_mut() {
        if child.file_path.is_none() {
            assign_dir_lbas(child, next_lba);
        }
    }
}

fn assign_file_lbas(node: &mut IsoNode, next_lba: &mut u32) {
    for child in node.children.values_mut() {
        if child.file_path.is_some() {
            child.extent_lba = *next_lba;
            let sectors = ((child.size as usize + SECTOR_SIZE - 1) / SECTOR_SIZE).max(1) as u32;
            *next_lba += sectors;
        } else {
            assign_file_lbas(child, next_lba);
        }
    }
}

fn write_dir_tree(out: &mut File, node: &IsoNode, parent_lba: u32) -> std::io::Result<()> {
    let mut sector_buf = vec![0u8; node.size as usize];
    let mut pos = 0usize;

    // '.' entry
    let dot = build_dir_record(node.extent_lba, node.size, true, &[0x00]);
    sector_buf[pos..pos + dot.len()].copy_from_slice(&dot);
    pos += dot.len();

    // '..' entry
    let dotdot = build_dir_record(parent_lba, node.size, true, &[0x01]);
    sector_buf[pos..pos + dotdot.len()].copy_from_slice(&dotdot);
    pos += dotdot.len();

    for (name, child) in &node.children {
        let mut utf16 = Vec::with_capacity(name.len() * 2);
        for unit in name.encode_utf16() {
            utf16.extend_from_slice(&unit.to_be_bytes());
        }
        let is_dir = child.file_path.is_none();
        let rec = build_dir_record(child.extent_lba, child.size, is_dir, &utf16);
        if (pos % SECTOR_SIZE) + rec.len() > SECTOR_SIZE {
            pos += SECTOR_SIZE - (pos % SECTOR_SIZE);
        }
        sector_buf[pos..pos + rec.len()].copy_from_slice(&rec);
        pos += rec.len();
    }

    out.seek(SeekFrom::Start(node.extent_lba as u64 * SECTOR_SIZE as u64))?;
    out.write_all(&sector_buf)?;

    for child in node.children.values() {
        if child.file_path.is_none() {
            write_dir_tree(out, child, node.extent_lba)?;
        }
    }
    Ok(())
}

fn write_file_extents(out: &mut File, node: &IsoNode) -> std::io::Result<()> {
    let mut buf = vec![0u8; 64 * 1024];
    for child in node.children.values() {
        if let Some(ref abs_path) = child.file_path {
            out.seek(SeekFrom::Start(child.extent_lba as u64 * SECTOR_SIZE as u64))?;
            if let Ok(mut f) = File::open(abs_path) {
                let mut remaining = child.size as usize;
                while remaining > 0 {
                    let to_read = remaining.min(buf.len());
                    let n = f.read(&mut buf[..to_read])?;
                    if n == 0 {
                        break;
                    }
                    out.write_all(&buf[..n])?;
                    remaining -= n;
                }
            }
        } else {
            write_file_extents(out, child)?;
        }
    }
    Ok(())
}

fn build_dir_record(lba: u32, size: u32, is_dir: bool, id_bytes: &[u8]) -> Vec<u8> {
    let pad = usize::from(id_bytes.len() % 2 == 0);
    let len = 33 + id_bytes.len() + pad;
    let mut rec = vec![0u8; len];
    rec[0] = len as u8;
    write_both_u32(&mut rec[2..10], lba);
    write_both_u32(&mut rec[10..18], size);
    rec[25] = if is_dir { 2 } else { 0 };
    write_both_u16(&mut rec[28..32], 1);
    rec[32] = id_bytes.len() as u8;
    rec[33..33 + id_bytes.len()].copy_from_slice(id_bytes);
    rec
}

fn write_root_record(dst: &mut [u8], lba: u32, size: u32) {
    let rec = build_dir_record(lba, size, true, &[0x00]);
    dst[..rec.len()].copy_from_slice(&rec);
}

fn write_both_u16(dst: &mut [u8], val: u16) {
    dst[0..2].copy_from_slice(&val.to_le_bytes());
    dst[2..4].copy_from_slice(&val.to_be_bytes());
}

fn write_both_u32(dst: &mut [u8], val: u32) {
    dst[0..4].copy_from_slice(&val.to_le_bytes());
    dst[4..8].copy_from_slice(&val.to_be_bytes());
}

fn write_padded_ascii(dst: &mut [u8], s: &str) {
    dst.fill(b' ');
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len());
    dst[..n].copy_from_slice(&bytes[..n]);
}

fn write_padded_utf16be(dst: &mut [u8], s: &str) {
    for chunk in dst.chunks_exact_mut(2) {
        chunk[0] = 0x00;
        chunk[1] = 0x20;
    }
    let mut i = 0;
    for unit in s.encode_utf16() {
        if i + 2 > dst.len() {
            break;
        }
        dst[i..i + 2].copy_from_slice(&unit.to_be_bytes());
        i += 2;
    }
}
