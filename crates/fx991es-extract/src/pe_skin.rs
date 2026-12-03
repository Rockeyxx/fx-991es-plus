use crate::pe_common::{read_u16, read_u32, Pe32};
use fx991es_core::assets::{AssetsManifest, KeyEntry, Rect};
use std::fs;
use std::path::Path;

const KEY_TABLE_VA: u32 = 0x10004010;
const KEY_COUNT: usize = 50;
const RT_BITMAP: u32 = 2;

const FACE_LARGE_RES_ID: u32 = 3001;
const DISPLAY_POS_LARGE: Rect = Rect {
    x: 58,
    y: 144,
    w: 288,
    h: 93,
};
const SYMBOL_POS_LARGE: Rect = Rect {
    x: 58,
    y: 132,
    w: 288,
    h: 12,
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

pub fn extract_skin_assets(
    dll_bytes: &[u8],
    out_dir: &Path,
    rom_sha256: String,
) -> Result<AssetsManifest, String> {
    let pe = Pe32::parse(dll_bytes)?;
    let resources = pe.collect_id_resources()?;
    let image = pe.map_image()?;

    let skin_dir = out_dir.join("skin");
    fs::create_dir_all(&skin_dir)
        .map_err(|e| format!("failed to create {}: {e}", skin_dir.display()))?;

    let face_dib = resources
        .get(&(RT_BITMAP, FACE_LARGE_RES_ID))
        .ok_or_else(|| format!("missing face bitmap {FACE_LARGE_RES_ID}"))?;
    let (face_width, face_height) = dib_dimensions(face_dib)?;
    fs::write(skin_dir.join("face.bmp"), wrap_dib_as_bmp(face_dib)?)
        .map_err(|e| format!("failed to write face.bmp: {e}"))?;

    let table_off = (KEY_TABLE_VA - pe.image_base) as usize;
    let mut keys = Vec::with_capacity(KEY_COUNT);
    for idx in 0..KEY_COUNT {
        let entry = table_off + idx * 64;
        let ko = read_u32(&image, entry)? as u8;
        let ki = read_u32(&image, entry + 4)? as u8;
        let lg_norm_id = read_u32(&image, entry + 32)?;
        let lg_press_id = read_u32(&image, entry + 36)?;
        let lg_x = read_u32(&image, entry + 40)?;
        let lg_y = read_u32(&image, entry + 44)?;
        let name_va = read_u32(&image, entry + 56)?;
        let vk = read_u32(&image, entry + 60)?;
        let name = read_utf16_cstr(&image, name_va, pe.image_base)?;

        let norm_dib = resources
            .get(&(RT_BITMAP, lg_norm_id))
            .ok_or_else(|| format!("missing key {idx} normal bitmap {lg_norm_id}"))?;
        let press_dib = resources
            .get(&(RT_BITMAP, lg_press_id))
            .ok_or_else(|| format!("missing key {idx} pressed bitmap {lg_press_id}"))?;
        let (w, h) = dib_dimensions(norm_dib)?;

        let normal_bmp = format!("skin/key_{idx:02}_n.bmp");
        let pressed_bmp = format!("skin/key_{idx:02}_p.bmp");
        fs::write(out_dir.join(&normal_bmp), wrap_dib_as_bmp(norm_dib)?)
            .map_err(|e| format!("failed to write {normal_bmp}: {e}"))?;
        fs::write(out_dir.join(&pressed_bmp), wrap_dib_as_bmp(press_dib)?)
            .map_err(|e| format!("failed to write {pressed_bmp}: {e}"))?;

        keys.push(KeyEntry {
            name,
            ko,
            ki,
            vk,
            normal_bmp,
            pressed_bmp,
            rect: Rect {
                x: lg_x,
                y: lg_y,
                w,
                h,
            },
        });
    }

    Ok(AssetsManifest {
        rom_sha256,
        face_bmp: "skin/face.bmp".into(),
        face_width,
        face_height,
        display_pos: DISPLAY_POS_LARGE,
        symbol_pos: SYMBOL_POS_LARGE,
        keys,
    })
}
