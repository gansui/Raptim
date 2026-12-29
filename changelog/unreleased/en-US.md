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
- Added the **Window opacity** setting (`20%`–`100%`, default `60%`): the main window becomes semi-transparent by that factor, but only the background fades while icons, text, and cards stay solid so content no longer bleeds into whatever is underneath; a high-contrast hairline border was also added around every window to restore its edge when translucent.
- The custom title bar now uses an opaque `Theme.surface` background, matching the main window's content surface so its text stays readable when the window is translucent instead of looking too dark.
- Right-click a file or folder in Explorer to **Add to Raptim** and pick a target group from the submenu (falls back to the first group).
- Added the `--add-to-group <id> <path>` argument used by the context menu to hand the path to a running instance.
- Added a **+** button left of the item count in each group header; clicking it opens the same group menu as right-clicking the header.
- Added the **Shift+launch as administrator** setting (on by default): hold `Shift` while launching an app or shortcut to run it elevated; file links still open normally without elevation.

## Changed

- Removed the category concept from the UI: a group shows its items directly; right-click a group header to create, rename, or delete groups. Legacy categories are folded into their group, and new or dropped items use the group's default position.
- Search always covers every group; the All / Group / Category scope selector was removed.
- `Ctrl+Tab` / `Ctrl+Shift+Tab` now switch the active group.
- Path conversion and batch move target trees select groups instead of showing a category hierarchy.
- Removed the **Scan Installed Apps** feature along with its menu, UI, and background event handling.
- Removed the **Switch categories on hover / Hover delay** settings.
- The default window width is now (work-area width ÷ 6) × group columns, following the current resolution; minimum 480×360, and manual resizes are still remembered.
- `F2` now only edits the selected item; rename groups from their context menus.
- New defaults: global hotkey ``Win+` ``, double-click launch, and edge auto-hide off. Configs still entirely on the old defaults migrate once on first launch after upgrading; any customized value is left untouched.

## Fixed

- Hovering an item no longer pops a tooltip that covers the group header.
- Fixed group tiles showing icons slowly or not at all: decoded icons were written back only to the flat `items` model, but the group grid renders the `sections` model, so the two drifted and tiles stayed blank or default. Icons are now written back to the matching group tile on every decode.

## Performance & Maintenance

- Added the `limits_top_level_groups_to_eight` unit test covering the group limit.
- Kept the pure-logic unit tests for `src/sections.rs` and `session::nav_target` (run them on Windows).
- Removed the obsolete discovery code, events, and settings fields.
- Fixed group row counts computed with integer division, which could hide items.
- Added the `stores_the_location_reference_only` unit test: dropping a file stores only a path reference, never the file contents.
