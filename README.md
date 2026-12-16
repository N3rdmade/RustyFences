# RustyFences

Windows x64 desktop fences with hover expansion, folder gates, animated ChainLinks, monitor gauges and tabbed layouts.

## Updates

**Current version 0.24.0** · [Download the Windows installer](https://github.com/N3rdmade/RustyFences/raw/refs/heads/main/downloads/RustyFences-Setup.exe) · [SHA-256](latest.json)

Exit RustyFences before running Setup. Existing layouts stay in your Windows profile. The installer is unsigned.

Right-click a fence and choose **Tools and layouts → Check for updates**. With GitHub CLI installed at its default Windows location and signed into an account with repository access, RustyFences compares versions and offers to download and verify the installer. Otherwise open this page in your signed-in browser. Updates are manual.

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
