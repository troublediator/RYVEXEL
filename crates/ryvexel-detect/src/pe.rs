use serde::{Deserialize, Serialize};

const MAX_SECTIONS: usize = 96;
const MAX_IMPORTS: usize = 256;
const MAX_DESCRIPTORS: usize = 1024;
const MAX_THUNKS: usize = 16_384;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeSection {
    pub name: String,
    pub virtual_size: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeInfo {
    pub machine: u16,
    pub subsystem: u16,
    pub timestamp: u32,
    pub entry_point: u32,
    pub characteristics: u16,
    pub sections: Vec<PeSection>,
    pub imports: Vec<String>,
    pub product_name: Option<String>,
    pub company_name: Option<String>,
    pub original_filename: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PeParse {
    NotPe,
    Parsed(PeInfo),
    Corrupt { reason: String },
}

pub fn parse_pe(data: &[u8]) -> PeParse {
    if data.len() < 2 || &data[0..2] != b"MZ" {
        return PeParse::NotPe;
    }
    match parse_pe_inner(data) {
        Ok(info) => PeParse::Parsed(info),
        Err(reason) => PeParse::Corrupt { reason },
    }
}

fn parse_pe_inner(data: &[u8]) -> Result<PeInfo, String> {
    if data.len() < 64 {
        return Err("DOS header is truncated".into());
    }
    let pe_offset = read_u32(data, 0x3c)? as usize;
    if pe_offset < 64 {
        return Err("PE header offset is inside the DOS header".into());
    }
    if pe_offset
        .checked_add(24)
        .ok_or("PE header offset overflow")?
        > data.len()
    {
        return Err("PE header is truncated".into());
    }
    if &data[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return Err("PE signature is missing".into());
    }
    let machine = read_u16(data, pe_offset + 4)?;
    let section_count = read_u16(data, pe_offset + 6)? as usize;
    let timestamp = read_u32(data, pe_offset + 8)?;
    let optional_size = read_u16(data, pe_offset + 20)? as usize;
    let characteristics = read_u16(data, pe_offset + 22)?;
    if section_count == 0 || section_count > MAX_SECTIONS {
        return Err("section count is outside the accepted range".into());
    }
    let optional_offset = pe_offset + 24;
    if optional_offset
        .checked_add(optional_size)
        .ok_or("optional header overflow")?
        > data.len()
    {
        return Err("optional header is truncated".into());
    }
    if optional_size < 2 {
        return Err("optional header is missing".into());
    }
    let magic = read_u16(data, optional_offset)?;
    let (entry_point, subsystem, data_dir_offset, data_dir_count) = match magic {
        0x10b => {
            if optional_size < 96 {
                return Err("PE32 optional header is truncated".into());
            }
            (
                read_u32(data, optional_offset + 16)?,
                read_u16(data, optional_offset + 68)?,
                optional_offset + 96,
                read_u32(data, optional_offset + 92)? as usize,
            )
        }
        0x20b => {
            if optional_size < 112 {
                return Err("PE32+ optional header is truncated".into());
            }
            (
                read_u32(data, optional_offset + 16)?,
                read_u16(data, optional_offset + 68)?,
                optional_offset + 112,
                read_u32(data, optional_offset + 108)? as usize,
            )
        }
        _ => return Err("optional header magic is not PE32 or PE32+".into()),
    };

    let section_table = optional_offset + optional_size;
    let section_bytes = section_count
        .checked_mul(40)
        .ok_or("section table overflow")?;
    if section_table
        .checked_add(section_bytes)
        .ok_or("section table overflow")?
        > data.len()
    {
        return Err("section table is truncated".into());
    }

    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table + index * 40;
        let name = read_section_name(&data[offset..offset + 8]);
        sections.push(PeSection {
            name,
            virtual_size: read_u32(data, offset + 8)?,
            raw_size: read_u32(data, offset + 16)?,
            characteristics: read_u32(data, offset + 36)?,
        });
    }

    let imports = read_imports(
        data,
        magic == 0x20b,
        &sections,
        section_table,
        data_dir_offset,
        data_dir_count,
    )?;
    let (product_name, company_name, original_filename) = read_version_strings(
        data,
        &sections,
        section_table,
        data_dir_offset,
        data_dir_count,
    );

    Ok(PeInfo {
        machine,
        subsystem,
        timestamp,
        entry_point,
        characteristics,
        sections,
        imports,
        product_name,
        company_name,
        original_filename,
    })
}

fn read_imports(
    data: &[u8],
    wide: bool,
    sections: &[PeSection],
    section_table: usize,
    data_dir_offset: usize,
    data_dir_count: usize,
) -> Result<Vec<String>, String> {
    if data_dir_count < 2 {
        return Ok(Vec::new());
    }
    let dir = data_dir_offset + 8;
    if dir + 8 > data.len() {
        return Err("import directory entry is truncated".into());
    }
    let import_rva = read_u32(data, dir)?;
    let import_size = read_u32(data, dir + 4)?;
    if import_rva == 0 || import_size == 0 {
        return Ok(Vec::new());
    }
    let mut descriptor = rva_to_offset(data, sections, section_table, import_rva)
        .ok_or("import directory RVA could not be mapped")?;
    let mut imports = Vec::new();
    let mut thunks_left = MAX_THUNKS;
    for _ in 0..MAX_DESCRIPTORS {
        if descriptor + 20 > data.len() {
            return Err("import descriptor is truncated".into());
        }
        let name_rva = read_u32(data, descriptor + 12)?;
        let first_thunk = read_u32(data, descriptor + 16)?;
        let original_thunk = read_u32(data, descriptor)?;
        if name_rva == 0 && first_thunk == 0 && original_thunk == 0 {
            break;
        }
        if let Some(name_offset) = rva_to_offset(data, sections, section_table, name_rva) {
            if let Some(dll) = read_c_string(data, name_offset) {
                imports.push(dll);
            }
        }
        let thunk_rva = if original_thunk != 0 {
            original_thunk
        } else {
            first_thunk
        };
        if thunk_rva != 0 {
            if let Some(mut thunk) = rva_to_offset(data, sections, section_table, thunk_rva) {
                while thunks_left > 0 && thunk + 4 <= data.len() {
                    thunks_left -= 1;
                    let value = read_u32(data, thunk)?;
                    let (empty, ordinal) = if wide {
                        let high = read_u32(data, thunk + 4)?;
                        (value == 0 && high == 0, high & 0x8000_0000 != 0)
                    } else {
                        (value == 0, value & 0x8000_0000 != 0)
                    };
                    if empty {
                        break;
                    }
                    if !ordinal {
                        if let Some(hint_offset) =
                            rva_to_offset(data, sections, section_table, value)
                        {
                            if let Some(name) = read_c_string(data, hint_offset.saturating_add(2)) {
                                imports.push(name);
                            }
                        }
                    }
                    thunk += if wide { 8 } else { 4 };
                    if imports.len() >= MAX_IMPORTS {
                        return Ok(imports);
                    }
                }
            }
        }
        descriptor += 20;
        if imports.len() >= MAX_IMPORTS {
            break;
        }
    }
    Ok(imports)
}

fn read_version_strings(
    data: &[u8],
    sections: &[PeSection],
    section_table: usize,
    data_dir_offset: usize,
    data_dir_count: usize,
) -> (Option<String>, Option<String>, Option<String>) {
    if data_dir_count < 3 {
        return (None, None, None);
    }
    let dir = data_dir_offset + 16;
    if dir + 8 > data.len() {
        return (None, None, None);
    }
    let resource_rva = match read_u32(data, dir) {
        Ok(value) => value,
        Err(_) => return (None, None, None),
    };
    let resource_size = match read_u32(data, dir + 4) {
        Ok(value) => value as usize,
        Err(_) => return (None, None, None),
    };
    if resource_rva == 0 || resource_size == 0 {
        return (None, None, None);
    }
    let Some(resource_offset) = rva_to_offset(data, sections, section_table, resource_rva) else {
        return (None, None, None);
    };
    let end = resource_offset
        .saturating_add(resource_size)
        .min(data.len());
    if resource_offset >= end {
        return (None, None, None);
    }
    let blob = &data[resource_offset..end];
    (
        find_version_string(blob, "ProductName"),
        find_version_string(blob, "CompanyName"),
        find_version_string(blob, "OriginalFilename"),
    )
}

fn find_version_string(blob: &[u8], key: &str) -> Option<String> {
    let mut needle = Vec::new();
    for unit in key.encode_utf16() {
        needle.extend_from_slice(&unit.to_le_bytes());
    }
    needle.extend_from_slice(&[0, 0]);
    let position = blob
        .windows(needle.len())
        .position(|window| window == needle)?;
    let mut cursor = position + needle.len();
    while cursor + 1 < blob.len() && blob[cursor] == 0 && blob[cursor + 1] == 0 {
        cursor += 2;
    }
    let mut units = Vec::new();
    while cursor + 1 < blob.len() {
        let unit = u16::from_le_bytes([blob[cursor], blob[cursor + 1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
        cursor += 2;
        if units.len() > 256 {
            break;
        }
    }
    let value = String::from_utf16(&units).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn rva_to_offset(
    data: &[u8],
    sections: &[PeSection],
    section_table: usize,
    rva: u32,
) -> Option<usize> {
    for (index, section) in sections.iter().enumerate() {
        let header = section_table + index * 40;
        let virtual_address = read_u32(data, header + 12).ok()?;
        let raw_size = section.raw_size;
        let raw_pointer = read_u32(data, header + 20).ok()?;
        let span = section.virtual_size.max(raw_size);
        if rva >= virtual_address && rva < virtual_address.saturating_add(span) {
            let delta = rva - virtual_address;
            let offset = raw_pointer.checked_add(delta)? as usize;
            if offset < data.len() {
                return Some(offset);
            }
        }
    }
    None
}

fn read_section_name(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn read_c_string(data: &[u8], offset: usize) -> Option<String> {
    if offset >= data.len() {
        return None;
    }
    let end = data[offset..]
        .iter()
        .take(257)
        .position(|byte| *byte == 0)
        .map(|index| offset + index)?;
    Some(String::from_utf8_lossy(&data[offset..end]).into_owned())
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| format!("truncated u16 at {offset}"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("truncated u32 at {offset}"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub fn writable_executable_sections(info: &PeInfo) -> Vec<String> {
    const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
    const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;
    info.sections
        .iter()
        .filter(|section| {
            section.characteristics & IMAGE_SCN_MEM_EXECUTE != 0
                && section.characteristics & IMAGE_SCN_MEM_WRITE != 0
        })
        .map(|section| section.name.clone())
        .collect()
}
