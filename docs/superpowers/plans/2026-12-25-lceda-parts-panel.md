# LCEDA-style parts panel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A bottom dock "Parts" panel in the schematic editor (opened with `\`) that searches the LCEDA device library, shows price/stock columns, and imports + places the chosen device.

**Architecture:** New `crate::shell::parts_panel` module holds panel state and a background-worker reply channel (`Fetcher::for_user` + `lceda::search_devices` + `parts::search` join by LCSC number; import via `lceda::plan_device_import` + `write_all`). `dock.rs` gains `BottomTab::Parts` and `SCHEMATIC_TABS` includes it; `keymap.rs` gains `Action::TogglePartsPanel` on `backslash` in `Scope::Sheet`; `actions.rs` routes it to `parts_panel::toggle`.

**Tech Stack:** Rust, rune UI, kelvin-engine `parts::{lceda, search, PartLibrary}`, `background_jobs`.

**Spec:** `docs/superpowers/specs/2026-12-25-lceda-parts-panel-design.md`

## Global Constraints

- No new unit tests (crate test counts are fixed by `xtask/checks/test-count.txt`); verify via `cargo check -p kelvin-engine -p kelvin-app`, `cargo build --bin kelvin-app`, a `--snap` PNG, and `cargo xtask comments/file-size/dead-pub/dup-fn/swallow/test-bar`.
- `CARGO_TARGET_DIR=D:/tmp/kelvin-lceda/target TMP=D:/tmp/kelvin-lceda/tmp TEMP=D:/tmp/kelvin-lceda/tmp` on every cargo command.
- Rune tokens only (`crate::theme`); no literal colours/radii/sizes outside tokens where an existing token fits.
- Git: `git add` then a standalone `git commit` with the Co-Authored-By trailer.

## Review Focus

- Long device titles and Chinese descriptions must not blow the row height.
- A search returning zero rows must be distinguishable from "not searched yet" and from an error.
- Import failure (offline, missing document) must leave the panel usable with a retry, not stick in `Importing…`.
- Typing quickly must not let an older search reply overwrite a newer query's results.
- Closing the dock mid-search must not leak a background job or crash when the reply arrives.

---

### Task 1: Panel state, search join and import worker (`parts_panel.rs`)

**Files:**
- Create: `crates/app/src/shell/parts_panel.rs`
- Modify: `crates/app/src/shell/mod.rs` (module decl + `Tab pub parts_panel: Option<Box<parts_panel::PartsPanel>>` + init `None` + poll `s.take_parts_panel()`)

**Interfaces:**
- `pub struct PartsPanel { pub query: TextEdit, pub page: u64, pub total: u64, pub rows: Vec<PartRow>, pub cursor: usize, pub stage: Stage, pub job: Option<PartsJob> }`
- `pub struct PartRow { pub number: String, pub title: String, pub mpn: String, pub package: String, pub manufacturer: String, pub library_class: String, pub price: Option<f64>, pub stock: Option<u64> }`
- `pub enum Stage { Idle, Waiting(u64), Found, Failed(String), Importing(String), Imported(String) }`
- `pub fn toggle(s: &mut State)`, `pub fn refresh(s: &mut State)`, `pub fn open_row(s: &mut State, at: usize)`, `pub fn scene(s: &mut State, query: &str, stage: Stage)`
- `fn work(fetcher: &Fetcher, query: String, page: u64) -> Reply` — calls `lceda::search_devices(fetcher, &query, page, 20)` then `parts::search(fetcher, &query, 50)` and joins rows by `number` (lowercased). Import path: `Reply::Imported(Result<ImportReport, (String, String)>)` from `lceda::plan_device_import(&library, fetcher, number, false)` + `parts::write_all(&writes)`.

- [ ] Step 1: write the state structs, `toggle`/`refresh`/`open_row`, worker spawn via `s.background_jobs.create` + `s.waker`, and `State::take_parts_panel(&mut self) -> bool` handling stale replies by comparing the panel's current query.
- [ ] Step 2: `cargo check -p kelvin-app` compiles.
- [ ] Step 3: commit `feat(app): add LCEDA parts panel state and workers`.

### Task 2: Bottom dock tab and `\` key

**Files:**
- Modify: `crates/app/src/shell/dock.rs` — `BottomTab::Parts` (`label "Parts"`, `id "parts"`, `on_demand true`), `SCHEMATIC_TABS = [Parts, Search, Console]`, `header_of` count `"{total} parts"`, `body_of` → `parts_panel::view(s)`.
- Modify: `crates/app/src/shell/keymap.rs` — `Action::TogglePartsPanel`, row `Row(Action::TogglePartsPanel, "kelvin.Shell.partsPanel", "Show parts panel", "View", Scope::Sheet, "backslash")`.
- Modify: `crates/app/src/shell/actions.rs` — `Action::TogglePartsPanel => parts_panel::toggle(self)`.

**Interfaces:** consumes Task 1 `parts_panel::{toggle, view}`.

- [ ] Step 1: add the enum/rows/route; confirm no duplicate chord in `Scope::Sheet` (bare `backslash` is free there; board's `backslash` is `Scope::Board`).
- [ ] Step 2: `cargo check -p kelvin-app`.
- [ ] Step 3: commit `feat(app): bind backslash to the parts panel in the schematic editor`.

### Task 3: Panel view (search field, table, footer states)

**Files:**
- Modify: `crates/app/src/shell/parts_panel.rs` — `pub fn view(s: &State) -> El`.

Layout per `docs/design-bar.md`: search field 28 high (`radius::ROW`, `well` fill) with placeholder "搜索立创商城 / 嘉立创 EDA"; table header (器件, 编号, 封装, 制造商, 立创商城价, 嘉立创库存, 嘉立创库) then rows `space::ROW_H` in a `scrolled` + `virtual_rows` list; row press selects, double press / Enter imports; footer "共 n 条" + prev/next page chips; states: empty hint, "搜索中…", no results ("没有匹配的器件"), error line with 重试, importing progress, imported status with model note. All text via tokens; numbers `ty::FIGURE`.

- [ ] Step 1: implement `view` and key handling (`Up`/`Down`/`Enter`/`Esc`).
- [ ] Step 2: `cargo check -p kelvin-app`.
- [ ] Step 3: commit `feat(app): draw the LCEDA-style parts panel`.

### Task 4: Snapshot scene and verification

**Files:**
- Modify: `crates/app/src/shell/scene_table.rs` — add `("parts-panel", parts_panel::scene_loaded)`, `("parts-panel-empty", parts_panel::scene_empty)`, `("parts-panel-dark", ...)`.

- [ ] Step 1: add scenes that set view Schematic, open the panel, and inject canned rows (no network in scenes: scenes run with `KELVIN_OFFLINE=1`).
- [ ] Step 2: `cargo build --bin kelvin-app`; render `--snap` PNGs for the scenes into `D:/tmp/kelvin-lceda/snaps/`; inspect them by eye and fix layout faults.
- [ ] Step 3: run `cargo xtask comments file-size dead-pub dup-fn swallow test-bar`; all zero.
- [ ] Step 4: commit `feat(app): add parts panel snapshots` and note the snapshots in `docs/progress/lceda.md`.
