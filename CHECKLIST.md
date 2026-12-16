# RustyFences 0.28 work list

Checked items are implemented in the beta build. Windows desktop checks remain open below.

- [x] Side docking, vertical titles and inward roll on either edge of every monitor
- [x] Horizontal and vertical dividers with dimensions, color, transparency and rounded corners
- [x] RustyFiles Clear Glass reference and theme
- [x] Title and label font selections, local preview, downloadable fonts
- [x] Clean up settings, remove miniature preview, keep live changes and Cancel
- [x] Merge on drop, switch mixed fence types in place, detach and persist tabs
- [x] Desktop context menu creation
- [x] Protect existing layouts, fix related interaction bugs and verify installer

- [x] Enable vertical side docking by default on upgrade.
- [x] Stack upright letters top to bottom on both edges with size and gap sliders.
- [x] Offer the fence type picker after desktop drags, with Shift bypass and an off switch.

- [x] Keep the last unambiguous edge at corners. Test both sides on two monitor geometries.
- [x] Add a searchable sidebar, dark cards and switches based on the RustyFiles settings layout.
- [x] Add Layouts & backups to Settings, retain right-click shortcuts and show saved layout ages.
- [x] Simplify fence menus and remove the duplicate New fence command.
- [ ] Check the settings controls, restore confirmations and pointer transitions on a Windows desktop.

- [x] Retire mail and migrate combined and standalone Inbox fences.
- [x] Add four monitor layouts with shared readings.
- [x] Add standalone and in-fence chains, custom triggers, hover labels and scrolling.
- [x] Test opening directions, stagger timing and simulated counters.
- [ ] Check Windows shell icons, hardware counters and launcher interaction on a real desktop.

- [x] RustyFence Chainlink opens on hover from an icon or collapsed title bar.
- [x] Scale and cache each animation size from the original shell bitmap.
- [ ] Verify hover, drag, native icon sharpness and bar placement on Windows.

## Related improvements
- [x] Built-in Game Launchers artwork and Windows ICO.
- [x] Side docking for Chainlink bars and background-free dropdowns.

- [x] Hold Shift to skip grouping and snapping on release. Confirm before merging.
- [x] Retain monitor history when switching tabs and pause hidden widgets.
- [x] Check online font files before loading them privately.
- [x] Remove the separate settings preview capture loop. Preview changes on the fence itself.

## Verification

- [x] Cross-compile for Windows x64 and run 75 Rust tests.
- [x] Download and check a sample TrueType font.
- [x] Extract the installer and compare its three payload files against the build.
- [ ] On Windows, upgrade a copy of a 0.16 layout and verify restart and uninstall.
- [ ] Check both side bars on mixed-DPI monitors, hover direction and tab switching after restart.
- [ ] Check desktop commands and left-drag detection under RustyFiles and Ctrl+Alt+N on each monitor.
- [ ] Inspect glass contrast over moving backgrounds, divider corners and downloaded font rendering.

## Implementation references

- [RustyFiles source](https://github.com/gelenmedya/rustyfiles) — version 1.2.2, particularly settings_view.rs, dock/tone.rs, dock/backdrop.rs, glass_watch.rs and shell/desktop under crates/rf-app/src.
- [Fontsource catalog](https://api.fontsource.org/v1/fonts) and [Google Fonts files](https://github.com/google/fonts/tree/99c71a05dd6b9e1224bd42d3ecef52ad91f72f65). Font binaries download on demand.
- [x] Standalone Chainlink swaps, transfers, removal, undo and right-click item actions.
- [x] Game Launchers creation option, bar icon and installed ICO.
- [ ] Exercise pointer capture and drag between live windows on Windows.

- [x] Interactive Chainlink drag capture and persistent swaps in all directions.
- [x] Right-click and Settings sliders for screen edge gap and corner radius.
- [ ] Verify real mouse input and per-monitor positioning on Windows.

- [x] Smooth corner coverage on horizontal and vertical fences.
- [x] Signed edge gap and a smaller desktop gesture threshold.
- [x] Outside-click dismissal for the desktop picker.

## 0.28 Windows checks

- [ ] Snap Games to all four edges. Verify zero offset and negative gaps, resize, reset and restart.
- [ ] Compare colored gauges with Tiles, then switch to single-accent rings.
- [ ] Open Launcher, change custom art and check the Icon names submenu.
- [ ] Check for updates with and without GitHub CLI signed in.

## 0.28 Windows checks

- [ ] Create a chain without EXEs and confirm the warning lists each system.
- [ ] Click a missing system, link its executable, and verify the other icons remain visible.
- [ ] Confirm the emulator folder uses the supplied controller artwork unless customized.
- [ ] Test icon size at 32, 56 and 128 px, including dragging on a partial arc.

## 0.29
- Test offline startup, automatic checks off after restart, manual checks and corrupt downloads.
- Test both restart now and installation on exit with startup enabled and disabled.

## 0.30
- Verify 0.29 receives 0.30, then verify 0.30 reads the main repository and opens CHANGELOG.md.

## 0.31
- Check both monitor layouts, drag and cancel, saved order after restart, extra drives, graph resizing and emulator artwork.

## 0.32
- Test an empty desktop drag vs icon movement, shortcut and folder shell actions, and cancellation.
- Check personal desktop drop, move between panels, unpin, undo, restart, uninstall and previously hidden files.
- Verify item labels, icon replacement and reset on both regular and circular launchers.

## 0.33
- Check title orientation on regular, tabbed and collapsed ChainLink bars after restart and resizing. Verify both sides and Auto at corners.
- Confirm layout sliders, monitor controls, icon actions and profile commands remain accessible.
