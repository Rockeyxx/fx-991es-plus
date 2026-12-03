use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyEntry {
    pub name: String,
    pub ko: u8,
    pub ki: u8,
    pub vk: u32,
    pub normal_bmp: String,
    pub pressed_bmp: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinAssets {
    pub face_bmp: String,
    pub face_width: u32,
    pub face_height: u32,
    pub display_pos: Rect,
    pub symbol_pos: Rect,
    pub symbol_on_bmp: String,
    pub symbol_off_bmp: String,
    pub symbol_x_ends: [u32; 18],
    pub keys: Vec<KeyEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetsManifest {
    pub rom_sha256: String,
    pub small: SkinAssets,
    pub large: SkinAssets,
}

impl AssetsManifest {
    pub fn skin(&self, large: bool) -> &SkinAssets {
        if large {
            &self.large
        } else {
            &self.small
        }
    }
}

pub fn load_manifest(dir: &Path) -> Result<AssetsManifest, String> {
    let path = dir.join("assets.json");
    let raw =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))
}

pub fn save_manifest(dir: &Path, manifest: &AssetsManifest) -> Result<(), String> {
    let path = dir.join("assets.json");
    let json = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("failed to serialize assets.json: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(custom) = env::var("FX991_DATA_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("fx991es");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/fx991es")
}
