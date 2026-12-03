use fx991es_core::assets::{AssetsManifest, KeyEntry, Rect, SkinAssets};
use fx991es_extract::{
    carve_msi_from_installer, run_rom_init_x86, sha256_hex, wrap_dib_as_bmp, wrap_dib_as_ico,
    MSI_LENGTH, MSI_OFFSET,
};

#[test]
fn sha256_matches_known_vector() {
    assert_eq!(
        sha256_hex(b"payload"),
        "239f59ed55e737c77147cf55ad0c1b030b6d7ee748a7426952f9b852d5a935e5"
    );
}

#[test]
fn carve_msi_rejects_short_or_corrupt_input() {
    let short = vec![0u8; MSI_OFFSET + 10];
    assert!(carve_msi_from_installer(&short).is_err());

    let wrong_hash = vec![0u8; MSI_OFFSET + MSI_LENGTH];
    let err = carve_msi_from_installer(&wrong_hash).unwrap_err();
    assert!(err.contains("SHA-256"), "unexpected error: {err}");
}

#[test]
fn wrap_dib_as_bmp_prepends_valid_header_and_pixel_offset() {
    let mut dib = vec![0u8; 44];
    dib[0..4].copy_from_slice(&40u32.to_le_bytes());
    dib[4..8].copy_from_slice(&1i32.to_le_bytes());
    dib[8..12].copy_from_slice(&1i32.to_le_bytes());
    dib[12..14].copy_from_slice(&1u16.to_le_bytes());
    dib[14..16].copy_from_slice(&32u16.to_le_bytes());
    dib[40..44].copy_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);

    let bmp = wrap_dib_as_bmp(&dib).expect("bmp");
    assert_eq!(&bmp[0..2], b"BM");
    let file_size = u32::from_le_bytes(bmp[2..6].try_into().unwrap());
    let px_offset = u32::from_le_bytes(bmp[10..14].try_into().unwrap());
    assert_eq!(file_size as usize, 14 + dib.len());
    assert_eq!(px_offset, 14 + 40);
    assert_eq!(&bmp[14..], &dib[..]);
}

#[test]
fn wrap_dib_as_ico_writes_icondir_header() {
    let dib = vec![0x42u8; 16];
    let ico = wrap_dib_as_ico(&dib).expect("ico");
    assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
    assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()), 16);
    assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 22);
    assert_eq!(&ico[22..], &dib[..]);
}

#[test]
fn bounded_x86_runner_executes_stack_chunk_write_code_memory() {
    let base = 0x0040_0000u32;
    let mut img = vec![0u8; 0x10_000];
    let iat_va = 0x0040_4000u32;
    let chkstk_va = 0x0040_2000u32;
    let cookie_va = 0x0040_2100u32;
    let fn_va = 0x0040_1000u32;

    #[rustfmt::skip]
    let code: &[u8] = &[
        0x55,
        0x8b, 0xec,
        0xb8, 0x10, 0x00, 0x00, 0x00,
        0xe8, 0xf3, 0x0f, 0x00, 0x00,
        0x56,
        0x8b, 0x35, 0x00, 0x40, 0x40, 0x00,
        0xc7, 0x45, 0xf8, 0x11, 0x22, 0x33, 0x44,
        0x8d, 0x45, 0xf8,
        0x50,
        0x6a, 0x04,
        0x68, 0x02, 0x00, 0x01, 0x00,
        0xff, 0xd6,
        0x5e,
        0xe8, 0xd2, 0x10, 0x00, 0x00,
        0x8b, 0xe5,
        0x5d,
        0xc3,
    ];
    img[0x1000..0x1000 + code.len()].copy_from_slice(code);

    let rom = run_rom_init_x86(&mut img, base, &[fn_va], iat_va, chkstk_va, cookie_va)
        .expect("runner succeeds");
    assert_eq!(rom.len(), 0x30000);
    assert_eq!(&rom[0x10002..0x10006], &[0x11, 0x22, 0x33, 0x44]);
    assert_eq!(rom[0x10000], 0x00);
    assert_eq!(rom[0x2ffff], 0x00);
}

#[test]
fn assets_manifest_round_trip() {
    let make_skin = |face: &str, w: u32, h: u32| SkinAssets {
        face_bmp: face.into(),
        face_width: w,
        face_height: h,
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
        symbol_on_bmp: "symbol_on.bmp".into(),
        symbol_off_bmp: "symbol_off.bmp".into(),
        symbol_x_ends: [
            5, 11, 18, 30, 45, 60, 85, 99, 113, 120, 127, 134, 146, 159, 177, 184, 191, 206,
        ],
        keys: vec![KeyEntry {
            name: "[SHIFT]".into(),
            ko: 128,
            ki: 1,
            vk: 113,
            normal_bmp: "key_0_n.bmp".into(),
            pressed_bmp: "key_0_p.bmp".into(),
            rect: Rect {
                x: 40,
                y: 292,
                w: 44,
                h: 28,
            },
        }],
    };
    let manifest = AssetsManifest {
        rom_sha256: "abc".into(),
        small: make_skin("small/face.bmp", 289, 582),
        large: make_skin("large/face.bmp", 405, 816),
    };
    let json = serde_json::to_string(&manifest).unwrap();
    let parsed: AssetsManifest = serde_json::from_str(&json).unwrap();
    assert_eq!(manifest, parsed);
    assert_eq!(parsed.skin(false).face_width, 289);
    assert_eq!(parsed.skin(true).face_width, 405);
}
