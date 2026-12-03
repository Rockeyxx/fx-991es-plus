use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct PeSection {
    pub va: u32,
    pub vsize: u32,
    pub raw_off: usize,
    pub raw_size: usize,
}

pub struct Pe32<'a> {
    pub bytes: &'a [u8],
    pub image_base: u32,
    pub size_of_image: u32,
    pub sections: Vec<PeSection>,
    pub rsrc_rva: u32,
}

impl<'a> Pe32<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
            return Err("not a MZ/PE binary".into());
        }
        let pe_off = read_u32(bytes, 0x3c)? as usize;
        if pe_off + 24 > bytes.len() || &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
            return Err("missing PE signature".into());
        }
        let num_sections = read_u16(bytes, pe_off + 6)? as usize;
        let opt_size = read_u16(bytes, pe_off + 20)? as usize;
        let opt_off = pe_off + 24;
        if opt_off + opt_size > bytes.len() || opt_size < 0x60 {
            return Err("truncated PE optional header".into());
        }
        let magic = read_u16(bytes, opt_off)?;
        if magic != 0x10b {
            return Err(format!("expected PE32 (0x10b), got 0x{magic:x}"));
        }
        let image_base = read_u32(bytes, opt_off + 28)?;
        let size_of_image = read_u32(bytes, opt_off + 56)?;
        let rsrc_rva = read_u32(bytes, opt_off + 96 + 2 * 8)?;

        let sec_table = opt_off + opt_size;
        let mut sections = Vec::with_capacity(num_sections);
        for i in 0..num_sections {
            let s = sec_table + i * 40;
            if s + 40 > bytes.len() {
                return Err("truncated PE section table".into());
            }
            sections.push(PeSection {
                vsize: read_u32(bytes, s + 8)?,
                va: read_u32(bytes, s + 12)?,
                raw_size: read_u32(bytes, s + 16)? as usize,
                raw_off: read_u32(bytes, s + 20)? as usize,
            });
        }

        Ok(Self {
            bytes,
            image_base,
            size_of_image,
            sections,
            rsrc_rva,
        })
    }

    pub fn map_image(&self) -> Result<Vec<u8>, String> {
        let mut img = vec![0u8; self.size_of_image as usize];
        for sec in &self.sections {
            let dst = sec.va as usize;
            let src = sec.raw_off;
            let copy_len = sec
                .raw_size
                .min(sec.vsize.max(sec.raw_size as u32) as usize);
            if src + copy_len > self.bytes.len() || dst + copy_len > img.len() {
                return Err("PE section exceeds image bounds".into());
            }
            img[dst..dst + copy_len].copy_from_slice(&self.bytes[src..src + copy_len]);
        }
        Ok(img)
    }

    pub fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        for sec in &self.sections {
            let span = sec.vsize.max(sec.raw_size as u32);
            if rva >= sec.va && rva < sec.va + span {
                let rel = (rva - sec.va) as usize;
                if rel < sec.raw_size && sec.raw_off + rel < self.bytes.len() {
                    return Some(sec.raw_off + rel);
                }
            }
        }
        None
    }

    pub fn collect_id_resources(&self) -> Result<HashMap<(u32, u32), &'a [u8]>, String> {
        let rsrc_off = self
            .rva_to_offset(self.rsrc_rva)
            .ok_or_else(|| "missing .rsrc section".to_string())?;
        let mut out = HashMap::new();
        self.walk_rsrc_dir(rsrc_off, rsrc_off, 0, 0, 0, &mut out)?;
        Ok(out)
    }

    fn walk_rsrc_dir(
        &self,
        rsrc_base: usize,
        dir_off: usize,
        depth: u8,
        type_id: u32,
        name_id: u32,
        out: &mut HashMap<(u32, u32), &'a [u8]>,
    ) -> Result<(), String> {
        let named = read_u16(self.bytes, dir_off + 12)? as usize;
        let id_entries = read_u16(self.bytes, dir_off + 14)? as usize;
        let total = named + id_entries;
        for i in 0..total {
            let entry = dir_off + 16 + i * 8;
            let raw_id = read_u32(self.bytes, entry)?;
            let offset_or_sub = read_u32(self.bytes, entry + 4)?;
            let is_dir = (offset_or_sub & 0x8000_0000) != 0;
            let rel = (offset_or_sub & 0x7fff_ffff) as usize;
            let id = raw_id & 0x7fff_ffff;
            match (depth, is_dir) {
                (0, true) => self.walk_rsrc_dir(rsrc_base, rsrc_base + rel, 1, id, 0, out)?,
                (1, true) => self.walk_rsrc_dir(rsrc_base, rsrc_base + rel, 2, type_id, id, out)?,
                (2, false) => {
                    let data_entry = rsrc_base + rel;
                    let data_rva = read_u32(self.bytes, data_entry)?;
                    let data_size = read_u32(self.bytes, data_entry + 4)? as usize;
                    let data_off = self
                        .rva_to_offset(data_rva)
                        .ok_or_else(|| format!("invalid resource RVA 0x{data_rva:x}"))?;
                    if data_off + data_size > self.bytes.len() {
                        return Err("resource payload out of file bounds".into());
                    }
                    out.entry((type_id, name_id))
                        .or_insert(&self.bytes[data_off..data_off + data_size]);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub fn read_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    bytes
        .get(off..off + 2)
        .and_then(|s| s.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| format!("out-of-bounds u16 read at 0x{off:x}"))
}

pub fn read_u32(bytes: &[u8], off: usize) -> Result<u32, String> {
    bytes
        .get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| format!("out-of-bounds u32 read at 0x{off:x}"))
}
