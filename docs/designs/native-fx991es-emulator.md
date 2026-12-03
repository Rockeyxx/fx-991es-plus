# Native Linux CASIO fx-991ES PLUS C Emulator

*   **Author:** Rockeyxx
*   **Status:** Proposed
*   **Date:** 2026-12-03

--------------------------------------------------------------------------------

## Overview

This project replaces the current Wine-based wrapper in `fx-991es-plus` with a native Linux CASIO fx-991ES PLUS C (Ver. 4.00) emulator written in Rust. The upstream Windows installer (`fx-991ES PLUS C Emulator Ver.4.00.exe`) is downloaded from the upstream repository [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator) (pinned at commit `88292296b70f4dc5eaefbd6b686b5e7e2e9ed9cc`). Instead of running CASIO's Windows binaries through Wine, the native emulator extracts the Ver. 4.00 ROM image, skin bitmaps, and layout/keymap tables from the downloaded installer at setup time and executes the ROM directly on a native Rust nX-U8 CPU and peripheral implementation.

## The Problem

The existing repository relies on Wine (`wineboot`, `wine msiexec`, `wineserver`) to install and run `fx-991ES PLUS C Emulator.exe` inside a 64-bit WoW64 prefix. That setup adds a heavy Wine runtime dependency, requires XWayland/Wine window integration, and leaves CASIO's CPU, memory, and UI logic unexamined inside Windows PE binaries.

Initial reverse engineering of the installed Ver. 4.00 binaries using REA (Hopper Disassembler and PE resource inspection) and `objdump` shows how CASIO's Windows emulator is split:

1.  **`SimU8engine.dll`** implements the OKI/LAPIS nX-U8/100 CPU core (`CSimU8core`: instruction decode/execution, `SMALL`/`LARGE` memory models, DSR prefix handling, interrupt checks, and `SBYCON` `0xf009` standby state transitions).
2.  **`SimU8.dll`** wraps `SimU8engine.dll` with the memory model (`0x00000..0x2ffff` code space, `0x0000..0x7fff` ROM window, `0x08000..0x8ffff` data space), interrupt table setup, and host callback dispatch whenever `m_Execute` returns non-zero or `CSimU8core+0xb9` (`HALT`/`STOP`/`BRK`) is set.
3.  **`fx-991ES PLUS C Emulator.exe`** initializes the memory layout at `0x413600` (`SetMemoryModel(1)` for LARGE mode, `SetCodeMemorySize(0, 0x2ffff)`, `SetDataMemorySize(0x8000, 0x8ffff)`, `SetRomWindowSize(0, 0x7fff)`, `SetCodeMemoryDefaultCode(0)`), populates the 128 KB ROM (`0x00000..0x1ffff`) inside the 192 KB code space via 8,167 `WriteCodeMemory` calls from six compiled x86 functions (`0x414c20`, `0x428c10`, `0x43c9b0`, `0x450860`, `0x4649b0`, `0x4785c0`), configures the interrupt table at `0x413150`, zeroes `0x8dff..0x8efe`, initializes `0xf050 = 0`, `0x8e01 = 0`, `0x8e02 = 0`, and `0xf800..0xf9ff`, and handles LCD/keypad/timer events in callback `0x413a70`.
4.  **`fxESPLUS_P16.dll`** (`SHA-256: 337334de19ab05c374eb73983d72b6cd6f5e54806577b7d8590d5487c2ed41cf`) holds 204 PE bitmap resources (calculator face and key graphics) and exports fixed geometry and keymap functions (`GetFaceSize`, `GetDisplayPosition`, `GetSymbolPosition`, `GetKeyCount`, `GetKeyInfo`, `GetKeyboardInfo`, `LoadBitmapData`, `LoadKeyBitmapData`).

By reverse-engineering these exact contracts with REA, we can replace the Wine runtime entirely with a native Rust binary and a deterministic local asset extractor.

## Goals

*   **Zero Wine runtime dependency:** Run the fx-991ES PLUS C Ver. 4.00 emulator natively on Linux as a compiled Rust binary (`fx991es`).
*   **REA-verified accuracy:** Derive the nX-U8 instruction semantics, LARGE-model call/return behavior, memory map, interrupt table, SFR behavior (`0xf0xx` / `0x8e00..0x8e02`), LCD VRAM (`0xf800..0xf9ff`) + status indicator mapping, and keypad matrix directly from `SimU8engine.dll`, `SimU8.dll`, `fxESPLUS_P16.dll`, and `fx-991ES PLUS C Emulator.exe`, verified against a differential trace oracle.
*   **Deterministic asset extraction without redistributing CASIO files:** Preserve the repository rule that no proprietary CASIO binaries, ROMs, fonts, or bitmaps are committed to git. Provide an installer/extractor that fetches the pinned upstream `.exe` from `kishyassin/casio-fx-991es-emulator`, verifies SHA-256 digests, unpacks the embedded MSI/CABs natively, and extracts `rom.bin`, skin bitmaps, and `assets.json` into `~/.local/share/fx991es/` (plus the icon at `~/.local/share/icons/fx991es.ico`).
*   **Desktop integration:** Provide `./install.sh`, `./uninstall.sh`, `fx991es` in `~/.local/bin`, and a `.desktop` entry + extracted 256 px icon so the native app replaces the Wine launcher cleanly.
*   **Automated verification:** Ship unit tests for the nX-U8 CPU instructions, memory/SFR bus, and asset parser/extractor, plus headless ROM boot/LCD/key-injection integration tests verified against golden reference captures.

## Non-Goals

*   **Supporting other CASIO models:** Only `fx-991ES PLUS C Emulator Ver. 4.00` (pinned SHA-256) is targeted in this design.
*   **Reverse-engineering or bypassing CASIO online/offline licensing mechanics:** Activation/serial-check internals are out of scope; the native emulator implements the calculator hardware/ROM behavior directly.
*   **Executing arbitrary Windows PE binaries at runtime:** Once extracted at install time, no Windows DLLs or `.exe` files are loaded or executed when running `fx991es`.
*   **Clean-room reimplementation of CASIO's math algorithms in Rust:** Math evaluation runs inside the extracted Ver. 4.00 ROM on the Rust nX-U8 CPU core.
*   **Audio, printing, or key-log export in v1:** Initial scope covers the interactive calculator window (LCD + indicators + clickable/keyboard-mapped keypad) and headless test harness.

## Open Questions

*   **Question 1 (Exact SFR table, segment-1+ data reads, and LCD bit map):** Complete SFR register side-effects in `SimU8.dll`, exact segment-1+ data read behavior (`SetDataMemorySize(0x8000, 0x8ffff)`), and the exact bit-to-dot / status-indicator mapping in `0xf800..0xf9ff` will be finalized via REA in Milestones 2–3. `ROM_SHA256` (`db2914945be2fac68bf20535edd1ce7b4e24ad1bed1117dc76a182f6f879cffb`) is verified and pinned from Milestone 1 extraction.

## Critical User Journeys (CUJs)

### CUJ 1: First-Time Native Install and Asset Extraction

*   **Given**: A Linux host with Rust/Cargo and `curl`, with no Wine installed and no CASIO files in the repository.
*   **When**: The user runs `./install.sh` (or `./install.sh [--unattended] /path/to/fx-991ES PLUS C Emulator Ver.4.00.exe`).
*   **Then**: The installer verifies the installer SHA-256, carves and verifies the embedded MSI, unpacks `fx-991ES PLUS C Emulator.exe`, `fxESPLUS_P16.dll`, and `License.rtf` natively without Wine (displaying `License.rtf` unless `--unattended` is passed), extracts the verified `rom.bin`, skin bitmaps, and `assets.json` into `~/.local/share/fx991es/`, writes `~/.local/share/icons/fx991es.ico`, builds/installs `fx991es` to `~/.local/bin/fx991es`, and writes `~/.local/share/applications/fx991es.desktop`.

### CUJ 2: Interactive Calculation in Native Window

*   **Given**: Assets are extracted in `~/.local/share/fx991es/` and `fx991es` is installed.
*   **When**: The user launches `fx991es` (or selects it in the app launcher), clicks calculator keys or presses mapped keyboard keys (e.g., `1`, `+`, `2`, `=`, `F1`/`Tab` for `SHIFT`, `M` for `MODE`), and either executes `SHIFT`+`AC` (`OFF`) or closes the window.
*   **Then**: The nX-U8 CPU boots the Ver. 4.00 ROM, renders the 96x31 dot-matrix LCD and status indicators over the extracted calculator face bitmap, responds to clicks/keystrokes with visual key-press feedback and accurate CASIO calculation results, blanks the LCD and halts in `PoweredOff` state on `OFF` (resuming on `ON`), and exits cleanly when the window is closed.

### CUJ 3: Clean Uninstall

*   **Given**: `fx991es` and its extracted assets are installed.
*   **When**: The user runs `./uninstall.sh` (or `./uninstall.sh --purge` to also clear cached downloads).
*   **Then**: The `fx991es` binary, `~/.local/share/fx991es/`, `.desktop` entry, and icon are removed without touching unrelated user files or any Wine prefix.

## Technical Plan (Architecture)

The repository is structured as a three-crate Rust Cargo workspace (`crates/fx991es-core`, `crates/fx991es-extract`, `crates/fx991es-ui`) so runtime GUI builds do not pull `iced-x86`/`msi`/`cab` and extractor builds do not pull `eframe`/`egui`.

```text
+-----------------------------------------------------------------------------+
| Install / Setup Time (no Wine)                                              |
|                                                                             |
|  kishyassin/casio-fx-991es-emulator (pinned commit 88292296...)             |
|    -> install.sh downloads & verifies .exe SHA-256                          |
|    -> fx991es-extract (crates/fx991es-extract):                             |
|         1. Carve embedded MSI (offset 65932, len 14090752, verify SHA-256)  |
|         2. Open Media/File tables via msi::Package + cab::Cabinet streams   |
|         3. Verify EXE (APP_SHA256) & DLL (FXESPLUS_P16_SHA256)              |
|         4. Run iced-x86 runner over 6 ROM-init functions (0x414c20..4785c0) |
|            into zero-filled 192 KB buffer (128 KB ROM 0..0x1ffff) -> rom.bin|
|         5. Parse fxESPLUS_P16.dll .rsrc BMPs + 50-key table (0x10004010)    |
|            and Emulator.exe RT_ICON 9 -> assets.json + ~/.local/share/icons/|
+-----------------------------------------------------------------------------+
                                      |
                                      v  (rom.bin + assets.json + BMPs)
+-----------------------------------------------------------------------------+
| Runtime (fx991es native Linux binary: crates/fx991es-ui + fx991es-core)    |
|                                                                             |
|  +-----------------------------+    KeyEvent {ko,ki,pressed}   +----------+ |
|  | CPU Thread (nxu8 + bus)     |<------------------------------| eframe / | |
|  |  - nX-U8/100 LARGE model    |      (Condvar + Mutex)        | egui UI  | |
|  |  - 192 KB code (128 KB ROM) |                               | Thread   | |
|  |  - Seg 0..8 (0x08000..8ffff)|    LcdFrame / PoweredOff      |          | |
|  |  - SBYCON 0xf009 + 0x8e00   |------------------------------>| Face BMP | |
|  |  - 0xf800..0xf9ff LCD VRAM  |      (dirty repaint signal)   | + Keys   | |
|  +-----------------------------+                               +----------+ |
+-----------------------------------------------------------------------------+
```

### Component 1: Native Asset Extractor (`crates/fx991es-extract`)

*   **MSI & CAB Unpacking:** Opens the carved MSI (`offset 65932`, `length 14090752`, SHA-256 `98c2078cad4e01e17099b353a6a3b204adc2beead904a37b81ca4d1667227fe6`) using `msi::Package`, reads the `Media` (`Cabinet`) and `File` tables (`File.File` -> `File.FileName`), opens the embedded cabinet streams via `msi::Package::open_stream` (cross-checked against `MSCF` locations `0x362800` and `0xd17800`), and decompresses `fx-991ES PLUS C Emulator.exe` (verified against `APP_SHA256`), `fxESPLUS_P16.dll` (verified against `FXESPLUS_P16_SHA256 = 337334de19ab05c374eb73983d72b6cd6f5e54806577b7d8590d5487c2ed41cf`), and `License.rtf` in memory.
*   **ROM Reconstruction via Bounded `iced-x86` Runner:** Maps the PE32 sections of `fx-991ES PLUS C Emulator.exe` into a virtual 32-bit address space and seeds IAT slot `0x4841ec` (`WriteCodeMemory`) with a sentinel address (`0xFFFF_0001`). Executes each of the six ROM-init functions (`0x414c20`, `0x428c10`, `0x43c9b0`, `0x450860`, `0x4649b0`, `0x4785c0`) over a 32 KB virtual stack (accommodating the largest observed `__chkstk` frame `0x5adc` bytes in `0x414c20`) and register state (`Eax..Edi`). Disassembly confirmed these six functions use only `call`, `lea`, `mov`, `pop`, `push`, `ret`, and `xor` instructions. Indirect calls targeting sentinel `0xFFFF_0001` (`call esi` / `call dword ptr [0x4841ec]`) invoke `WriteCodeMemory(addr, len, ptr)` with `__stdcall` cleanup (popping 3 `u32` arguments / 12 bytes, verified at `SimU8.dll!0x10002504`); direct `call 0x4826e0` (`__chkstk`) subtracts `EAX` from `ESP`; direct `call 0x481fe0` (`__security_check_cookie`) is a no-op return. Writes land into a zero-initialized `0x30000`-byte (192 KB) buffer covering `0x00000..0x1ffff` (8,167 calls, ~125 KB non-zero) with remaining bytes `0x00` per `SetCodeMemoryDefaultCode(0)`, verified against `ROM_SHA256`.
*   **Skin, Icon & Layout Extraction:** Parses the PE `.rsrc` tree of `fxESPLUS_P16.dll` (204 resources) to extract `RT_BITMAP` `3000`/`3001` face DIBs and pressed/unpressed key sprites (prepending `BITMAPFILEHEADER` for valid BMPs), reads the 50-entry (`0x32` * 64-byte) key descriptor table from `.data` VA `0x10004010`, records the REA-verified `GetDisplayPosition`, `GetSymbolPosition`, `GetFaceSize`, and `GetFrameCutSize` geometry into `assets.json`, and wraps `RT_ICON 9` (`offset 1029060`, `length 270376`) from `fx-991ES PLUS C Emulator.exe` as `~/.local/share/icons/fx991es.ico`.

### Component 2: nX-U8 CPU Core (`crates/fx991es-core`, `nxu8` module)

*   **Register & Execution State:** Implements the OKI/LAPIS nX-U8/100 architecture matching `SimU8engine.dll` (`CSimU8core`) in **LARGE** memory model (`SetMemoryModel(1)`): `r: [u8; 16]` (8/16/32/64-bit accessors `Rn`/`ERn`/`XRn`/`QRn`), `pc: u16`, `csr: u8`, `sp: u16`, `ea: u16`, `psw: u8` (`C`, `Z`, `S`, `OV`, `MIE`, `HC`, `ELEVEL`), `elr: [u16; 3]`, `epsw: [u8; 3]`, `lcsr: [u8; 3]`, `dsr: u8`, `dsr_active: bool`, standby state (`Running`, `Halt`, `Stop`, `Brk`), and `cycles: u64`. On reset (`SimReset`), loads `SP` from code `0x0000..0x0001`, `PC` from `0x0002..0x0003`, and sets `CSR = 0`.
*   **Instruction Decoder & ALU:** Decodes 16-bit and 32-bit nX-U8 opcodes from the 192 KB code space, implementing LARGE-model `BL`/`RT`/`PUSH LR`/`POP PC` (`CSR`/`LCSR` save/restore), `DSR` data-segment prefix propagation, ALU flags, multiply/divide, BCD/bit operations, `L`/`ST` data transfers, and `BRK`.
*   **Interrupt Controller:** Implements the 13-entry interrupt table configured at `0x413150` across vectors `0x08..0x20` and `IE`/`IRQ` SFRs `0xf010..0xf015`: `WDTINT` (`0x08`, `f010/f014` bit 0), `XI0INT` (`0x0a`, bit 1 — pulsed on key dequeue), `XI1INT` (`0x0c`, bit 2), `XI2INT` (`0x0e`, bit 3), `XI3INT` (`0x10`, bit 4), `TM0INT` (`0x12`, bit 5 — pulsed on key timeout, case 2, case 3, case 4, and timer wait), `L256SINT` (`0x14`, bit 6), `L1024SINT` (`0x16`, bit 7), `L4096SINT` (`0x18`, `f011/f015` bit 0), `L16384SINT` (`0x1a`, bit 1), `SIO0INT` (`0x1c`, bit 2), `I2C0INT` (`0x1e`, bit 3), and `I2C1INT` (`0x20`, bit 4).

### Component 3: Memory Bus & Host Peripheral Bridge (`crates/fx991es-core`, `peripherals` & `assets` modules)

*   **Address Map (`SetDataMemorySize(0x8000, 0x8ffff)`):**
    *   **Code space:** `0x00000..0x2ffff` (`192` KB buffer holding the `128` KB ROM at `0x00000..0x1ffff` and `0x00` above).
    *   **Segmented Data Space (`MemoryBus::read_data_u8(seg: u8, addr: u16)` / `write_data_u8(seg: u8, addr: u16, val: u8)`):** Forms linear data address `((seg as u32) << 16) | (addr as u32)` using `DSR` when `dsr_active` else `0`:
        *   **Segment 0 (`0x0000..0xffff`):** `0x0000..0x7fff` reads the ROM window (`SetRomWindowSize(0, 0x7fff)`); `0x8000..0xffff` maps RAM, `0x8dff..0x8efe` host communication buffer (zeroed at init, containing `0x8e00..0x8e02`), `0xf000..0xf0ff` SFRs (including `0xf008` `STPACP`, `0xf009` `SBYCON`, `0xf010..0xf015` `IRQ`/`IE`, `0xf020..0xf021` wait count, `0xf050` initialized to `0`), and `0xf800..0xf9ff` 512-byte LCD VRAM.
        *   **Segments `1..8` (`0x10000..0x8ffff`):** Mapped per `SimU8.dll!SetDataMemorySize` behavior (verified in Milestone 2).
*   **Host Callback Trigger & Bridge (`HostBridge` trait + `0x413a70`):** Disassembly of `SimU8engine.dll` (`0x100075d0..0x100076bd`) and `SimU8.dll` (`0x10005a5a..0x10005aaa`) established four standby/reason codes (`+0xb9` / `m_Execute` return):
    *   `1` = `HALT` (`SBYCON` `0xf009` bit 0): stores reason and returns; CPU waits for an enabled interrupt (`m_CheckInterrupt`) to clear `HALT` and resume.
    *   `3` = `BRK`, `4` = `m_Execute` non-zero: stores reason and returns (`SimU8.dll` continues running on `0`/`3`/`15`).
    *   `2` = `STOP` (`SBYCON` `0xf009` bit 1, gated by `STPACP` `0xf008`): **only `STOP` invokes the `0x8e00` host bridge** (`on_standby(mode)` returns early for non-`STOP` modes). In `STOP`, the bridge reads `0x8e00` and dispatches five cases (`KeyEvent { ko: u8, ki: u8, pressed: bool }` ignores releases in the CPU thread — `pressed` is for UI key rendering only):
        *   `0x8e00 == 1` (`0x4137a0`): Snapshot `0xf800..0xf9ff` LCD VRAM and trigger UI repaint; wait via `Condvar::wait_timeout` on the key queue for up to `30 x 15` ms if empty. If a key press is dequeued and matches `IsOnKeyCode` (`ko == 0, ki == 0`), invoke `0x413730` reset (clear queue, zero `0x8e01`/`0x8e02` and `0xf800..0xf9ff`, and call `SimReset` — on **any** `ON` press, not only when `PoweredOff`). For any other dequeued key press, write `(ko, ki)` to `0x8e01`/`0x8e02` and pulse `0xf014` bit 1 (`XI0INT`). On timeout, write `(0, 0)` to `0x8e01`/`0x8e02` and pulse `0xf014` bit 5 (`TM0INT`).
        *   `0x8e00 == 2` (`0x413910`): Snapshot `0xf800..0xf9ff` LCD VRAM and trigger UI repaint; pop one entry from the key queue (`0x410ee0`) if non-empty. If it matches `IsAcKeyCode` (`ko == 4, ki == 0x10`), clear the key queue, write `1` to `0x8e00`, and pulse `0xf014` bit 5 (`TM0INT`); otherwise write `0` to `0x8e00`, pulse `0xf014` bit 5, and yield briefly via `Condvar::wait_timeout` on repeated empty polls to avoid spinning a CPU core.
        *   `0x8e00 == 3` (inline): Intentional deviation from CASIO EXE — sets `powered_off = true`, snapshots LCD, and blocks synchronously on the `Condvar` until `(0, 0)` `ON` press triggers `reset_from_on_key()` (or shutdown exits), instead of posting Windows message `0x467`, pulsing `TM0INT`, and returning immediately. Covered by `case_3_powers_off_until_on_key_and_resets`.
        *   `0x8e00 == 4` (`0x4138d0`): Snapshot `0xf800..0xf9ff` LCD VRAM and trigger UI repaint only (no key handling), and pulse `0xf014` bit 5 (`TM0INT`).
        *   Otherwise (`0x4139b0`): Read 16-bit wait count from `0xf020`/`0xf021` (`timer_wait_ms`). Matching `fx-991ES PLUS C Emulator.exe` `0x4139f8..0x413a25`: `count == 0` sleeps `1` ms; `1..=9` (`trunc(count * 0.105) == 0`) calls `std::thread::yield_now()` (`Sleep(0)`); `count >= 10` loops `Condvar::wait_timeout` until the full `deadline` elapses (never truncated early by queued key notifications; exits early only on `Shutdown`), clears `0x8e01`/`0x8e02`, and pulses `0xf014` bit 5 (`TM0INT`).
*   **Design Decisions & Deviations Log:**
    *   **No Code Comments in `crates/`:** Per project working rules, `crates/` contains zero doc-comments or inline comments; invariants and non-obvious hardware/emulator rules are encoded directly in named unit tests and in this design document.
    *   **Fail Loud on `InvalidBrk` and Unhandled `HALT`:** Software `BRK` (`0xffff`) executes vector `0x0004` (`ELEVEL = 2`) per `SimU8engine.dll`. However, `InsnKind::InvalidBrk` (`StopReason::Brk`) and `SBYCON.HLT` (`StopReason::Halt`) with no pending enabled interrupt return explicit `Err(...)` from `Emulator::run_until_stop_callback` rather than continuing (SimU8 reason 3) or deadlocking on a `Condvar` with no background timer (`fx-991ES` ROM scan + `real_rom_boots_to_first_key_wait` confirm all three `0xf008/0xf009` sites in `rom.bin` write `0x02` `STP` and never `HLT`).
    *   **Verified REA Fixes in `fx991es-core::nxu8`:** Against `SimU8engine.dll`, `POP` list (`0xf_mask_8_e`) uses bit `0x02` for `PC/CSR` (`*branched = true`) and bit `0x08` for `LR/LCSR`; `0xa_n_m_a` moves `SP` (`0x1e`, `(m & 1) == 0 => SP = ERm`, `(m & 1) != 0 => ERn = SP`), not `EA` (`0x1f`); and 8-bit ALU ops (`0x10002200` jump table) map `5 => CMPc` (flags only), `6 => ADC`, `7 => CMP` (flags only), `8 => SUB`, `9 => SBC`.

### Component 4: Native Desktop UI (`crates/fx991es-ui`)

*   **Threading & Synchronization:** Runs `Cpu` + `CasioBus` on a dedicated background thread communicating with `eframe`/`egui` via a `Mutex<VecDeque<KeyEvent>>` + `Condvar`, an `Arc<Mutex<LcdSnapshot>>` (512-byte VRAM + `powered_off: bool`), and `egui::Context::request_repaint()` notifications.
*   **Rendering:** Decodes face/key BMPs, exe symbol strips (`RT_BITMAP 134/144` for Small, `135/145` for Large), and the icon DIB (`image` crate -> RGBA window icon for `eframe`) and uploads textures with `egui::TextureOptions::NEAREST` for crisp 1:1 pixels. Draws the calculator face, active pressed-key sprites, CASIO's pre-rendered indicator strip composited from exact exe x-ranges (`0x84038` / `0x84080`), and a `96x31` `NEAREST` LCD matrix texture (`2x` in Small `289x582`, `3x` in Large `405x816`) on CASIO's exact `#D6E3D6` (`214, 227, 214`) LCD background. Supports Small (`289x582`) by default and `--large` (`405x816`) as opt-in.
*   **Input Mapping:** Mouse press/release hit-tests the 50 key rectangles and pushes `KeyEvent { ko, ki, pressed }`. Keyboard shortcuts map digits, operators (`+`, `*`, `(`, `)`, `^`, `/`, `-`), `Enter` (`=`), `Backspace` (`DEL`), `Escape` (`AC`), and arrow keys (replay pad) directly, while binding CASIO `SHIFT` (`F1` / `Tab`) and `ALPHA` (`F2` / `LeftCtrl`) to dedicated keys rather than PC `Shift` so shifted symbols (`+`, `*`, `(`, `)`, `^`) type as single keystrokes. Clicking/pressing `ON` while `PoweredOff` triggers `Cpu::reset()`.

### Component 5: Installer & Packaging (`install.sh`, `uninstall.sh`, `tests/`)

*   Replaces the Wine setup only after Milestones 1–5 pass: `install.sh` requires `cargo` and `curl`, builds `fx991es` and `fx991es-extract`, fetches/SHA-256-verifies the pinned upstream `.exe`, extracts assets into `$FX991_DATA_DIR` (`${FX991_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/fx991es}`) and `$DATA_DIR/icons/fx991es.ico`, displays `License.rtf` unless `--unattended` is passed, installs `fx991es` to `$BIN_DIR/fx991es`, and writes `fx991es.desktop` with `StartupWMClass=fx991es`.

## Alternatives Considered

### Alternative A: Wine Prefix Wrapper (Existing Repo Implementation)

*   **Pros:** Zero CPU or peripheral reimplementation needed; runs CASIO's unmodified Windows binaries under Wine 11.
*   **Cons:** Requires a full Wine installation and isolated 64-bit WoW64 prefix, relies on XWayland/Wine window behavior, and leaves CPU, LCD, and keypad logic unexamined inside Windows binaries.
*   **Reason for Rejection:** Rejected by author: adds an external Wine runtime and XWayland dependency instead of a self-contained native Linux binary derived via REA.

### Alternative B: C++20 + CMake + Qt 6 Native Emulator

*   **Pros:** Matches Omarchy's Qt 6 desktop stack and provides native widgets with low startup latency.
*   **Cons:** Manual bit-field/opcode decoding and raw memory/pointer management across two threads in C++ lack Rust's exhaustive enum pattern-matching and `Send`/`Sync` guarantees, and split testing across CTest and custom shell scripts instead of a unified `cargo test` suite.
*   **Reason for Rejection:** Rejected by author: Rust's algebraic types, exhaustive pattern matching for 16-bit nX-U8 decoding, and Cargo workspace tooling outweigh Qt 6/CMake integration.

### Alternative C: Native PE/Win32 Thunk Loader Over Windows DLLs

*   **Pros:** Reuses `SimU8.dll` and `SimU8engine.dll` machine code directly through a small Win32 ABI shim instead of reimplementing nX-U8 instructions.
*   **Cons:** Locks runtime execution to 32-bit x86 Windows DLLs (non-portable to ARM64 Linux) and requires maintaining fragile Win32/MFC CRT stubs.
*   **Reason for Rejection:** Rejected by author: runtime dependence on x86 Windows PE binaries prevents cross-architecture portability and leaves core hardware behavior opaque.

### Alternative D: `sdl2` or `gtk4-rs` UI Frontends

*   **Pros:** `sdl2` has a smaller Cargo dependency tree; `gtk4-rs` provides native GTK widgets and Wayland integration.
*   **Cons:** Both bind system C development headers (`libsdl2-dev` or `libgtk-4-dev`), causing build failures across distros when dev packages are absent or mismatched; `sdl2` lacks built-in UI widgets for future debug/inspector panes, and `gtk4-rs` has heavy proc-macro compile times.
*   **Reason for Rejection:** Rejected by author: `eframe` / `egui` compiles pure Rust via Cargo without C UI toolkit headers while supporting GPU-scaled textures and optional inspector panes.

### Alternative E: `unicorn-engine` or Static Linear Decoder for ROM Extraction

*   **Pros:** `unicorn-engine` handles arbitrary x86-32 code without writing instruction semantics; a stateless linear pattern matcher avoids building a register/stack state machine.
*   **Cons:** `unicorn-engine` adds a heavy C/CMake build dependency and larger memory footprint; a stateless linear pattern matcher misses register reuse confirmed across the 8,167 `WriteCodeMemory` calls (e.g., `len` passed in `ebx` and register-to-stack stores).
*   **Reason for Rejection:** Rejected by author: the bounded `iced-x86` straight-line runner handles MSVC register reuse accurately with a single pure-Rust crate, faster execution, and a 32 KB virtual stack.

### Alternative F: Keep Legacy Wine Scripts or Require Pre-Installed CASIO Files

*   **Pros:** Preserves a fallback path if a ROM edge case appears, or avoids implementing MSI/CAB unpacking.
*   **Cons:** Doubles maintenance across two incompatible install/uninstall/test pipelines and requires users to extract Windows installers manually or keep Wine installed.
*   **Reason for Rejection:** Rejected by author: a single native pipeline keeps install/uninstall reproducible from the pinned upstream installer while keeping proprietary CASIO files out of git.

--------------------------------------------------------------------------------

## Risks & Mitigations

*   **Risk 1 — Subtle nX-U8 CPU, flag, or SFR divergence:** Missing edge cases in BCD, `HC`/`OV` flags, `LARGE` model `BL`/`RT` stack frames, or unmapped `SimU8.dll` SFRs can cause silent math or UI errors.
    *   *Mitigation:* Build a differential test oracle during Milestones 2–4: use the LAPIS *nX-U8/100 Core Instruction Manual* (plus open-source ES PLUS references like CasioEmu for opcode table cross-checking only, no copied code) alongside one-off golden PC/register/VRAM traces captured from the existing Wine installation (`SimU8.dll` / `SimU8engine.dll`) stored outside git. Assert exact match of the boot LCD frame and `1 + 2 =` -> `3` frame before starting the GUI.
*   **Risk 2 — Unknown activation or license check inside ROM vs host EXE:** Prior REA analysis noted `Crypt*` and `SerialNo` registry reads in `fx-991ES PLUS C Emulator.exe`, not in the ROM. If any activation gate existed in ROM, native execution could halt on startup.
    *   *Mitigation:* Verify via REA in Milestone 2 that `fx-991ES PLUS C Emulator.exe` handles activation solely before `0x413600` (`SimStart`) and confirm headless ROM boot reaches `0x8e00 == 1` (`LCD` ready) without activation prompts.
*   **Risk 3 — Bypassing MSI license presentation:** Native CAB unpacking does not launch CASIO's MSI wizard.
    *   *Mitigation:* Extract `License.rtf` from the MSI and present its text (or summary prompt) during interactive `./install.sh`, skipping only when `--unattended` is passed.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Supply-Chain & Checksum Integrity:** Every downloaded `.exe`, carved `.msi`, unpacked `fx-991ES PLUS C Emulator.exe` (`APP_SHA256`), unpacked `fxESPLUS_P16.dll` (`FXESPLUS_P16_SHA256`), and extracted 192 KB `rom.bin` (`ROM_SHA256 = db2914945be2fac68bf20535edd1ce7b4e24ad1bed1117dc76a182f6f879cffb`) is verified by SHA-256 before use. Also verify `IsOnKeyCode(0, 0)` and `IsAcKeyCode(4, 0x10)` match `assets.json` (`[ON]` and `[AC]` key entries).
*   **Legal & Repository Hygiene:** `.gitignore` and unit checks enforce that no CASIO binaries, ROMs, bitmaps, golden traces, or fonts are committed to the repository.
*   **Runtime Performance & Responsiveness:** CPU execution and `Condvar`/monotonic timer waits run off the UI thread so window input, resize, and repaint stay responsive without busy-spinning CPU cores when idle.

--------------------------------------------------------------------------------

### Additional Resources

*   Upstream Windows installer source: [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator) (commit `88292296b70f4dc5eaefbd6b686b5e7e2e9ed9cc`)
*   Existing constants and carve helpers: [lib/common.sh](../../lib/common.sh)

--------------------------------------------------------------------------------

## Detailed Implementation Plan

Implementation proceeds across six sequential milestones, keeping existing Wine scripts working until Milestone 6 passes end-to-end verification.

### Milestones

1.  **Milestone 1 — Native Extractor (`crates/fx991es-extract`):** Unpack MSI/CABs natively, decode the 128 KB ROM into zero-filled 192 KB `rom.bin`, extract skin BMPs + `assets.json` + `.ico`, and pin `FXESPLUS_P16_SHA256` and `ROM_SHA256`. Gate: `cargo test -p fx991es-extract` + verified `rom.bin` and `assets.json` output.
2.  **Milestone 2 — Headless nX-U8 Core & Bus (`crates/fx991es-core`):** Complete REA mapping of `SimU8.dll` SFRs/segments/vectors and implement `Cpu` (`LARGE` model) + `CasioBus`. Gate: `cargo test -p fx991es-core` unit tests + headless boot of `rom.bin` reaching the first `0x8e00 == 1` callback.
3.  **Milestone 3 — LCD Framebuffer Decode (`crates/fx991es-core`):** Map `0xf800..0xf9ff` dots and status indicators via REA (`lcd_unit.rs` covers synthetic bit-layout + indicator positions; `emu_smoke::one_plus_two_equals_three_on_real_rom` in Milestone 4 replaces a separate Wine golden-frame dump because an incorrect row stride, bit order, or indicator bit offset cannot render the pixel-exact ROM `3` glyph alongside `D`/`Math`/`▲`). Gate: deterministic `LcdFrame` unit tests + real-ROM `emu_smoke` pixel-exact verification.
4.  **Milestone 4 — Key Matrix & `emu_smoke` (`crates/fx991es-core`):** Inject `(KO, KI)` key events for `1 + 2 =` headless and verify the LCD displays `3`. Gate: `cargo test -p fx991es-core --test emu_smoke -- --ignored`.
5.  **Milestone 5 — Native `eframe`/`egui` UI (`crates/fx991es-ui`):** Wire GPU textures, pixel-scaled LCD, mouse hit-testing, keyboard mapping, and `PoweredOff`/`ON` lifecycle. Gate: unit tests (`ui_unit.rs`) + `FX991_DATA_DIR=… bash tests/gui_xvfb.sh`. That script runs the release binary on a private `xvfb-run` display that never appears on the user's screen, types `1 + 2 Enter`, and then clicks `1` and `=`. It checks that the window stays alive, that the result area gets ink, that the input line changes after the clicks, and that no CPU error is logged. It prints `SKIPPED` when `xvfb-run`, `xdotool` or `magick` is missing. Decisions recorded in Milestone 5:
    *   **Mouse input comes from the event stream, not the polled button state.** `pointer_key_events` replays every `PointerButton` event in the frame in order. A touchpad tap delivers press and release in the same frame, and polling `is_pointer_button_down_on()` dropped those taps. Covered by `tap_with_press_and_release_in_one_frame_sends_both`.
    *   **The `▲`/`▼` indicators and text annunciators come directly from CASIO's exe bitmaps.** Previously `ui.rs` drew `D`/`Math`/`SHIFT`/`ALPHA` with `egui::FontId::proportional` and `▲`/`▼` as vector triangles (after `□` missing-glyph bugs). Extracting `RT_BITMAP 134/144` (Small `206x8`) and `135/145` (Large `288x12`) plus the exact 18 x-end offsets from `fx-991ES PLUS C Emulator.exe` (file offsets `0x84038` and `0x84080`; RVAs `0x84c38` and `0x84c80`) renders the original boxed `[S]`, `[A]`, `[D]`, `[R]`, `[G]`, `Math`, `▼`, `▲`, `Disp` strips pixel-for-pixel.
    *   **Crisp `NEAREST` integer-scaled rendering without subpixel gaps.** Previously `TextureOptions::LINEAR`, half-pixel centering in `compute_fit_rect`, `FontId::proportional` indicators, a dark `(195, 207, 184)` background rectangle, and `gap = (0.15 * scale).min(0.4)` dot quads smeared the face and broke horizontal fraction lines when scaled. Replaced the 2,976 dot quads with one cached `96x31` `ColorImage` uploaded with `TextureOptions::NEAREST` over `#D6E3D6` (`214, 227, 214`, matching `3000`/`3001`/`132`/`144`/`145`), switched face/key/indicator textures to `NEAREST`, and rounded `compute_fit_rect` origins to integer pixels.
    *   **Typed keys flash their pressed sprite for `KEY_FLASH` (120 ms).** Keys typed as text (digits, `+ - * / ( ) ^ .`, letters) arrive as one `Text` event with no key-up, so press and release used to land in the same frame and the pressed sprite never showed. `Enter`, `Backspace`, `Escape`, the arrows and the F-keys use real key-down/up events and stay held while the key is down. Physical-key mapping can't replace the flash, because `+` arrives as Shift plus `=` and would highlight the wrong button. Covered by `typed_key_flashes_pressed_then_clears`.
    *   **The CPU thread reports its exit reason.** Any `run_until_stop_callback` error other than shutdown is printed to stderr as `fx991es: CPU stopped: …`, instead of freezing the LCD with no message. `gui_xvfb.sh` fails if that line appears.
    *   **Keyboard matrix codes stay hard-coded in `ui.rs`.** They were checked against every `assets.json` key entry from the pinned installer, and the table is fixed by `FXESPLUS_P16_SHA256`.
    *   **Fixed non-resizable floating window defaulting to Small (`289x582`) with `--large` (`405x816`).** In `fxESPLUS_P16.dll!0x10001030` (`GetFaceSize`), bitmap `3000` is `289x582` (Small, `display_pos` `(48, 104, 192, 62)` = `2x`, `symbol_pos` `(41, 96, 206, 8)`) and `3001` is `405x816` (Large, `display_pos` `(58, 144, 288, 93)` = `3x`, `symbol_pos` `(58, 132, 288, 12)`). Both variants are extracted into `assets.json` (`SkinAssets` under `small`/`large`), with Small `289x582` as the default and `--large` opt-in so users get the compact native window at `1:1` without external X11/Wayland fractional scaling hacks. `build_viewport` sets `resizable = false`, `maximize_button = false`, `inner_size == min_inner_size == max_inner_size == fixed_window_size(skin)`, and `NativeOptions::persist_window = false`. Verified on Xvfb (`gui_xvfb.sh` asserts `289x582`); if Hyprland still tiles despite matching Wayland `xdg_toplevel` min/max sizes, the fallback is a user window rule (`float` for class `fx991es`).
6.  **Milestone 6 — Replace Wine Scripts & Docs:** Update `install.sh`, `uninstall.sh`, `lib/common.sh`, `tests/`, and `README.md`, and delete `bin/fx991es`. Gate: `bash tests/unit.sh` and `bash tests/integration.sh` pass cleanly.
7.  **Milestone 7 — Self-Bootstrapping AppImage & GitHub Release Workflow (`packaging/`, `.github/workflows/`):**
    *   **No proprietary CASIO payloads in the AppImage or repo.** `packaging/build-appimage.sh` bundles only `fx991es`, `fx991es-extract`, `lib/common.sh`, `packaging/AppRun`, `.desktop`, and an original MIT-licensed calculator icon (`packaging/fx991es.svg`, instead of CASIO's `.ico`).
    *   **First-run local extraction (`packaging/AppRun`):** On first launch when `$FX991_DATA_DIR/rom.bin` (`ROM_SHA256`) or `"small"` `assets.json` is absent, `AppRun` fetches/verifies the pinned Ver. 4.00 installer, extracts into a staging dir via `fx991es-extract`, prompts for CASIO `License.rtf` acceptance (TTY or `zenity`/`kdialog`/`xmessage`, or `--unattended`/`FX991_UNATTENDED=1`), and then `exec`s `fx991es`. Subsequent runs launch offline immediately.
    *   **CI & Releases (`.github/workflows/ci-release.yml`):** Runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `tests/unit.sh`, builds `dist/fx991es-x86_64.AppImage` via pinned `appimagetool 1.9.1`, smoke-tests `--help`, and publishes GitHub Releases on `v*` tags. Gate: `bash tests/unit.sh` + `bash tests/appimage.sh`.

### Target Files to Create / Modify / Delete

#### 1. `Cargo.toml` (Create)
*   **Type / Scope:** Workspace root manifest (`members = ["crates/fx991es-core", "crates/fx991es-extract", "crates/fx991es-ui"]`).
*   **Rationale / Proposed Changes:** Isolates extractor dependencies (`iced-x86`, `msi`, `cab`, `sha2`) from runtime UI dependencies (`eframe`, `egui`, `image`).

#### 2. `crates/fx991es-core/Cargo.toml` & `crates/fx991es-core/src/lib.rs` (Create)
*   **Type / Scope:** Core emulation library (`serde`, `serde_json`, `sha2`).
*   **Rationale / Proposed Changes:** Exports `assets`, `nxu8`, and `peripherals` modules with zero UI or x86-disassembly dependencies.

#### 3. `crates/fx991es-core/src/assets.rs` (Create)
*   **Type / Scope:** Data schema and disk loader for extracted assets.
*   **Rationale / Proposed Changes:** Defines `AssetsManifest` (`rom_sha256`, `face_width`, `face_height`, `lcd_rect: Rect`, `display_pos`, `symbols: Vec<SymbolEntry>`, `keys: Vec<KeyEntry>` with resource IDs, `Rect`, and `(ko, ki)`), `load_manifest(dir: &Path)`, and `resolve_data_dir()` honoring `FX991_DATA_DIR` or `${XDG_DATA_HOME:-$HOME/.local/share}/fx991es`.

#### 4. `crates/fx991es-core/src/nxu8/mod.rs` (Create)
*   **Type / Scope:** nX-U8/100 LARGE-model CPU state and `MemoryBus` trait.
*   **Rationale / Proposed Changes:** Defines `Cpu` (`r: [u8; 16]`, `pc: u16`, `csr: u8`, `sp: u16`, `ea: u16`, `psw: u8`, `elr: [u16; 3]`, `epsw: [u8; 3]`, `lcsr: [u8; 3]`, `dsr: u8`, `dsr_active: bool`, `standby: StandbyMode`, `cycles: u64`) and `MemoryBus` (`read_code_u16(addr: u32)`, `read_data_u8(seg: u8, addr: u16)`, `write_data_u8(seg: u8, addr: u16, val: u8)`, `on_standby(mode: StandbyMode)`).

#### 5. `crates/fx991es-core/src/nxu8/decode.rs` (Create)
*   **Type / Scope:** nX-U8/100 instruction decoder and execution step (`Cpu::step`).
*   **Rationale / Proposed Changes:** Implements 16/32-bit instruction decoding, LARGE-model `BL`/`RT`/`PUSH LR`/`POP PC` (`CSR`/`LCSR`), `DSR` prefix handling, ALU/shift/mul/div/BCD flags, memory transfers, branches, and `BRK`/`SWI`.

#### 6. `crates/fx991es-core/src/nxu8/interrupts.rs` (Create)
*   **Type / Scope:** Interrupt priority and vector dispatch.
*   **Rationale / Proposed Changes:** Implements the 13 sources from `0x413150` (`WDTINT`, `XI0INT..XI3INT`, `TM0INT`, `L256SINT..L16384SINT`, `SIO0INT`, `I2C0INT..I2C1INT`) across vectors `0x08..0x20` and `0xf010..0xf015` `IE`/`IRQ` registers.

#### 7. `crates/fx991es-core/src/peripherals/mod.rs` (Create)
*   **Type / Scope:** Memory map, SFRs, and `HostBridge` trait implementing `0x413a70`.
*   **Rationale / Proposed Changes:** Implements `CasioBus` (`0x30000`-byte code space with `128` KB ROM `0x00000..0x1ffff`, `0x0000..0x7fff` ROM window, `0x08000..0x8ffff` segmented data space, `0x8dff..0x8efe` host buffer, `0xf008`/`0xf009` `STPACP`/`SBYCON`, `0xf010..0xf021`, `0xf050`, `0xf800..0xf9ff` VRAM) and `HostBridge` callbacks (`on_lcd_key_wait`, `on_ac_poll`, `on_power_off`, `on_lcd_refresh`, `on_timer_wait`, `on_on_reset`) plus `KeyEvent { ko: u8, ki: u8, pressed: bool }` (CPU ignores releases), `Condvar::wait_timeout` key polling (`30 x 15` ms -> `(0, 0)` on timeout), `0x8e00 == 2` backoff, `max(1, round(count * 0.105))` ms wait, and `0xf014` bit 1 (`XI0INT`) / bit 5 (`TM0INT`) pulses.

#### 8. `crates/fx991es-core/src/peripherals/lcd.rs` (Create)
*   **Type / Scope:** 512-byte LCD VRAM decoder.
*   **Rationale / Proposed Changes:** Decodes `0xf800..0xf9ff` into `LcdFrame` (`pixels: [[bool; 96]; 31]` plus the 18 named status indicators).

#### 9. `crates/fx991es-extract/Cargo.toml` & `src/lib.rs` / `src/main.rs` (Create)
*   **Type / Scope:** Pure-Rust asset extractor crate and `fx991es-extract` binary (`msi`, `cab`, `iced-x86`, `sha2`, `serde_json`, `fx991es-core`).
*   **Rationale / Proposed Changes:** Provides `msi_cab.rs` (opens MSI `Media`/`File` tables via `msi::Package::open_stream` and `cab::Cabinet`, verifies `APP_SHA256` and `FXESPLUS_P16_SHA256`, extracts `License.rtf`), `pe_rom.rs` (maps PE32 sections, seeds IAT slot `0x4841ec` sentinel `0xFFFF_0001`, executes `0x414c20..0x4785c0` over a 32 KB virtual stack handling `__stdcall` `WriteCodeMemory`, `__chkstk`, `__security_check_cookie`, and the 7-mnemonic subset into a zero-filled 192 KB `rom.bin` verified against `ROM_SHA256`), `pe_skin.rs` (extracts `.rsrc` BMPs, 50-key table at `0x10004010`, and geometry into `assets.json`), and `mod.rs` (writes `rom.bin`, BMPs, `assets.json`, `License.rtf`, and wraps `RT_ICON 9` into `fx991es.ico`).

#### 10. `crates/fx991es-ui/Cargo.toml`, `src/ui.rs`, & `src/main.rs` (Create)
*   **Type / Scope:** Native `fx991es` GUI binary (`eframe`, `egui`, `image`, `fx991es-core`).
*   **Rationale / Proposed Changes:** Decodes face/key BMPs and icon DIB to RGBA via `image`, runs the CPU/bus thread (`PoweredOff` state blanks LCD until `ON` resets `Cpu`), renders the skin, pressed keys, and 96x31 LCD + indicators, and maps pointer clicks and keyboard shortcuts (separating `F1`/`Tab` `SHIFT` and `F2`/`LeftCtrl` `ALPHA` from PC `Shift`).

#### 11. `.gitignore` (Modify)
*   **Type / Scope:** Git exclusion rules.
*   **Rationale / Proposed Changes:** Retain existing proprietary payload exclusions and add `/target/`, `*.bin`, `*.bmp`, `*.png`, `*.ico`, `assets.json`, and `traces/` so no CASIO payloads or golden traces enter git.

#### 12. `crates/fx991es-core/tests/emu_smoke.rs` (Create)
*   **Type / Scope:** Headless Rust integration test (`#[ignore]` by default, run explicitly with `-- --ignored`).
*   **Rationale / Proposed Changes:** Requires `FX991_DATA_DIR` (fails explicitly if missing when invoked with `--ignored`), boots `rom.bin` headless to the first `0x8e00 == 1` frame, injects `1`, `+`, `2`, `=` matrix codes, and asserts the decoded LCD framebuffer shows `3`.

#### 13. `bin/fx991es` (Delete)
*   **Type / Scope:** Legacy Wine shell launcher.
*   **Rationale / Proposed Changes:** Replaced by the compiled `fx991es` Rust binary at Milestone 6.

#### 14. `lib/common.sh` (Modify)
*   **Type / Scope:** Shared installer/uninstaller shell constants and helpers.
*   **Rationale / Proposed Changes:** Replace `FX991_PREFIX`, `APP_EXE`, and `make_ico` with `FX991_DATA_DIR=${FX991_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/fx991es}`, `FXESPLUS_P16_SHA256`, and `ROM_SHA256`, retaining `UPSTREAM_COMMIT`, `UPSTREAM_URL`, `INSTALLER_SHA256`, `INSTALLER_SIZE`, `MSI_OFFSET`, `MSI_LENGTH`, `MSI_SHA256`, `carve`, `sha256_ok`, and `fetch_installer`.

#### 15. `install.sh` (Modify)
*   **Type / Scope:** Native installer script.
*   **Rationale / Proposed Changes:** Require `cargo` and `curl` instead of `wine`, keep `--unattended` flag (displaying extracted `License.rtf` when interactive), build release binaries, run `fx991es-extract`, install `fx991es` to `$BIN_DIR/fx991es`, and write `fx991es.desktop` with `StartupWMClass=fx991es`.

#### 16. `uninstall.sh` (Modify)
*   **Type / Scope:** Native uninstaller script.
*   **Rationale / Proposed Changes:** Verify `FX991_DATA_DIR` is non-root/non-`$HOME`/non-`$DATA_DIR` and contains verified `rom.bin` (`ROM_SHA256`) + `assets.json` before removing it; also migrate-remove any legacy Wine prefix (`FX991_PREFIX`, default `$DATA_DIR/wineprefixes/casio-fx991esplusc`) using the legacy safety guards (refuse `~/.wine`, require legacy CASIO `.exe`, invoke `wineserver -k` only if installed); remove `$BIN_DIR/fx991es`, `.desktop`, and `.ico` (plus `$CACHE_DIR` on `--purge`).

#### 17. `tests/unit.sh` & `tests/integration.sh` (Modify)
*   **Type / Scope:** Shell test suites.
*   **Rationale / Proposed Changes:** `tests/unit.sh` tests `carve`/`sha256_ok`/`FX991_DATA_DIR` helpers and runs `cargo test --workspace --lib`. `tests/integration.sh` installs into a temp `FX991_DATA_DIR`/`FX991_BIN_DIR`/`XDG_DATA_HOME`, asserts `rom.bin` (`ROM_SHA256`), `assets.json`, `fx991es`, `.desktop`, and `.ico`, runs `cargo test --test emu_smoke -- --ignored`, tests GUI window appearance (`hyprctl`/`xdotool`) and stops the process cleanly by recorded PID (`kill "$pid"`), and verifies `./uninstall.sh`.

#### 18. `README.md` (Modify)
*   **Type / Scope:** Project documentation.
*   **Rationale / Proposed Changes:** Document the native Rust architecture derived via REA, attribution to [kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator), native build requirements (`rustc`/`cargo`, `curl`), install/run/uninstall/test instructions, and the proprietary CASIO licensing notice.

### Verification Plan

*   **Compilation / Build:** `cargo build --workspace --release` passes with zero errors.
*   **Static Analysis & Linting:** `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.
*   **Unit Tests:** `cargo test --workspace --lib` and `bash tests/unit.sh` pass (covering nX-U8 LARGE-model opcodes/flags/DSR/interrupts against the spec and Wine differential traces, `CasioBus` SFRs/`0x8e00` handshake, LCD VRAM decode, MSI/CAB stream reading, and `iced-x86` ROM reconstruction).
*   **E2E / Integration:** `cargo test -p fx991es-core --test emu_smoke -- --ignored` verifies headless ROM boot and `1 + 2 =` -> `3` LCD output; `bash tests/integration.sh` verifies native install, GUI launch, and clean uninstall in an isolated temp root.

--------------------------------------------------------------------------------

*Drafted with EGM*
