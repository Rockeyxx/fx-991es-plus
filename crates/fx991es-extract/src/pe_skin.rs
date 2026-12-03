use crate::pe_common::{read_u16, read_u32, Pe32};
use fx991es_core::assets::{AssetsManifest, KeyEntry, Rect, SkinAssets};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const KEY_TABLE_VA: u32 = 0x10004010;
const KEY_COUNT: usize = 50;
const RT_BITMAP: u32 = 2;

struct SkinSpec {
    subdir: &'static str,
    face_res_id: u32,
    display_pos: Rect,
    symbol_pos: Rect,
    symbol_on_res_id: u32,
    symbol_off_res_id: u32,
    symbol_x_ends: [u32; 18],
    key_field_offset: usize,
}

const SMALL_SPEC: SkinSpec = SkinSpec {
    subdir: "small",
    face_res_id: 3000,
    display_pos: Rect {
        x: 48,
        y: 104,
        w: 192,
        h: 62,
    },
    symbol_pos: Rect {
        x: 41,
        y: 96,
        w: 206,
        h: 8,
    },
    symbol_on_res_id: 134,
    symbol_off_res_id: 144,
    symbol_x_ends: [
        5, 11, 18, 30, 45, 60, 85, 99, 113, 120, 127, 134, 146, 159, 177, 184, 191, 206,
    ],
    key_field_offset: 8,
};

const LARGE_SPEC: SkinSpec = SkinSpec {
    subdir: "large",
    face_res_id: 3001,
    display_pos: Rect {
        x: 58,
        y: 144,
        w: 288,
        h: 93,
    },
    symbol_pos: Rect {
        x: 58,
        y: 132,
        w: 288,
        h: 12,
    },
    symbol_on_res_id: 135,
    symbol_off_res_id: 145,
    symbol_x_ends: [
        8, 19, 30, 49, 67, 91, 122, 141, 159, 170, 179, 189, 206, 221, 247, 258, 267, 288,
    ],
    key_field_offset: 32,
};

pub fn wrap_dib_as_bmp(dib: &[u8]) -> Result<Vec<u8>, String> {
    if dib.len() < 16 {
        return Err("DIB payload too short".into());
    }
    let header_size = read_u32(dib, 0)? as usize;
    if header_size < 40 || dib.len() < header_size {
        return Err(format!("unexpected DIB header size {header_size}"));
    }
    let bpp = read_u16(dib, 14)? as u32;
    let colors_used = read_u32(dib, 32)?;
    let palette_entries = if bpp <= 8 {
        if colors_used != 0 {
            colors_used
        } else {
            1u32 << bpp
        }
    } else {
        0
    };
    let pixel_offset = 14 + header_size as u32 + palette_entries * 4;
    let total_size = 14 + dib.len() as u32;

    let mut out = Vec::with_capacity(total_size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&total_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&pixel_offset.to_le_bytes());
    out.extend_from_slice(dib);
    Ok(out)
}

fn dib_dimensions(dib: &[u8]) -> Result<(u32, u32), String> {
    let w = read_u32(dib, 4)? as i32;
    let h = read_u32(dib, 8)? as i32;
    Ok((w.unsigned_abs(), h.unsigned_abs()))
}

fn read_utf16_cstr(image: &[u8], va: u32, image_base: u32) -> Result<String, String> {
    if va < image_base {
        return Err(format!("string VA 0x{va:x} below image base"));
    }
    let start = (va - image_base) as usize;
    let mut units = Vec::new();
    let mut i = start;
    while i + 1 < image.len() {
        let u = u16::from_le_bytes([image[i], image[i + 1]]);
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
    }
    Ok(String::from_utf16_lossy(&units))
}

fn write_bitmap_resource(
    resources: &HashMap<(u32, u32), &[u8]>,
    res_id: u32,
    out_dir: &Path,
    rel_path: &str,
) -> Result<(u32, u32), String> {
    let dib = resources
        .get(&(RT_BITMAP, res_id))
        .ok_or_else(|| format!("missing bitmap resource {res_id}"))?;
    let dims = dib_dimensions(dib)?;
    fs::write(out_dir.join(rel_path), wrap_dib_as_bmp(dib)?)
        .map_err(|e| format!("failed to write {rel_path}: {e}"))?;
    Ok(dims)
}

fn extract_skin_variant(
    spec: &SkinSpec,
    dll_resources: &HashMap<(u32, u32), &[u8]>,
    exe_resources: &HashMap<(u32, u32), &[u8]>,
    image: &[u8],
    image_base: u32,
    out_dir: &Path,
) -> Result<SkinAssets, String> {
    let skin_dir = out_dir.join("skin").join(spec.subdir);
    fs::create_dir_all(&skin_dir)
        .map_err(|e| format!("failed to create {}: {e}", skin_dir.display()))?;

    let face_bmp = format!("skin/{}/face.bmp", spec.subdir);
    let (face_width, face_height) =
        write_bitmap_resource(dll_resources, spec.face_res_id, out_dir, &face_bmp)?;

    let symbol_on_bmp = format!("skin/{}/symbol_on.bmp", spec.subdir);
    write_bitmap_resource(
        exe_resources,
        spec.symbol_on_res_id,
        out_dir,
        &symbol_on_bmp,
    )?;
    let symbol_off_bmp = format!("skin/{}/symbol_off.bmp", spec.subdir);
    write_bitmap_resource(
        exe_resources,
        spec.symbol_off_res_id,
        out_dir,
        &symbol_off_bmp,
    )?;

    let table_off = (KEY_TABLE_VA - image_base) as usize;
    let foff = spec.key_field_offset;
    let mut keys = Vec::with_capacity(KEY_COUNT);
    for idx in 0..KEY_COUNT {
        let entry = table_off + idx * 64;
        let ko = read_u32(image, entry)? as u8;
        let ki = read_u32(image, entry + 4)? as u8;
        let norm_id = read_u32(image, entry + foff)?;
        let press_id = read_u32(image, entry + foff + 4)?;
        let x = read_u32(image, entry + foff + 8)?;
        let y = read_u32(image, entry + foff + 12)?;
        let name_va = read_u32(image, entry + 56)?;
        let vk = read_u32(image, entry + 60)?;
        let name = read_utf16_cstr(image, name_va, image_base)?;

        let normal_bmp = format!("skin/{}/key_{idx:02}_n.bmp", spec.subdir);
        let pressed_bmp = format!("skin/{}/key_{idx:02}_p.bmp", spec.subdir);
        let (w, h) = write_bitmap_resource(dll_resources, norm_id, out_dir, &normal_bmp)?;
        write_bitmap_resource(dll_resources, press_id, out_dir, &pressed_bmp)?;

        keys.push(KeyEntry {
            name,
            ko,
            ki,
            vk,
            normal_bmp,
            pressed_bmp,
            rect: Rect { x, y, w, h },
        });
    }

    Ok(SkinAssets {
        face_bmp,
        face_width,
        face_height,
        display_pos: spec.display_pos,
        symbol_pos: spec.symbol_pos,
        symbol_on_bmp,
        symbol_off_bmp,
        symbol_x_ends: spec.symbol_x_ends,
        keys,
    })
}

pub fn extract_skin_assets(
    dll_bytes: &[u8],
    exe_bytes: &[u8],
    out_dir: &Path,
    rom_sha256: String,
) -> Result<AssetsManifest, String> {
    let dll_pe = Pe32::parse(dll_bytes)?;
    let dll_resources = dll_pe.collect_id_resources()?;
    let image = dll_pe.map_image()?;
    let exe_pe = Pe32::parse(exe_bytes)?;
    let exe_resources = exe_pe.collect_id_resources()?;

    let small = extract_skin_variant(
        &SMALL_SPEC,
        &dll_resources,
        &exe_resources,
        &image,
        dll_pe.image_base,
        out_dir,
    )?;
    let large = extract_skin_variant(
        &LARGE_SPEC,
        &dll_resources,
        &exe_resources,
        &image,
        dll_pe.image_base,
        out_dir,
    )?;

    Ok(AssetsManifest {
        rom_sha256,
        small,
        large,
    })
}
