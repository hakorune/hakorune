//! Structural reader for the selected runtime `ar` archive.
//!
//! Two consumers share it: the member walk that collects ELF descriptor
//! sections, and the symbol census that reads the archive's own GNU symbol
//! index instead of running `nm` over every member. Both consumers use the
//! invocation's file and read only the ranges they need.
use super::{c_string_at, u16_at, u32_at, u64_at};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

struct MemberHeader {
    name: String,
    /// Payload start, payload end and the next header (after padding).
    start: u64,
    size: u64,
    next: u64,
}

fn decimal(bytes: &[u8]) -> Result<u64, String> {
    std::str::from_utf8(bytes).ok().and_then(|text| {
        let text = text.trim();
        (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| text.parse::<u64>().ok()).flatten()
    }).ok_or_else(|| "runtime archive member has invalid size".into())
}

#[derive(Debug)]
pub(super) struct RuntimeArchive {
    file: File,
    length: u64,
}

impl RuntimeArchive {
    pub(super) fn open(archive: &Path) -> Result<Self, String> {
        let mut file = File::open(archive)
            .map_err(|error| format!("cannot open runtime archive {}: {error}", archive.display()))?;
        let length = file.metadata().map_err(|error| format!("cannot inspect runtime archive: {error}"))?.len();
        let mut magic = [0u8; 8];
        file.read_exact(&mut magic).map_err(|error| format!("runtime archive header is truncated: {error}"))?;
        if &magic != b"!<arch>\n" {
            return Err("runtime descriptor requires a regular ar archive (thin archives are unsupported)".into());
        }
        Ok(Self { file, length })
    }
}

fn read_header(file: &mut File, position: u64, length: u64) -> Result<MemberHeader, String> {
    file.seek(SeekFrom::Start(position)).map_err(|error| format!("cannot seek runtime archive member: {error}"))?;
    let mut header = [0u8; 60];
    file.read_exact(&mut header).map_err(|error| format!("runtime archive member header is truncated: {error}"))?;
    if &header[58..] != b"`\n" { return Err("runtime archive member header is invalid".into()); }
    let size = decimal(&header[48..58])?;
    let start = position.checked_add(60).ok_or("runtime archive member offset overflows")?;
    let end = start.checked_add(size).ok_or("runtime archive member size overflows")?;
    let next = end.checked_add(size % 2).ok_or("runtime archive member padding overflows")?;
    if next > length { return Err("runtime archive member is truncated".into()); }
    let name = std::str::from_utf8(&header[..16]).map_err(|_| "runtime archive member name is not UTF-8")?.trim_end().to_owned();
    if size % 2 != 0 {
        file.seek(SeekFrom::Start(end)).map_err(|error| format!("cannot seek runtime archive member: {error}"))?;
        let mut padding = [0u8; 1];
        file.read_exact(&mut padding).map_err(|error| format!("runtime archive padding is truncated: {error}"))?;
        if padding[0] != b'\n' { return Err("runtime archive padding is invalid".into()); }
    }
    Ok(MemberHeader { name, start, size, next })
}

fn is_special(name: &str) -> bool { matches!(name, "/" | "//" | "/SYM64/") }

fn read_at(file: &mut File, offset: u64, bytes: &mut [u8]) -> Result<(), String> {
    file.seek(SeekFrom::Start(offset)).map_err(|error| format!("cannot seek runtime archive member: {error}"))?;
    file.read_exact(bytes).map_err(|error| format!("cannot read runtime archive member: {error}"))
}

fn read_range(file: &mut File, offset: u64, size: usize, bytes: &mut Vec<u8>) -> Result<(), String> {
    if size > bytes.len() {
        bytes.try_reserve_exact(size - bytes.len())
            .map_err(|error| format!("cannot allocate runtime archive member buffer: {error}"))?;
    }
    bytes.resize(size, 0);
    read_at(file, offset, bytes)
}

/// ELF payload within one ar member. A BSD extended name is a separate prefix.
struct ObjectRange {
    start: u64,
    len: usize,
}

impl ObjectRange {
    fn of(file: &mut File, header: &MemberHeader, bsd_name: &mut Vec<u8>)
        -> Result<Option<Self>, String> {
        let size = usize::try_from(header.size).map_err(|_| "runtime archive member is too large")?;
        let name_size = match header.name.strip_prefix("#1/") {
            Some(size) => usize::try_from(decimal(size.as_bytes())?)
                .map_err(|_| "runtime archive member name is too large")?,
            None => 0,
        };
        let len = size.checked_sub(name_size).ok_or("runtime archive member name is truncated")?;
        let member_name = if name_size == 0 {
            header.name.as_str()
        } else {
            read_range(file, header.start, name_size, bsd_name)?;
            std::str::from_utf8(bsd_name)
                .map_err(|_| "runtime archive member name is not UTF-8")?.trim_end_matches('\0')
        };
        Ok((!matches!(member_name.trim_end_matches('/'),
            "__.SYMDEF" | "__.SYMDEF SORTED" | "__.SYMDEF_64" | "__.SYMDEF_64 SORTED"))
            .then_some(Self { start: header.start + name_size as u64, len }))
    }

    fn read(&self, file: &mut File, range: Range<usize>, bytes: &mut Vec<u8>) -> Result<(), String> {
        read_range(file, self.start + range.start as u64, range.len(), bytes)
    }

    fn checked_range(&self, start: usize, size: usize, label: &str) -> Result<Range<usize>, String> {
        let end = start.checked_add(size).ok_or_else(|| format!("{label} overflows"))?;
        if end > self.len {
            return Err(format!("{label} is truncated"));
        }
        Ok(start..end)
    }
}

#[derive(Default)]
struct ElfSections {
    headers: Vec<u8>,
    names: Vec<u8>,
}

/// For each requested section, keep the first occurrence or the first error
/// that its independent scan would encounter.
pub(super) type MemberSections<const N: usize> = [Result<Option<Vec<u8>>, String>; N];

impl ElfSections {
    fn read_headers(&mut self, file: &mut File, object: &ObjectRange) -> Result<Option<usize>, String> {
        let mut elf = [0; 64];
        if object.len < elf.len() {
            return Ok(None);
        }
        read_at(file, object.start, &mut elf)?;
        if &elf[..4] != b"\x7fELF" {
            return Ok(None);
        }
        if elf[4] != 2 || elf[5] != 1 {
            return Err("runtime descriptor requires ELF64 little-endian object member".into());
        }
        let section_offset = u64_at(&elf, 40)? as usize;
        let entry_size = u16_at(&elf, 58)? as usize;
        let mut section_count = u16_at(&elf, 60)? as usize;
        let mut names_index = u16_at(&elf, 62)? as usize;
        if entry_size < 64 {
            return Err("runtime descriptor ELF section table is invalid".into());
        }
        let zero = object.checked_range(section_offset, 64, "runtime descriptor ELF section zero")?;
        // ELF puts extended section counts and name indices in section zero.
        if section_count == 0 || names_index == u16::MAX as usize {
            let mut first_header = [0; 64];
            read_at(file, object.start + zero.start as u64, &mut first_header)?;
            if section_count == 0 {
                section_count = u64_at(&first_header, 32)? as usize;
            }
            if names_index == u16::MAX as usize {
                names_index = u32_at(&first_header, 40)? as usize;
            }
        }
        if section_count == 0 || names_index >= section_count {
            return Err("runtime descriptor ELF section table is invalid".into());
        }
        let table_size = entry_size.checked_mul(section_count)
            .ok_or("runtime descriptor ELF section table overflows")?;
        let table = object.checked_range(section_offset, table_size, "runtime descriptor ELF section table")?;
        object.read(file, table, &mut self.headers)?;

        let name_header = &self.headers[names_index * entry_size..][..entry_size];
        let names = object.checked_range(
            u64_at(name_header, 24)? as usize,
            u64_at(name_header, 32)? as usize,
            "runtime descriptor ELF name table",
        )?;
        object.read(file, names, &mut self.names)?;
        Ok(Some(entry_size))
    }

    fn read_member<const N: usize>(
        &mut self,
        file: &mut File,
        object: &ObjectRange,
        wanted: [&[u8]; N],
    ) -> MemberSections<N> {
        let entry_size = match self.read_headers(file, object) {
            Ok(Some(size)) => size,
            Ok(None) => return std::array::from_fn(|_| Ok(None)),
            Err(error) => return std::array::from_fn(|_| Err(error.clone())),
        };
        let valid_utf8 = std::str::from_utf8(&self.names).ok();
        let last_nul = self.names.iter().rposition(|byte| *byte == 0);
        let mut ranges = std::array::from_fn(|_| Ok(None));
        for header in self.headers.chunks_exact(entry_size) {
            let offset = u32_at(header, 0).expect("validated ELF section header") as usize;
            let name = match self.name_tail(offset, valid_utf8, last_nul) {
                Ok(name) => name,
                Err(error) => {
                    for range in &mut ranges {
                        if range.is_ok() {
                            *range = Err(error.clone());
                        }
                    }
                    break;
                }
            };
            for (wanted, range) in wanted.iter().zip(&mut ranges) {
                if !name.starts_with(wanted) || name.get(wanted.len()) != Some(&0) {
                    continue;
                }
                match range {
                    Ok(None) => {
                        *range = object.checked_range(
                            u64_at(header, 24).expect("validated ELF section header") as usize,
                            u64_at(header, 32).expect("validated ELF section header") as usize,
                            "runtime descriptor section",
                        ).map(Some);
                    }
                    Ok(Some(_)) => {
                        *range = Err("runtime descriptor object has duplicate descriptor sections".into());
                    }
                    Err(_) => {}
                }
            }
        }
        ranges.map(|range| {
            let Some(range) = range? else { return Ok(None) };
            let mut bytes = Vec::new();
            object.read(file, range, &mut bytes)?;
            Ok(Some(bytes))
        })
    }

    fn name_tail(&self, offset: usize, valid_utf8: Option<&str>, last_nul: Option<usize>)
        -> Result<&[u8], String> {
        let tail = self.names.get(offset..).ok_or("runtime descriptor ELF name offset is invalid")?;
        if last_nul.is_none_or(|end| offset > end) {
            return Err("runtime descriptor ELF name is unterminated".into());
        }
        if let Some(table) = valid_utf8 {
            if !table.is_char_boundary(offset) {
                return Err("runtime descriptor ELF name is not UTF-8".into());
            }
        } else {
            // Invalid names that no section references do not invalidate a member.
            c_string_at(&self.names, offset)?;
        }
        Ok(tail)
    }
}

impl RuntimeArchive {
    /// Visit each object once. ELF section and name tables are read in bulk.
    pub(super) fn visit_member_sections<const N: usize>(
        &mut self,
        wanted: [&[u8]; N],
        mut visit: impl FnMut(MemberSections<N>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut position = 8;
        let mut bsd_name = Vec::new();
        let mut sections = ElfSections::default();
        while position < self.length {
            let header = read_header(&mut self.file, position, self.length)?;
            if !is_special(&header.name) {
                if let Some(object) = ObjectRange::of(&mut self.file, &header, &mut bsd_name)? {
                    visit(sections.read_member(&mut self.file, &object, wanted))?;
                }
            }
            position = header.next;
        }
        Ok(())
    }
}

impl RuntimeArchive {
    /// One `nm --format=posix` style row (`name T 0 0`) for every required symbol
    /// that the archive's GNU symbol index lists, with the type letter taken from
    /// the defining member's own ELF symbol table.  An archive without a GNU index
    /// is rejected; it is never traversed instead.
    pub(super) fn defined_symbol_rows(&mut self, archive: &Path, wanted: &[&str]) -> Result<String, String> {
        let (file, length) = (&mut self.file, self.length);
        let index = read_header(file, 8, length)?;
        let word: u64 = match index.name.as_str() {
            "/" => 4,
            "/SYM64/" => 8,
            _ => return Err(format!(
                "runtime archive {} has no GNU symbol index; rebuild it with `ranlib`", archive.display())),
        };
        let wanted_index: HashMap<&[u8], usize> = wanted.iter().enumerate().map(|(i, name)| (name.as_bytes(), i)).collect();
        let mut hits: Vec<(u64, usize)> = Vec::new();
        {
            file.seek(SeekFrom::Start(index.start)).map_err(|error| format!("cannot seek runtime archive symbol index: {error}"))?;
            let mut reader = BufReader::with_capacity(1 << 20, (&mut *file).take(index.size));
            let big_endian = |reader: &mut dyn Read| -> Result<u64, String> {
                let mut buffer = [0u8; 8];
                let slot = &mut buffer[8 - word as usize..];
                reader.read_exact(slot).map_err(|_| "runtime archive symbol index is truncated".to_owned())?;
                Ok(u64::from_be_bytes(buffer))
            };
            let count = big_endian(&mut reader)?;
            if count.checked_mul(word).and_then(|bytes| bytes.checked_add(word)).map_or(true, |bytes| bytes > index.size) {
                return Err("runtime archive symbol index is truncated".into());
            }
            let offsets = (0..count).map(|_| big_endian(&mut reader)).collect::<Result<Vec<_>, _>>()?;
            let mut name = Vec::new();
            for offset in offsets {
                name.clear();
                reader.read_until(0, &mut name).map_err(|error| format!("cannot read runtime archive symbol index: {error}"))?;
                if name.pop() != Some(0) { return Err("runtime archive symbol index is truncated".into()); }
                if let Some(&wanted) = wanted_index.get(name.as_slice()) { hits.push((offset, wanted)); }
            }
        }
        hits.sort_unstable();
        let (mut rows, mut bsd_name, mut group) = (String::new(), Vec::new(), 0);
        let mut sections = ElfSections::default();
        while group < hits.len() {
            let offset = hits[group].0;
            let header = read_header(file, offset, length)?;
            let object = if is_special(&header.name) { None } else { ObjectRange::of(file, &header, &mut bsd_name)? }
                .ok_or("runtime archive symbol index names a non-object member")?;
            let [symbols, strings] = sections.read_member(file, &object, [b".symtab", b".strtab"]);
            let (Some(symbols), Some(strings)) = (symbols?, strings?) else {
                return Err("runtime archive member has no ELF symbol table".into());
            };
            while group < hits.len() && hits[group].0 == offset {
                let name = wanted[hits[group].1];
                if !elf_defined_rows(&symbols, &strings, name, &mut rows)? {
                    return Err(format!("runtime archive symbol index lists {name} but its member does not define it"));
                }
                group += 1;
            }
        }
        Ok(rows)
    }
}

/// Append one row per global or weak definition of `name` in this ELF member.
/// Function symbols are `T` (global) or `W` (weak); any other definition gets
/// `D`, so the callers' "not a function definition" rejection is unchanged.
fn elf_defined_rows(symbols: &[u8], strings: &[u8], name: &str, rows: &mut String) -> Result<bool, String> {
    let mut found = false;
    for entry in symbols.chunks_exact(24) {
        let (info, section) = (entry[4], u16_at(entry, 6)?);
        let (binding, kind) = (info >> 4, info & 15);
        if section == 0 || !matches!(binding, 1 | 2) || c_string_at(strings, u32_at(entry, 0)? as usize)? != name {
            continue;
        }
        let letter = match (kind, binding) { (2, 1) => 'T', (2, _) => 'W', _ => 'D' };
        rows.push_str(&format!("{name} {letter} {:x} {:x}\n", u64_at(entry, 8)?, u64_at(entry, 16)?));
        found = true;
    }
    Ok(found)
}
