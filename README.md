# RustyFences

Organize a Windows desktop with panels that roll away, live folders and animated shortcut launchers.

[**Download RustyFences 0.41.0 for Windows x64**](https://raw.githubusercontent.com/N3rdmade/RustyFences/main/downloads/RustyFences-0.41.0-Setup.exe) · [Release notes](CHANGELOG.md) · [SHA-256](SHA256SUMS.txt)

## Get started

1. Exit any older version from its right-click menu. Run the unsigned installer for your Windows account. You can choose to start with Windows.
2. Open RustyFences from Start. Drag a rectangle on the desktop to choose a panel type, or right-click the desktop and select **Create RustyFence**.
3. Drop shortcuts onto a fence. Drag its title to dock it, hover to expand it and right-click to customize it.

For folder browsing and file selection, install RustyFiles with the 1.2.2 picker protocol. If detection fails, choose its executable under **Settings → About & updates**.

## Right-click controls

Choose **Title orientation** on a title bar. **Auto** follows the snapped edge. **Horizontal** keeps the bar across the top. **Vertical · left** and **Vertical · right** dock to that side, stack letters upright and open toward the desktop center. For an icon-only ChainLink, choose **Launcher → Use collapsed bar** first.

Right-click a fence for **RustyFences settings** followed by quick sliders. Drag a slider or use the mouse wheel or arrow keys for fine adjustments. Corner radius appears on panels and collapsed bars. Edge offset supports negative values. **Folders and filters** contains folder actions. Right-click an item for its own commands.

## Desktop icons
 
Drag desktop items straight into a fence. Nearby icons slide aside to show the insertion point. Drag the item out of its last fence to restore it on the desktop. If the desktop only supplies a grid position, confirm the item name before pinning.

Personal desktop items hide automatically while pinned. Dragging a shared item pins it without changing the Public Desktop, so its original remains visible.

For automatic hiding of shared shortcuts, open **Settings → Layouts & backups → Shared shortcuts → Review**. Eligible shortcuts start selected. Clear any you want to leave shared and click **Move selected**. This moves the shortcut files immediately to your personal Desktop. Other accounts lose those icons. The apps stay installed. Windows may request approval for the batch. Existing pins and custom labels follow the move. Repeat for any new shared shortcuts installed later.

Unpin, disable **Hide on desktop**, or exit normally to restore managed items. Items can still appear if the desktop shows hidden files. System files and virtual desktop icons are excluded.

Right-click a desktop file or folder and choose **Create RustyFence ChainLink** under **Show more options**. This keeps the original visible. The launcher appears near the pointer and can be dragged into position. If the shell omits the command, open **Tools and layouts → Create ChainLink → From file** or **From folder**.

Right-click an item for **Rename label** or **Change icon**. Press Enter to save a label or Esc to cancel. Labels and artwork are local to the fence.

## Choose your layout

- **RustyFence** groups shortcuts in a collapsible panel. Customize colors, fonts, transparency and corners.
- **Gate** shows a live folder.
- **ChainLink** expands shortcuts from a launcher. Toggle **Daisy Chain** for a circular layout. Both layouts share the icon size, spacing, padding and distance sliders. Padding insets the artwork inside its slot. Find emulator setup under **Settings → Experimental**.
- **System monitor** displays resource usage with graphs, tiles or gauges.

## Monitor controls

Right-click a system monitor and choose **Monitor → Compact gauges** or **Dashboard**. Dashboard groups four readings in one dial. Scroll to see more drives. Drag a gauge onto another to swap positions. The order is saved for that monitor. Use **Gauge / graph size** in the menu or settings to resize the selected style. Changing styles restores the default size.

## Updates

Starting with 0.30, the app checks this repository on launch and daily. It downloads newer installers over HTTPS and checks their size and SHA-256 before offering to restart. Choose **No** to install when you exit. Your layout and startup preference carry over.

Use **Settings → About & updates** for manual checks or to turn automatic updates off. No GitHub account or command-line tools are required. Version 0.29 can update automatically. Install 0.41 manually if you use an earlier version.

Thanks to Pooterman for the original console badges. Games and emulators are supplied separately.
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

For a new version update Cargo.toml, Cargo.lock, the displayed version, setup.nsi and the documentation. Publish downloads/RustyFences-VERSION-Setup.exe, downloads/RustyFences-Setup.exe and latest.json together in one commit. Use Get-FileHash with SHA256 on the installer. The updater checks the version against the compiled Cargo version and validates the downloaded file against the manifest. Keep write access restricted.

See [usage notes](README.txt) for controls and [test checklist](CHECKLIST.md) for desktop checks.
