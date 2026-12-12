[简体中文](zh-CN.md) | **English**

# Unreleased

## Added

- The main window now shows all groups side by side as cards: up to 4 per row, wrapping after 4, at most 8 groups; each card has a fixed height and scrolls its own item grid.
- Items can be reordered inside a group, and dragged onto another group card to move them there.
- Files, shortcuts, and URLs can be dragged from the desktop or Explorer onto any group card to land in that group.
- Arrow keys move continuously across groups and scroll the selection into view; `Home` / `End` jump to the first or last item overall.
- Added the **at most 8 groups** limit with validation feedback.
- Added the **Icons per group row** setting (`2`–`6`, default `3`).
- Groups now stretch to fill the window width for the current count: 1–4 groups share the row equally instead of leaving an empty column on the right.
- Group icons are now top-left aligned with left-aligned labels.

## Changed

- Removed the category concept from the UI: a group shows its items directly; right-click a group header to create, rename, or delete groups. Legacy categories are folded into their group, and new or dropped items use the group's default position.
- Search always covers every group; the All / Group / Category scope selector was removed.
- `Ctrl+Tab` / `Ctrl+Shift+Tab` now switch the active group.
- Path conversion and batch move target trees select groups instead of showing a category hierarchy.
- Removed the **Scan Installed Apps** feature along with its menu, UI, and background event handling.
- Removed the **Switch categories on hover / Hover delay** settings.
- Default window size is now 1080×640 (minimum 480×360) so each group card gets enough width.
- `F2` now only edits the selected item; rename groups from their context menus.

## Fixed

- Hovering an item no longer pops a tooltip that covers the group header.

## Performance & Maintenance

- Added the `limits_top_level_groups_to_eight` unit test covering the group limit.
- Kept the pure-logic unit tests for `src/sections.rs` and `session::nav_target` (run them on Windows).
- Removed the obsolete discovery code, events, and settings fields.
- Fixed group row counts computed with integer division, which could hide items.
- Added the `stores_the_location_reference_only` unit test: dropping a file stores only a path reference, never the file contents.
