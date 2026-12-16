# RustyFences

Windows x64 desktop fences with hover expansion, folder gates, animated ChainLinks, monitor gauges and tabbed layouts.
 
## Experimental emulator setup

Open Settings → Experimental from an ordinary fence. Check the systems you use. Choose Link folder to open a directory or Link EXE to run a program. Either counts as linked. Both are optional. Save lists missing links and keeps their badges visible. Click an unlinked badge to open its settings page. Click a badge in settings to change the image. Scroll or use the arrows for additional systems. Save & create Daisy Chain places a launcher near the center of the screen. To edit it, open Experimental from that launcher. No emulator or games are bundled. Windows Script Host creates local shortcuts under %APPDATA%\\RustyFences\\Emulators.

The right-click menu shows Icon size (32–128 px), Icon spacing (−40 to 100 px) and Folder distance (−96 to 320 px) when Daisy Chain is enabled. Negative values tighten the layout within the available space. Full circles keep equal angular spacing. Near the edge, shortcuts form an arc. Scroll to reach overflow.

The original twelve console badges are by Pooterman. Generated additions cover PS3, PS4, Wii, Wii U, Nintendo 3DS, GameCube, Switch, Xbox and Xbox 360.

## Updates

**Current version 0.28.0** · [Download the Windows installer](https://github.com/N3rdmade/RustyFences/raw/refs/heads/main/downloads/RustyFences-Setup.exe) · [SHA-256](latest.json)

Exit RustyFences before running Setup. Existing layouts stay in your Windows profile. The installer is unsigned.

Open **Settings → About & updates** or **Tools and layouts → Check for updates**. For this private repository, use GitHub CLI with an account that can read the repository. The page offers sign-in and a browser download option. Verify the version and checksum before running a manual download.

## RustyFiles

Folder navigation and file selection use RustyFiles directly. If needed, set the full path to rustyfiles.exe in About & updates. The picker uses the RustyFiles 1.2.2 named-pipe protocol. There is no fallback to Explorer.

## Build

Use Rust stable on Windows x64 and NSIS 3. Run these commands from the repository root in PowerShell with makensis on PATH.

```powershell
cargo test --locked
cargo build --locked --release
Copy-Item target/release/RustyFences.exe .
makensis setup.nsi
```

For a new version update Cargo.toml, Cargo.lock, the displayed version, setup.nsi and the documentation. Replace downloads/RustyFences-Setup.exe and latest.json together in one commit. Use Get-FileHash with SHA256 on the installer. The updater checks the version against the compiled Cargo version and validates the downloaded file against the manifest. Keep write access restricted.

See [usage notes](README.txt) for controls and [test checklist](CHECKLIST.md) for desktop checks.
