# fx-991ES PLUS C Emulator on Linux

Scripts that install CASIO's fx-991ES PLUS C Emulator Ver. 4.00, a Windows app, on Linux using Wine.

This repo holds no CASIO files. `install.sh` downloads the installer from
[kishyassin/casio-fx-991es-emulator](https://github.com/kishyassin/casio-fx-991es-emulator)
at a pinned commit and checks its SHA-256 before using it.

## Requirements

- Wine (tested with Wine 11.17 on Arch Linux / Hyprland)
  - Arch: `sudo pacman -S wine`
  - Debian/Ubuntu: `sudo apt install wine`
- `curl` and coreutils

## Install

```bash
git clone https://github.com/Rockeyxx/fx-911es-plus
cd fx-911es-plus
./install.sh
```

The CASIO setup wizard opens so you can read and accept the licence.
`./install.sh --unattended` skips the wizard. If you already have the
installer, pass its path: `./install.sh "fx-991ES PLUS C Emulator Ver.4.00.exe"`.

## Run

```bash
fx991es
```

You can also start it from your app launcher, where it's listed as "fx-991ES PLUS C Emulator".

## Uninstall

```bash
./uninstall.sh          # keeps the cached installer
./uninstall.sh --purge  # deletes it too
```

## Where things go

| What | Path |
|---|---|
| Wine prefix (only this app) | `~/.local/share/wineprefixes/casio-fx991esplusc` |
| Launcher | `~/.local/bin/fx991es` |
| Menu entry and icon | `~/.local/share/applications/fx991es.desktop`, `~/.local/share/icons/fx991es.ico` |
| Downloaded installer | `~/.cache/fx991esplusc/` |

Set `FX991_PREFIX` to use a different prefix. Your default `~/.wine` is never touched.

## How it works

Analysis with [REA](https://github.com/morluto/rea) showed that the upstream `.exe`
is a 42 KB wrapper stub with CASIO's real installer, an InstallShield MSI, stored
inside it as a resource. `install.sh` therefore never runs the stub:

1. Download the `.exe` and check its SHA-256.
2. Cut out the MSI (bytes 65932 to 65932 + 14090752) and check its SHA-256 too.
3. Create a fresh Wine prefix with Mono and Gecko turned off (the emulator is a
   native MFC/C++ app and needs neither), then run `wine msiexec` on the MSI.
4. Install a launcher, a `.desktop` entry, and the app's own 256 px icon,
   copied out of the installed `.exe`.

The MSI already ships what the emulator needs: the MFC/MSVC 2010 runtimes, the
two calculator fonts and its registry keys. No winetricks packages are required.

In testing, the emulator went straight to the calculator with no activation prompt.

## Tests

```bash
bash tests/unit.sh         # fast, no Wine
bash tests/integration.sh  # install, launch (needs a desktop session), uninstall
```

The integration tests use a throwaway prefix and leave your real install alone.

## Licence note

The emulator is proprietary CASIO software, sold as a "Single License" product.
This repo doesn't contain or redistribute any of it; the files come from the
third-party upstream repo when you run the installer. Make sure you're entitled
to use it.
