# fx-991ES PLUS C Native Emulator for Linux

A native Linux emulator for CASIO's **fx-991ES PLUS C Ver. 4.00** hardware (LAPIS nX-U8/100 CPU, segmented memory bus, 96x31 dot-matrix LCD with 18 status indicators, and original skin/keypad sprites) written in Rust — no Wine required.

The CASIO installer is downloaded from [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator) (pinned commit); thanks to its maintainer for hosting it. This repository holds **no** proprietary CASIO files; `install.sh` fetches the upstream Ver. 4.00 installer, verifies its SHA-256, and extracts the ROM, skin bitmaps, key table, icon, and licence text locally on your machine.

## Requirements

- **AppImage release:** `curl` and `coreutils` on Linux x86_64 (no Rust toolchain needed)
- **Building from source (`./install.sh`):** Rust toolchain (`cargo` / `rustc`), `curl`, and `coreutils`
- Linux desktop session (Wayland or X11)
- Optional: `python3` (formats the licence text shown during interactive setup; `zenity` or `kdialog` for GUI first-run prompts from the AppImage)
- Optional (for off-screen GUI integration test `tests/gui_xvfb.sh`): `xvfb-run`, `xdotool`, `imagemagick`

## Install

### AppImage (GitHub Releases, no Rust toolchain required)

Download `fx991es-x86_64.AppImage` from [GitHub Releases](https://github.com/Rockeyxx/fx-991es-plus/releases):

```bash
chmod +x fx991es-x86_64.AppImage
./fx991es-x86_64.AppImage
```

The AppImage ships **no** proprietary CASIO files. On first launch, it fetches the pinned Ver. 4.00 installer, verifies its SHA-256, extracts the ROM and skin assets into `~/.local/share/fx991es/` after you accept the CASIO licence prompt, and starts the emulator (subsequent launches run offline immediately). You can also pass `--unattended` or `FX991_INSTALLER=/path/to/installer.exe`, or build the AppImage locally with `./packaging/build-appimage.sh`.

### Build from Source

```bash
git clone https://github.com/Rockeyxx/fx-991es-plus
cd fx-991es-plus
./install.sh
```

`install.sh` extracts `License.rtf` from the installer and prompts you to accept the CASIO licence terms before installing when run interactively.

- Skip the interactive prompt: `./install.sh --unattended`
- Reuse a local installer `.exe`: `./install.sh "fx-991ES PLUS C Emulator Ver.4.00.exe"`

### Migrating from the Wine Version

If you previously installed the Wine wrapper, run `./uninstall.sh` **first** to remove the legacy Wine prefix (`~/.local/share/wineprefixes/casio-fx991esplusc`) and old launcher, then run `./install.sh` (running `./uninstall.sh` after `./install.sh` would also remove the native installation).

## Run

```bash
fx991es          # compact 289x582 window (default)
fx991es --large  # large 405x816 window
```

Or open **"fx-991ES PLUS C Emulator"** from your application launcher (searchable via `calc`, `casio`, `fx-991`).

### Keyboard Shortcuts

| Host Key | Calculator Key |
|---|---|
| `0`–`9`, `.` | `0`–`9`, `.` |
| `+`, `-`, `*`, `/`, `(`, `)`, `^` | `+`, `-`, `×`, `÷`, `(`, `)`, `x^■` |
| `Enter` or `=` | `=` |
| `Backspace` | `DEL` |
| `Escape` | `AC` |
| Arrow keys | Replay pad (`▲`, `▼`, `◀`, `▶`) |
| `F1` or `Tab` | `SHIFT` |
| `F2` or Left `Ctrl` | `ALPHA` |
| `F3` | `MODE` |
| `F12` | `ON` |
| `s` / `c` / `t` / `l` / `g` | `sin` / `cos` / `tan` / `ln` / `log` |

(`SHIFT` and `ALPHA` are bound to `F1`/`Tab` and `F2`/`Ctrl` rather than PC `Shift` so shifted characters such as `+`, `*`, `(`, `)`, `^` type cleanly in one keystroke.)

## Uninstall

```bash
./uninstall.sh          # keeps ~/.cache/fx991esplusc/installer.exe
./uninstall.sh --purge  # deletes cached installer too
```

## Where Things Go

| What | Path |
|---|---|
| Extracted ROM (`rom.bin`), skin BMPs, `assets.json`, `License.rtf` | `~/.local/share/fx991es/` (override with `FX991_DATA_DIR`) |
| Native binary | `~/.local/bin/fx991es` (override with `FX991_BIN_DIR`) |
| Desktop entry & icon | `~/.local/share/applications/fx991es.desktop`, `~/.local/share/icons/fx991es.ico` |
| Cached installer (reused on reinstall) | `~/.cache/fx991esplusc/` |

## How It Works

Reverse-engineered from the installed Ver. 4.00 binaries using [REA](https://github.com/morluto/rea) (static analysis of the PE files and disassembly), which recovered the installer archive layout, the CASIO hardware/host memory bridge (`0x8e00..0x8e02`), the 96x31 + 18-indicator LCD VRAM mapping (`0xf800..0xf9ff`), and the LAPIS nX-U8/100 LARGE-model execution semantics:

1. **Native Asset Extractor (`crates/fx991es-extract`):** Downloads/verifies the `.exe`, carves the inner MSI (`offset 65932`, `length 14090752`), unpacks the embedded MSZIP CAB streams in Rust (`msi` + `cab`), executes the six x86 `WriteCodeMemory` ROM-reconstruction routines via a bounded `iced-x86` interpreter (`ROM_SHA256`), and exports skin sprites, 50-key geometry (`assets.json`), `License.rtf`, and `fx991es.ico`.
2. **nX-U8 Core & Peripherals (`crates/fx991es-core`):** Emulates the nX-U8/100 LARGE memory model (`PC`/`CSR`, `LR`/`LCSR`, `ELR`/`ECSR`, `DSR`, `STPACP`/`SBYCON`), interrupt table (`XI0INT`, `TM0INT`), the `0x8e00` host bridge, and the LCD VRAM decoder.
3. **Desktop UI (`crates/fx991es-ui`):** `eframe`/`egui` application rendering the faceplate, pressed/normal button sprites, 18 indicators, and 96x31 dot-matrix LCD with dedicated CPU thread synchronization.

## Tests

```bash
bash tests/unit.sh         # fast unit tests (requires cargo; no network or cached installer)
bash tests/integration.sh  # end-to-end install, real-ROM 1+2=3 smoke test, off-screen Xvfb GUI test, uninstall
```

The integration suite uses an isolated throwaway root and runs GUI checks inside `xvfb-run` so your real installation and active display are untouched.

## Credits

Reverse-engineered and built in Rust by **Omar** with **Antigravity** and **Claude Code**. Upstream Ver. 4.00 installer hosted by [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator), analysed using [REA](https://github.com/morluto/rea).

## Licence Note

The code in this repository is released under the [MIT License](LICENSE). That covers this project's own code only, not CASIO's software.

The emulator ROM and graphical skin assets are proprietary CASIO software, sold as a "Single License" product. Neither this repository nor the release AppImage bundles CASIO binaries or art; files are downloaded from [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator) and extracted locally on first setup (`./install.sh` or first AppImage run). Ensure you are entitled to use them.
