RustyFences 0.41 beta   /   Windows x64

New in 0.41
  Right-click a fence for quick sliders below Settings. Straight and circular ChainLinks share icon size, spacing, icon padding and folder distance. Use the mouse wheel for fine adjustments.

New in 0.40
  Shared shortcuts pin silently. Use Settings > Layouts & backups > Shared shortcuts to move them to your Desktop for automatic hiding. Moving removes those icons from other accounts.

New in 0.39
  Drag items directly into a fence. Shared Desktop items require confirmation to hide for all accounts.

New in 0.38
  Look for + Add to fence while dragging desktop icons. The drop target stays selected when a fence rolls up.

New in 0.37
  Recover desktop shortcut drops by fence bounds and offer a picker if the shell omits the shortcut.

New in 0.36
  Load local Steam shortcut icons directly. Drop onto transparent fences or choose Pin desktop shortcut to include shared desktop links.

New in 0.35
  Drop shortcuts into position on a fence or an expanded ChainLink. Dropping a pin again repositions it.

New in 0.34
  Padded shortcut icons now scale to the available space in fences and ChainLinks.

New in 0.33
  Right-click the bar and choose Title orientation. Auto follows the snapped edge.
  Horizontal keeps the title at the top. Vertical left and right stack letters upright.
  Layout groups edge gap, corners, background and locking. Monitor and Daisy Chain
  include their own size controls. Right-click an item for item actions only.

New in 0.32
  Desktop drops temporarily mark your own desktop items Hidden. Unpin or exit to restore.
  Right-click a pin to toggle Hide on desktop, rename its label or change its icon.
  Create RustyFence ChainLink leaves your original visible. Look under Show more options.
  Tools and layouts > Create ChainLink offers From file and From folder.

New in 0.31
  Right-click a monitor and choose Compact gauges or Dashboard under Monitor.
  Drag readings to swap them. Scroll for more drives. Use Gauge / graph size to resize.
  Experimental emulator folders use new controller artwork.

New in 0.30
  Updates and release notes now come from https://github.com/N3rdmade/RustyFences.

New in 0.29
  Settings → About & updates checks GitHub at startup and daily.
  Choose whether to restart now or install on exit. Turn off Automatic
  updates for manual checks. No GitHub login required.

New in 0.28
## Experimental emulator setup

Open Settings → Experimental from an ordinary fence. Check the systems you use. Choose Link folder to open a directory or Link EXE to run a program. Either counts as linked. Both are optional. Save lists missing links and keeps their badges visible. Click an unlinked badge to open its settings page. Click a badge in settings to change the image. Scroll or use the arrows for additional systems. Save & create Daisy Chain places a launcher near the center of the screen. To edit it, open Experimental from that launcher. No emulator or games are bundled. Windows Script Host creates local shortcuts under %APPDATA%\RustyFences\Emulators.

The right-click menu shows Icon size (32–128 px), Icon spacing and Folder distance when Daisy Chain is enabled. Spacing and distance allow negative adjustments. Full circles keep equal angular spacing. Near the edge, shortcuts form an arc. Scroll to reach overflow.

The original twelve console badges are by Pooterman. Generated additions cover PS3, PS4, Wii, Wii U, Nintendo 3DS, GameCube, Switch, Xbox and Xbox 360.
 
Changes in 0.24
  Create RustyFence, RustyFence · Gate (live folder), RustyFence · Monitor,
  RustyFence · ChainLink or RustyFence · Games.
  Games starts at 288 x 209. The window fits the visible artwork.
  Right-click > Launcher > Reset size and edge gap restores defaults.
  Zero aligns the artwork with the Windows work area. Edge gap goes down
  to -64 px for large icons. Small icons and bars stop before disappearing.
  Use Icon names for placement and Launcher for linked folder and artwork.
  Monitor > Gauges · Tile colors uses a different color per resource.

Changes in 0.23
  Right-click a Chainlink to show icon names, move names above or below
  and turn Daisy Chain on or off. Near an edge the circle becomes an arc.
  Scroll for additional shortcuts. Drag onto a shortcut to reorder.
  Right-click a regular fence to hide or restore its dropdown background.
  Tools and layouts > Apply this theme to all fences copies appearance
  including the screen edge gap. It keeps each layout and shortcut list.
  Save a profile first if you want to restore your current mix of themes.
  Monitor > Match fence follows the accent. Circle gauges show usage
  around each reading. Scroll for additional counters.

Changes in 0.22
  Right-click a fence to adjust Edge gap (−32 to 96 px) and Corners (0–22 px).
  Negative values move the window past the work-area boundary. Start
  at 0 px for the Game Launchers artwork. Larger offsets can clip
  visible content or place part of it on a neighboring monitor.
  Drag either slider, then click outside the menu to close it. Zero means
  flush against the work area or square corners. A floating fence keeps
  its position until it meets the inset. Snapped fences move immediately.
  Settings also has Screen edge gap in Docking & tabs and Corner radius
  in Icons & layout. Native fallback menus open the relevant page.
  Hover over a standalone Chainlink. Drag a shortcut along the open strip
  and release over another shortcut to swap positions. Repeat without
  closing the strip. Escape cancels. Use Unlock layout if locked.
  Dragging outside all fences removes the shortcut from the view.
  Nested folder flyouts in regular fences still launch items on click.

Start here
  If layout.json is damaged, RustyFences now restores the newest usable
  automatic backup and keeps a copy of the damaged file.
  Chainlinks resize: drag the lower-right corner of an icon, or the end of
  a collapsed bar. Layout lock now has its own Settings page. Titles use one
  size and only shrink to fit. Clear Glass keeps at least 60% tint.

  Exit RustyFences and close Thunderbird before upgrading. Extract the ZIP
  and run RustyFences-0.28-Setup.exe. Existing layouts load automatically.
  Setup removes the old mail bridge and its host registration. If you
  installed RustyFences Inbox in Thunderbird, remove it under Add-ons and
  Themes. You no longer need Thunderbird for RustyFences. Existing mail
  tabs are retired. A standalone Inbox becomes an empty Shortcuts fence.
  Previous backup files are preserved.

RustyFence · ChainLink
  Draw a rectangle and choose RustyFence · Games to start with that artwork.
  Add your own shortcuts or link a folder. Games are not auto-discovered.
  Drag an expanded shortcut along the strip to swap positions or onto
  another fence to transfer it. Drop outside to remove it from the view.
  Escape cancels a drag. Right-click the launcher for Undo last removal.
  Right-click an item to unpin or hide it. Files stay on disk.
  These controls apply to standalone Chainlinks in icon and bar mode.
  Nested folder flyouts in regular fences remain click-to-launch.
  Choose Game Launchers under Fence & startup or right-click the Chainlink
  to use the included artwork. Both modes display it. Collapsed bars
  dock vertically on the left and right and open toward the center.
  The original WebP and a separate Windows ICO are included.
  Draw a desktop rectangle and select RustyFence · ChainLink. Drop shortcuts
  onto it, or right-click and choose a launcher folder. Hover over the icon
  to open it. Settings > Motion > Open delay sets the wait (80 ms minimum).
  Click a shortcut to launch, scroll for more and move away to dismiss.
  Right-click > Launcher > Use collapsed bar keeps the same shortcuts
  and opens them from a title bar. Switch back using Launcher > Use folder icon.
  Settings > Fence & startup > RustyFence · ChainLink offers Off (normal grid),
  Icon and Collapsed bar. Choose launcher icon
  accepts an ICO, application or shortcut. High-resolution artwork looks best.
  Inside a regular fence, Folders as Chainlinks opens folders on click.
  Right-click a directory and choose Open for normal folder navigation.

System Monitor styles
  Right-click a monitor > Monitor, or use Settings > Fence & startup.
  Trace shows a rolling line graph. Meters show compact current readings.
  Bars show rolling history. Tiles uses two columns at 370 pixels or wider.
  The graph history stays in memory while changing styles.

Layouts and backups
  Settings > Layouts & backups can save, load and restore layouts. The
  same commands remain under Tools and layouts. Age appears beside each
  stored layout. Saving a profile takes an immediate snapshot, even if
  you cancel the settings dialog later. Restore closes Settings and
  discards uncommitted edits.

  Press Ctrl+F in Settings to search pages and common setting names.
  Press Enter to open the first match or Escape to clear the query.
  Use Settings for startup, alignment, extensions, locking and folder links.
  Create fences by drawing on the desktop, using the desktop menu or
  pressing Ctrl+Alt+N. The fence menu now focuses on the selected item.

  Slide along the top into a corner to keep the horizontal title.
  Touch the left or right edge with your pointer for vertical docking.
  An exact corner keeps the last clear edge. Hold Shift to skip snapping.

Drawing and vertical fences
  Drag a title to the left or right work-area edge and release. With
  snapping enabled, the title stacks upright and the panel opens inward.
  Move away to restore a top title. Hold Shift to bypass snapping.
  Settings > Docking & tabs controls Title orientation (now on by default,
  including upgraded layouts), Vertical text size and Letter spacing.
  Select Motion > Hover for automatic opening and closing.

  Left-drag a rectangle on empty desktop space and release on that same
  desktop. Choose a type, click outside or press Esc to dismiss. Drag at least 12 by
  12 pixels. Fence minimum size is 255 by 164. Bounds are sampled and
  may vary slightly. Hold Shift during the drag to skip the prompt.
  Windows icon selections are skipped on recognized list views. RustyFiles
  may show the prompt after an icon selection. Toggle this feature under
  Tools and layouts > Desktop behavior > Draw fences on desktop. Ctrl+Alt+N remains available
  for unsupported shell surfaces or precise sizing.

  Shared space: drag a fence by its title and release over another.
  Confirm to group them. Click a tab, scroll the title or use Switch tab.
  Detach active tab restores a separate window. Hidden widgets pause
  updates. Folder tabs within a regular fence remain separate.

  Dividers: add a horizontal or vertical line in Settings > Dividers.
  Set position, width, height, rounding, color and transparency. Lines
  are decorative and drawn below icons. They do not partition files.

  Clear Glass: select Themes > Local > Clear Glass. The tint responds
  to nearby screen brightness. Samples are discarded. Windows acrylic
  depends on composition support. A denser fill provides a fallback.
  This approximates the RustyFiles dock effect.

  Fonts: choose Fence name or Icon labels. Search installed families
  or click an online family to download and try it on the actual fence.
  The online catalog matches Fontsource names to Google Fonts TrueType
  files. Windows PowerShell downloads from GitHub and checks the file
  against the catalog before use. Private copies stay in
  %APPDATA%\RustyFences\fonts even after Cancel. Windows may substitute
  fonts for unavailable faces or characters.

System Monitor
  Draw a rectangle on the desktop and select RustyFence · Monitor.
  This fence starts expanded. Each graph stores 60 samples, roughly two
  minutes. Scroll to see more fixed drives. CPU includes the reported
  processor frequency, falling back to the processor's reported clock.
  GPU lists Windows video controllers and graphs the busiest 3D engine
  across adapters. It does not measure every GPU engine or VRAM usage.
  RAM shows physical memory in use. Each fixed drive letter shows available
  space, throughput and percent active time. Partitions are separate.
  N/A means no supported counter. Graphs build up as samples arrive.
  A local Windows PowerShell process reads CIM performance counters for
  each monitor. Removing the monitor ends its worker. If your organization
  blocks PowerShell or a counter is missing, readings may be unavailable.

Folders and filters
  Right-click a standard fence > Folders and filters. Add a folder tab
  for each directory. Use the header arrows, wheel over the header or the
  named tab menu. Pinned shortcuts are shared across tabs. The active
  directory updates live. Closing a tab leaves its files in place.
  Choose a preset to filter folder entries, or choose Custom rule and type
  comma-separated extensions or a name fragment prefixed with an asterisk.
  Example: pdf,docx,*steam. Press Enter. Any matching condition includes an
  item. Pins stay visible. This is a filtered view and never moves files.
  To group by category, link several fences to the same source folder and
  give each a different filter. Choose All folder items to clear it.

Tools and layouts
  - Right-click a shortcut > Choose custom icon. Select an ICO, application
    or shortcut as its artwork source. The original launch path is unchanged.
  - Search fences (Ctrl+Alt+F) searches shortcut and file names across all
    folder tabs, up to 120 matches. Type to filter and press Enter to open.
  - Lock layout prevents accidental drags, drops and resizing on one fence.
    Explicit menu actions remain available.
  - Move snapped fences moves touching neighbors when you finish dragging
    this fence. Locked neighbors stay put. Hold Shift when releasing to
    move one fence independently.
  - Fade when idle dims a fence until hovered. Windows acrylic requests
    a native Windows 11 backdrop behind the panel. This is experimental.
    Windows composition and shell stacking can change its appearance.
    Right-click menus still use the separate sampled glass effect.
  - Match wallpaper makes a one-time palette from the Windows wallpaper
    image. If only RustyFiles knows the wallpaper, use the eyedropper.
  - Desktop Peek enables double-click detection on recognized desktop
    backgrounds. Ctrl+Alt+P also toggles visibility. Global shortcuts
    require that another app has not already registered them.
  - Save or load Gaming, Work or General profiles. The last ten changed
    layouts are backed up under %APPDATA%\RustyFences\backups. Restore
    backup-1 for the most recent previous layout.

Installation
  Exit any running version from the right-click menu. Run the setup program
  as your usual Windows user. The installer is unsigned. Windows may show a
  reputation warning. Setup creates a Start menu shortcut and installs to
  %LOCALAPPDATA%\Programs\RustyFences. No administrator rights required.
  Choose the sign-in checkbox during setup or open Settings > Fence & startup
  and select Start with Windows. This is one setting for your Windows account.
  It uses the current user's Windows Run entry. A replacement shell must
  process those entries for automatic launch to work.

Right-click menu
  RustyFences settings is the first command on headers, icons and blank
  areas. Use arrows and Enter to choose, F2 to rename, Escape to dismiss.
  The rounded menu blurs and darkens the pixels behind it once on open.
  This backdrop stays still until the menu closes. It is never saved to
  disk. The native menu is used if Windows reports a screen reader, the
  menu cannot fit in the work area, or the popup cannot be created.

RustyFences settings
  Right-click a header and select RustyFences settings. Changes preview on the
  selected fence. Move the window aside to see it. Save or Enter commits.
  Cancel, Escape or closing the window discards pending changes.

  Colors & transparency
  - Folder name, Title bar and Fence interior each have a color swatch,
    a Pick button and a transparency slider. The name can fade completely.
    The bar stops at 95%. Set the interior to 100% or use Themes > Dropdown fill > Off. Empty pixels pass clicks through to the desktop.
  - Click Pick, then move over a visible desktop pixel. The 5x magnifier
    marks the center pixel and shows its hex color. Click or press Enter
    to select. Press Escape or right-click to cancel. Protected content
    and secure desktops may be unavailable. No screen images are saved.
  - Custom name color is independent of the other colors. Use theme name
    color restores the theme's lettering. Choosing a new preset or following
    Windows or RustyFiles also clears the name color override.

  Themes > Theme source
  - Local offers preset palettes and editable title, dropdown, accent and
    text colors. Try Pure black with 10% dropdown and 55% bar transparency.
  - Windows follows app light/dark mode, accent and transparency effects.
  - RustyFiles reads %APPDATA%\rustyfiles\settings.toml or the folder set
    by RUSTYFILES_CONFIG_DIR. It also looks for custom theme colors in
    themes\<theme_folder>\theme.toml. If settings are unavailable, Windows
    supplies the colors until RustyFiles settings are detected.
  - Leave Windows or RustyFiles selected to follow changes automatically.
    Checks run about every three seconds. RustyFences reads these settings
    without writing to them. Glass and Windows transparency are approximated
    with opacity levels. Reflections and refraction are unavailable.
  - Copy current look saves a local snapshot when you click Save. Editing a
    bar, interior, accent or label color also switches to a local copy.
    Moving the bar or interior slider keeps color sync and makes both fill
    transparency levels manual. Name transparency stays independent.
    Select Follow transparency to resume automatic adjustments.
  - Select Apply style to all before Save to share the theme, transparency,
    corners, alignment, icon size, spacing and label options across existing
    fences. Names, folders, shortcuts, order, positions and motion stay separate.

  Icons & layout controls title alignment, corners, size, spacing, labels
  and extensions. Motion controls hover, roll delays, duration, icon lift
  and snapping. Use Preview roll to check the timing. Fence & startup lets
  you rename a fence, manage its folder or change sign-in behavior.

Arrange icons
  Click and release to open. While dragging, the icon follows the pointer.
  Move across another icon in the same fence to exchange their positions.
  The other icons slide into place before release. Press Esc to cancel.
  Drag to another fence to preview a gap. Drop on its title to append.
  Pause at the edges of the grid to scroll.
  A destination that already has the same item keeps only one copy.
  Release outside all fences to remove the icon. Esc cancels the drag.
  Right-click the original fence and choose Undo last removal to restore
  the most recent removal in this session.
  These gestures only edit the layout. Linked-folder entries are hidden
  at the source and displayed at the destination. No file is moved or
  deleted. Use Show hidden folder items to reveal those entries again.
  Dragging onto another app also counts as removing from the fence.
  Manual ordering is saved. Newly discovered items follow the saved list.

Clean headers
  Right-click anywhere on the title bar for controls. Drag anywhere on it
  to move the fence. Double-click to switch between pinned and hover modes.
  Titles fit the available width from 11 to 22 px. Very long names use
  an ellipsis at minimum size. Layouts, folders and pins are retained.

Icons and launching
  Select 32, 48, 64, 96 or 128 px in Icons & layout. The hover box is
  removed. Icons lift gently on hover. The app requests 256 px icon
  artwork and filters it to your selected size, preserving transparent edges.
  Windows legacy icons remain a fallback. Older
  items with small source icons may still look soft when enlarged.
  Icons & layout > File extensions > Hide changes only the labels on this fence.
  Folder names remain intact. Windows shortcut .lnk suffixes stay hidden.
  Leave extensions visible for folders containing unfamiliar files.
  Direct EXEs launch from their containing folder. Windows handles original
  shortcuts with their own launch settings. If a pin moved, right-click it
  and choose Relink pin to select its new location. Nothing is moved or run
  by relinking. For live folder entries, fix the original and choose Refresh.
  If opening fails, note the exact path and Windows error shown.

Upgrading and arranging panels
  Double-click the title to switch between a pinned
  open panel and a rolled panel with automatic hover expansion. After rolling
  it up, move away and return to expand it. Set corners in Icons & layout.
  Snapped edges follow Windows work-area changes. A floating dock that
  does not reserve a work area may still cover the panel. Existing v0.2
  settings are preserved. The installer used as reference is not included.
  The first layout from a version before 0.4 is
  backed up as layout-before-0.4.json in the settings directory.
  The first v0.1 layout is backed up beside layout.json as layout-v0.1.json.
  New panels and panels imported from v0.1 start as title bars with Auto roll on hover on.
  By default, hover for 120 ms to open. Leave for 320 ms to close. Each transition
  takes about 160 ms. Returning during collapse reverses the motion.
  Drag a header within 14 pixels of a monitor work-area edge or a nearby
  fence to snap. Hold Shift to bypass. Snapping also works when resizing.
  Snapped panels move independently. Bottom-edge panels open upward.
  Right-click and select Keep open to leave a panel expanded.

First try
  1. Look for Favorites near the upper left of your main display.
  2. Go to Settings > Fence & startup > Choose folder
     and try a small local folder. A fence shows one directory plus its pins.
  3. Select Rename, type a title and press Enter. Escape cancels.
     This changes only the fence label. Folder names stay untouched.
  4. Open RustyFences settings and try a theme. Save to keep your changes.
  5. Right-click for manual roll control. Select Settings > Motion
     > Hover to re-enable automatic behavior.
  6. Drag the header to move. Drag the lower-right corner to resize.
     Scroll the mouse wheel over the panel to see more items.
  7. Draw a new rectangle on the desktop. Each has its own settings.

Files
  Single click opens an item in its default app. Only open trusted files.
  Drop local files or shortcuts from an app that supports Windows file drops
  to save pins. These point to the originals. Right-click a pin to unpin.
  Files from the linked folder still appear after unpinning.
  Folder changes use Windows notifications. If a drive disconnects or
  updates stop, reconnect the drive and choose Refresh. Large or remote
  folders can pause the interface while loading. Try local folders first.

Exit and reset
  Right-click any header and choose Exit RustyFences to close all panels.
  If hidden, end RustyFences.exe in Task Manager. After closing, rename
  %APPDATA%\RustyFences\layout.json to layout-backup.json for a fresh start.
  This file stores paths and display preferences in plain text. Use Windows
  Settings > Apps > Installed apps > RustyFences to uninstall. Uninstall
  keeps your saved layout and removes the sign-in entry.

Scope
  Experimental desktop companion. It looks for rustyfiles.DesktopCover to
  position panels above the replacement desktop. With no matching surface,
  panels behave like ordinary floating utility windows. No Dock integration
  or shell patching.
  Uses native Win32 and GDI. Full-shell stacking, shell folder picker, drops,
  multiple displays, DPI behavior and performance need testing on Windows.
  This release was cross-compiled and inspected, not run in a Windows session.

Source package
  With stable Rust and Windows build tools, run cargo test --locked and
  cargo build --locked --release. Copy RustyFences.exe from target/release
  beside setup.nsi. Build setup with makensis (NSIS 3.11).
  Feed a line to tests/metrics.ps1 in PowerShell to simulate a sample.
