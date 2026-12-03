pub mod msi_cab;
pub mod pe_common;
pub mod pe_rom;
pub mod pe_skin;

use fx991es_core::assets::{save_manifest, AssetsManifest};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub const INSTALLER_SHA256: &str =
    "78a5b28f586fe097571973b9adb73194f51af87d9d7f6bb51338688dcb1e3984";
pub const MSI_OFFSET: usize = 65932;
pub const MSI_LENGTH: usize = 14_090_752;
pub const MSI_SHA256: &str = "98c2078cad4e01e17099b353a6a3b204adc2beead904a37b81ca4d1667227fe6";
pub const APP_SHA256: &str = "0aea6f4ed88396a974374ebc0e0ab0cfa5b78f02c6a0961fda86c69ea15013b3";
pub const FXESPLUS_P16_SHA256: &str =
    "337334de19ab05c374eb73983d72b6cd6f5e54806577b7d8590d5487c2ed41cf";
pub const ROM_SHA256: &str = "db2914945be2fac68bf20535edd1ce7b4e24ad1bed1117dc76a182f6f879cffb";
pub const ICON_OFFSET: usize = 1_029_060;
pub const ICON_LENGTH: usize = 270_376;

pub use pe_rom::run_rom_init_x86;
pub use pe_skin::wrap_dib_as_bmp;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn verify_sha256(label: &str, bytes: &[u8], expected: &str) -> Result<(), String> {
    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(format!(
            "{label} SHA-256 mismatch: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

pub fn carve_msi_from_installer(installer_bytes: &[u8]) -> Result<&[u8], String> {
    let end = MSI_OFFSET
        .checked_add(MSI_LENGTH)
        .ok_or_else(|| "MSI slice overflow".to_string())?;
    if installer_bytes.len() < end {
        return Err(format!(
            "installer too small ({} B < {end} B)",
            installer_bytes.len()
        ));
    }
    let msi = &installer_bytes[MSI_OFFSET..end];
    verify_sha256("carved MSI", msi, MSI_SHA256)?;
    Ok(msi)
}

pub fn wrap_dib_as_ico(dib: &[u8]) -> Result<Vec<u8>, String> {
    if dib.is_empty() {
        return Err("empty icon DIB".into());
    }
    let len = u32::try_from(dib.len()).map_err(|_| "icon DIB too large".to_string())?;
    let mut out = Vec::with_capacity(22 + dib.len());
    out.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x01, 0x00]);
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x20, 0x00]);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(dib);
    Ok(out)
}

pub fn extract_all(
    input_path: &Path,
    out_dir: &Path,
    icon_out: &Path,
) -> Result<AssetsManifest, String> {
    let input_bytes = fs::read(input_path)
        .map_err(|e| format!("failed to read {}: {e}", input_path.display()))?;

    let msi_bytes: &[u8] = if sha256_hex(&input_bytes) == MSI_SHA256 {
        &input_bytes
    } else {
        verify_sha256("installer", &input_bytes, INSTALLER_SHA256)?;
        carve_msi_from_installer(&input_bytes)?
    };

    let payloads = msi_cab::unpack_msi_payloads(msi_bytes)?;
    verify_sha256(
        "fx-991ES PLUS C Emulator.exe",
        &payloads.emulator_exe,
        APP_SHA256,
    )?;
    verify_sha256("fxESPLUS_P16.dll", &payloads.skin_dll, FXESPLUS_P16_SHA256)?;

    let rom = pe_rom::extract_rom_from_exe(&payloads.emulator_exe)?;
    verify_sha256("extracted ROM", &rom, ROM_SHA256)?;
    let rom_sha256 = ROM_SHA256.to_string();

    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    fs::write(out_dir.join("rom.bin"), rom).map_err(|e| format!("failed to write rom.bin: {e}"))?;
    fs::write(out_dir.join("License.rtf"), &payloads.license_rtf)
        .map_err(|e| format!("failed to write License.rtf: {e}"))?;

    let manifest = pe_skin::extract_skin_assets(
        &payloads.skin_dll,
        &payloads.emulator_exe,
        out_dir,
        rom_sha256,
    )?;
    save_manifest(out_dir, &manifest)?;

    if let Some(parent) = icon_out.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let dib_end = ICON_OFFSET + ICON_LENGTH;
    let dib = payloads
        .emulator_exe
        .get(ICON_OFFSET..dib_end)
        .ok_or("icon offset out of emulator exe bounds")?;
    fs::write(icon_out, wrap_dib_as_ico(dib)?)
        .map_err(|e| format!("failed to write {}: {e}", icon_out.display()))?;

    Ok(manifest)
}
