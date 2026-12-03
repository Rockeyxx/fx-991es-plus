use std::collections::{BTreeSet, HashMap};
use std::io::{Cursor, Read};

pub struct MsiPayloads {
    pub emulator_exe: Vec<u8>,
    pub skin_dll: Vec<u8>,
    pub license_rtf: Vec<u8>,
}

fn long_file_name(raw: &str) -> &str {
    raw.split('|').next_back().unwrap_or(raw)
}

pub fn unpack_msi_payloads(msi_bytes: &[u8]) -> Result<MsiPayloads, String> {
    let mut pkg = msi::Package::open(Cursor::new(msi_bytes))
        .map_err(|e| format!("failed to open MSI database: {e}"))?;

    let mut key_to_target: HashMap<String, &str> = HashMap::new();
    {
        let rows = pkg
            .select_rows(msi::Select::table("File"))
            .map_err(|e| format!("failed to query MSI File table: {e}"))?;
        for row in rows {
            let key = row["File"].as_str().unwrap_or("");
            let name = long_file_name(row["FileName"].as_str().unwrap_or(""));
            match name {
                "fx-991ES PLUS C Emulator.exe" | "fxESPLUS_P16.dll" | "License.rtf" => {
                    key_to_target.insert(
                        key.to_string(),
                        match name {
                            "fx-991ES PLUS C Emulator.exe" => "exe",
                            "fxESPLUS_P16.dll" => "dll",
                            _ => "rtf",
                        },
                    );
                }
                _ => {}
            }
        }
    }

    let mut cab_streams = BTreeSet::new();
    {
        let rows = pkg
            .select_rows(msi::Select::table("Media"))
            .map_err(|e| format!("failed to query MSI Media table: {e}"))?;
        for row in rows {
            if let Some(cab_name) = row["Cabinet"].as_str() {
                if let Some(stream) = cab_name.strip_prefix('#') {
                    cab_streams.insert(stream.to_string());
                }
            }
        }
    }

    let mut emulator_exe = None;
    let mut skin_dll = None;
    let mut license_rtf = None;

    for stream_name in cab_streams {
        let mut reader = pkg
            .read_stream(&stream_name)
            .map_err(|e| format!("failed to open MSI stream {stream_name}: {e}"))?;
        let mut cab_bytes = Vec::new();
        reader
            .read_to_end(&mut cab_bytes)
            .map_err(|e| format!("failed to read MSI stream {stream_name}: {e}"))?;

        let mut cabinet = cab::Cabinet::new(Cursor::new(&cab_bytes))
            .map_err(|e| format!("invalid CAB stream {stream_name}: {e}"))?;

        let matching: Vec<(String, &'static str)> = cabinet
            .folder_entries()
            .flat_map(|f| f.file_entries())
            .filter_map(|e| {
                key_to_target
                    .get(e.name())
                    .map(|&kind| (e.name().to_string(), kind))
            })
            .collect();

        for (cab_entry, kind) in matching {
            let mut file_reader = cabinet
                .read_file(&cab_entry)
                .map_err(|e| format!("failed to extract {cab_entry}: {e}"))?;
            let mut buf = Vec::new();
            file_reader
                .read_to_end(&mut buf)
                .map_err(|e| format!("failed to decompress {cab_entry}: {e}"))?;
            match kind {
                "exe" => emulator_exe = Some(buf),
                "dll" => skin_dll = Some(buf),
                "rtf" => license_rtf = Some(buf),
                _ => {}
            }
        }
    }

    Ok(MsiPayloads {
        emulator_exe: emulator_exe.ok_or("missing fx-991ES PLUS C Emulator.exe in MSI")?,
        skin_dll: skin_dll.ok_or("missing fxESPLUS_P16.dll in MSI")?,
        license_rtf: license_rtf.ok_or("missing License.rtf in MSI")?,
    })
}
