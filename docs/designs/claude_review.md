# Review: Native Linux CASIO fx-991ES PLUS C Emulator

*   **Reviewed doc:** [native-fx991es-emulator.md](native-fx991es-emulator.md) (Status: Proposed, revised 2026-12-03)
*   **Reviewer:** Claude (Opus 5.5)
*   **Date:** 2026-12-03 (round 2)
*   **Verdict:** **Approved to start Milestone 1 (extractor).** All round-1 findings are resolved. Round 2 found four errors in the host-bridge contract (R1–R4). They don't affect the extractor, but fix them in the doc before Milestone 2 starts, because the core, the bus and `emu_smoke` are built against that contract.

--------------------------------------------------------------------------------

## Round 1 resolution

| # | Finding | Status |
|---|---|---|
| F1 | ROM is 128 KB in a 192 KB code space, `0x00` fill | Resolved |
| F2 | Hook IAT sentinel, not `call 0x4841ec` | Resolved. `ret 0xc` at `SimU8.dll!0x10002504` checked: it lies inside `WriteCodeMemory` (RVA `0x2440`). |
| F3 | `SetMemoryModel(1)`, ROM window, init writes, reset vectors | Resolved |
| F4 | Callback trigger | Resolved. Checked: `SimU8.dll` calls `m_Execute` (`0x10005a5a`), reads core `+0xb9`, uses reason `4` when `m_Execute` returns non-zero, and calls the callback with `(reason, user)`. The engine compares `0xf009` at `0x100075d0` and sets `+0xb9`. But see R2. |
| F5 | Correctness oracle | Resolved (Risk 1) |
| F6 | Milestones | Resolved. Wine scripts stay until Milestone 6. |
| F7 | Pin DLL/ROM hashes | Resolved. `FXESPLUS_P16_SHA256 = 337334de…41cf` checked against the installed DLL. `ROM_SHA256` is deferred to Milestone 1, which is fine. |
| F8 | MSI tables instead of raw offsets | Resolved |
| F9 | Timing | Resolved. See R5 for a note on matching the original's timing. |
| F10 | Visible test skips | Resolved (`#[ignore]` + explicit failure) |
| F11 | Small inconsistencies | Resolved |

--------------------------------------------------------------------------------

## Round 2 findings

These come from disassembling the callback `0x413a70` and its helpers in `fx-991ES PLUS C Emulator.exe`, and the `fxESPLUS_P16.dll` exports.

### R1 [Must fix before M2]: Key delivery pulses `0xf014` bit 1, not bit 5
The `0x8e00 == 1` handler (`0x4137a0`) calls `WriteBitDataMemory(0xf014, bit, 1)` with a bit that depends on the outcome:

*   **Key dequeued:** `edi = 1` (`0x4138a9`), so **bit 1** is pulsed.
*   **Timeout** (30 × `Sleep(15)`): `[ebp-0xc] = 5`, so bit 5 is pulsed and `(0, 0)` is written.

The doc says bit 5 in every case (Components 2–3, file entry 7). If the core pulses bit 5 when a key arrives, the ROM will probably treat every keypress as a timeout. Fix the doc, and have interrupts.rs map **both** IRQ bits (1 and 5 of `0xf014`) to their vectors.

### R2 [Must fix before M2]: Only STOP runs the `0x8e00` bridge
The callback switches on the **reason code** first. It reads `0x8e00` only when the reason is 2:

| Reason (`+0xb9` / `m_Execute`) | Host action |
|---|---|
| 1 = HALT (`SBYCON` bit 0) | stores reason in `[obj+0x1c]`, returns |
| 2 = STOP (`SBYCON` bit 1, `STPACP`-gated) | reads `0x8e00` and dispatches (R3) |
| 3 = BRK | stores reason, returns |
| 4 = `m_Execute` non-zero | stores reason, returns |

The doc says HALT, STOP and BRK all "invoke the host callback" and implies all three reach the bridge. Change the doc to say that the bridge runs only on STOP. Also define what the native core does after HALT, BRK and reason 4: how execution resumes, and what the host run loop does with `[obj+0x1c]`. That run loop wasn't checked here; it's an REA task for Milestone 2. `on_standby(mode)` in `MemoryBus` should carry the mode so the bus can return early for non-STOP modes.

### R3 [Must fix before M2]: `0x8e00` has five cases, not four
| `0x8e00` | Handler | Behaviour |
|---|---|---|
| 1 | `0x4137a0` | VRAM snapshot + repaint, key wait (R1, R4) |
| 2 | `0x413910` | VRAM snapshot + repaint, peek queue, write `IsAcKeyCode(ko, ki)` (0/1) to `0x8e00`, pulse bit 5 (R4) |
| 3 | inline | `SendMessage(hwnd, 0x467)` (power-off), pulse bit 5 |
| **4** | `0x4138d0` | **missing from doc:** VRAM snapshot + repaint only (no key handling), pulse bit 5, clear `[obj+0x1c]` |
| other | `0x4139b0` | timer wait (as documented), clear `0x8e01`/`0x8e02`, pulse bit 5 |

Add case 4 (`on_lcd_refresh`) to `HostBridge`. Note that cases 1, 2 and 4 all repaint. Without case 4, display updates that don't wait for a key would never reach the UI.

### R4 [Must fix before M2]: The host, not the ROM, handles ON and AC
`fxESPLUS_P16.dll` exports two functions the doc doesn't mention: `IsOnKeyCode` (ordinal 11, true for `(ko, ki) = (0, 0)`) and `IsAcKeyCode` (ordinal 12, true for `(4, 0x10)`).

*   **ON:** In case 1, if the dequeued key passes `IsOnKeyCode`, the host goes to `0x413730`. That clears the key queue, `0x8e01`/`0x8e02` and the VRAM copy, then calls **`SimReset`**. The ROM never sees ON. This happens on **any** ON press, not only while `PoweredOff` as Component 4 says. Note also that `(0, 0)` is both the ON code and the "no key / timeout" value, so the native queue must handle ON before it writes `(0, 0)`.
*   **AC:** Case 2 isn't a generic "key available?" peek. It reports whether the pending key is **AC**, which is presumably how the ROM aborts long calculations. Document what the handler does with the queue entry (peek or pop, via `0x410ee0`) during Milestone 2.

Record both key codes in `assets.json`, or as constants checked against the DLL during extraction.

### R5 [Minor]: Timer wait differs from the original
*Corrected after round 2; the first version of this finding said "minimum 1 ms", which was wrong.* `0x4139b0` computes `count × 0.105` and truncates it (FPU control word `| 0xc00`, at `0x413a09..0x413a1b`). It calls `Sleep(1)` **only when `count == 0`** (`0x413a03..0x413a07`). Otherwise it calls `Sleep(trunc(count × 0.105))`, which is `Sleep(0)`, a yield with no real wait, for counts 1–9. The current code's `.floor().max(1)` turns those yields into 1 ms sleeps. Pick a target, original-feel or exact wall-clock time, and record the choice in the doc. Golden traces won't catch the difference, because they don't record timing.

### R6 [Minor]: Release events never reach the ROM
The original key queue holds only `(ko, ki)` pairs. The ROM bridge never receives releases. Keeping `pressed` in `KeyEvent` is fine for UI feedback, but say that the CPU thread ignores release events. Otherwise someone will try to deliver them.

### R7 [Nit]: Cargo invocations in a virtual workspace
`cargo test --test emu_smoke -- --ignored` (Milestone 4, `tests/integration.sh`, Verification Plan) runs from the virtual workspace root. Use `cargo test -p fx991es-core --test emu_smoke -- --ignored` so the command is unambiguous.

--------------------------------------------------------------------------------

## Not checked
How the host run loop consumes `[obj+0x1c]`, the internals of the case-2 queue helper `0x410ee0`, the window's handling of message `0x467`, nX-U8 instruction semantics, the key table at `0x10004010` and the geometry exports, the LCD bit layout, and the `0x413150` vector table. All of these are already listed as Milestone 2–3 REA tasks in the doc.
