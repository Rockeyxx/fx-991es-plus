use fx991es_core::assets::resolve_data_dir;
use fx991es_extract::extract_all;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    let mut input: Option<PathBuf> = None;
    let mut out_dir = resolve_data_dir();
    let mut icon_out: Option<PathBuf> = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" => input = args.next().map(PathBuf::from),
            "--out-dir" => {
                if let Some(v) = args.next() {
                    out_dir = PathBuf::from(v);
                }
            }
            "--icon-out" => icon_out = args.next().map(PathBuf::from),
            "-h" | "--help" => {
                println!(
                    "Usage: fx991es-extract --input <installer.exe|fx991.msi> [--out-dir <dir>] [--icon-out <path>]"
                );
                return;
            }
            other => {
                eprintln!("unknown argument: {other}");
                process::exit(2);
            }
        }
    }

    let Some(input_path) = input else {
        eprintln!("error: --input is required");
        process::exit(2);
    };
    let icon_path = icon_out.unwrap_or_else(|| {
        let data = env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".into())).join(".local/share")
            });
        data.join("icons/fx991es.ico")
    });

    match extract_all(&input_path, &out_dir, &icon_path) {
        Ok(manifest) => {
            println!("Extracted ROM SHA-256: {}", manifest.rom_sha256);
            println!(
                "Extracted skins small {}x{} / large {}x{} ({} keys) to {}",
                manifest.small.face_width,
                manifest.small.face_height,
                manifest.large.face_width,
                manifest.large.face_height,
                manifest.small.keys.len(),
                out_dir.display()
            );
        }
        Err(err) => {
            eprintln!("error: {err}");
            process::exit(1);
        }
    }
}
