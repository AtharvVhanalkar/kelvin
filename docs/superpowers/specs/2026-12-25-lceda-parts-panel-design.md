# LCEDA-style parts panel — design

## Intent

In the schematic editor, `\` opens a bottom dock panel shaped like LCEDA Pro's component panel (reference: `C:\Users\Jet\Desktop\lceda.png`): one search field, a result table, double-click imports the device into the project library and starts symbol placement. Today Kelvin has only the small "Search LCSC" strip inside the `a` symbol chooser (`shell/chooser_online.rs`) and the LCEDA protocol client (`engine/parts/lceda.rs`, MCP-only); `\` is unbound in the schematic.

## Chosen approach

Bottom dock tab `部件` (`BottomTab::Parts`) added to `SCHEMATIC_TABS`, toggled by `Action::TogglePartsPanel` bound to bare `backslash` in `Scope::Sheet`. Rejected: extending the `a` chooser popover (wrong shape, not a dock); only binding `\` to the existing chooser (no reference-like panel).

## Behaviour

- Search field (autofocus when the panel opens): typing ≥ 2 characters starts a background `lceda::search_devices` (pro.lceda.cn, anonymous), debounced by the existing `follow` pattern; Enter searches immediately.
- Table columns: 器件 (title, with number below or in its own column), 编号, 封装, 制造商, 立创商城价, 嘉立创库存, 嘉立创库 (Basic/Extended). Rows come from `lceda::search_devices` (`DeviceRow`: title, number, mpn, manufacturer, package, description). Price/stock/class are filled by one `parts::search` (JLCPCB `selectSmtComponentList`) call per search, joined by LCSC number; rows without a match show `—`.
- Paging: `page_size` 20, prev/next buttons and "总 n 条" from `DeviceSearch.total`.
- Double-click or Enter on the selected row: background `lceda::plan_device_import(&library, &fetcher, number, false)` + `write_all`, then `reread_parts_library()` and `tools::start_symbol_place(s, symbol_id, false)` (symbol_id from the report). State machine mirrors `chooser_online` (`Searching…`, `Importing…`, failure row with retry, imported status).
- Up/Down move the selected row; Esc returns focus to the canvas; toggling the tab or `\` again closes the dock (same rule as Search/Net inspector on-demand tabs).
- Panel states: empty query (hint "至少输入 2 个字符" in Kelvin's own wording), searching, results, no results, error (with cause and retry), offline (Fetcher's error text), importing, imported.

## Non-goals

- 复用模块 / 3D 模型 / 面板库 / 仿真模型 tabs: no anonymous protocol to back them; not shown.
- Footprint-only search tab: not in v1.

## Constraints

- `docs/design-bar.md`: tokens only, row 28 (`space::ROW_H`), search field 28 (`radius::ROW`), dock header owns the tab strip, no fake data in snapshots, keyboard-only flow, every reachable state designed.
- No new tests (test-bar counts may not grow); verification by `--snap` PNG of a new scene and by cargo check/build.
- Network calls run off the UI thread via `background_jobs` + `waker`, as `chooser_online` does.
- Panel code in `crates/app/src/shell/parts_panel.rs`; no changes to the engine's LCEDA protocol beyond what exists.
