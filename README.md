# RustyFences

Organize a Windows desktop with panels that roll away, live folders and animated shortcut launchers.

**Testing and downloads paused following a Microsoft Defender quarantine report.** Please do not install, run or share this software while the report is under investigation. [Read the security notice](SECURITY.md).

The following reference describes prior versions.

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

Distribution is suspended. Older clients may report an update error. Do not reinstall from a previous commit.
