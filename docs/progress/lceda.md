# LCEDA / 立创 EDA support (lane lceda)

Branch: `feat/lceda-support` (from `main` at b46eb0c7a).
Build dir: `D:/tmp/kelvin-lceda/target`; temp: `D:/tmp/kelvin-lceda/tmp` (user: no C: paths for temp/build).

## Goal (user, 2026-12-24)

1. Import a LCEDA project exported as Altium Designer format (example:
   `D:/360极速浏览器X下载/Altium_Felini1_2026-12-24.zip`).
2. Web side (pro.lceda.cn editor, logged-in 360 ChromeX via CDP, single window,
   no incognito): search and import device / footprint / reuse block (CBB),
   place onto the current schematic/PCB in an open editor session; equivalent of
   the bottom panel opened with `\` (器件 / 符号 / 封装 / 复用图块 tabs, with
   LCSC 商城 search). And full-editor library panel control.
   **User clarification (2026-12-24, later in session): the CDP-controlled
   browser on pro.lceda.cn is only a probe to learn the API, NOT a feature to
   ship.** The product must access LCEDA devices / footprints / reuse blocks by
   protocol (HTTP API, like the existing `parts::jlc` / `parts::easyeda`
   clients), integrating LCEDA login only if the protocol requires it.
   LCEDA project import (item 1) stays as implemented (Altium-format zip).
3. Both exposed to an LLM over Kelvin MCP so agent can drive them automatically.

## Decisions (no user questions; user is away)

- No new delegation lanes; single lane work.
- Altium zip import: new `project.import` path for format `altium` accepting a
  `.zip` (LCEDA export). Unzip into the new project folder (refusing escaping
  entries, reusing `project/archiver::unarchive`), find the `.PrjPcb` inside,
  then run the existing Altium project import. LCEDA writes `PrjPcb` in GBK
  (the example's file names are Chinese and decode as GBK, not UTF-8), so the
  ini decode falls back to GB18030 when UTF-8 fails.
- LCEDA PcbDoc export is Altium **ASCII** (`|RECORD=...|KEY=VALUE|...`), unlike
  Altium binary OLE2. Existing Kelvin Altium PCB importer only reads binary.
  Plan: add an ASCII PcbDoc path that fills the same record structs and calls
  the same conversion methods (just refactored them into `apply_*` methods).
- CDP: raw WebSocket + HTTP `/json` over std as no ws crate in the workspace;
  endpoint default `http://127.0.0.1:9222`; attach to the user's single 360
  ChromeX profile with login state (do not launch incognito/second profile).

## State (progress)

- [x] Research: zip contents (GBK PrjPcb, ASCII SchDoc v5.0, ASCII PcbDoc 5.01,
      records: Board, Net, Component, Pad, Text, Track, Arc, Via, Region,
      Polygon, DXPRule). SchDoc ASCII is already readable by KiCad's/Kelvin's
      Altium ASCII schematic parser.
- [x] Refactors (uncommitted): split `ABoard6`/`AComponent6`/`ARule6` apply,
      pads/vias/tracks/arcs/fills/texts/polygons/regions/shape-regions single
      record apply, `AltiumPcb::finish_parse`.
- [x] ASCII PcbDoc reader + hook into `designer::load_board_with` / `can_read_board`.
- [x] `project.import` accepting the LCEDA Altium zip (commit `2e916716e`).
      Verified by importing `Altium_Felini1_2026-12-24.zip` through the MCP
      `project_import` tool: 211 footprints, 208 schematic symbols, board opens.
- [x] Protocol access to LCEDA devices / footprints / blocks via pro.lceda.cn
      HTTP API (anonymous; no login needed for official library searches and
      document decryption): `crates/engine/src/parts/lceda.rs` with
      `search_devices` (`/api/v5/devices/search`), `search_footprints` and
      `search_blocks` (`/api/v5/components/search`, docType 4 / 17),
      AES-256-GCM + gzip decryption of `dataStrId` documents, and
      `plan_device_import` / `plan_footprint_import` writing into
      `libs/kelvin-parts`. Engine commands: queries `lceda.device_search`,
      `lceda.footprint_search`, `lceda.block_search`; commands
      `lceda.device_import`, `lceda.footprint_import` (registered in
      `QUERIES`/`COMMANDS`, `policy_gate.txt`, `core/effects.rs` SITES).
      Plugin policy test passes (`every_operation...` 2/2).
- [x] Footprint import by bare uuid: `find_footprint` now requests
      `/api/v5/components/{uuid}` directly when the id is a 32-char hex uuid
      (searching by the uuid text returned no hit); verified with
      `lceda.footprint_import {id:"65cca2c5efb24fcbba722bacd159716c"}`.
- [x] MCP exposure: the default `do` tool runs plan steps
      `lceda.device_search` / `lceda.footprint_search` / `lceda.block_search`
      and `lceda.device_import` / `lceda.footprint_import`; `--full-tools` also
      lists them as `lceda_*` tools. Verified through the built binary:
      device search (C2891839 -> AMS1117-3.3), footprint search (SOT-223-3 ->
      338 hits), block search (USB -> C5446986-TD6817H), device import into
      `libs/kelvin-parts` (4 pins / 4 pads, verification clean), footprint
      import (4 pads, clean).
- [x] 3D model download and mount in `lceda.device_import` /
      `lceda.footprint_import`: LCEDA 3D models are documents of docType 16
      named by `model_3d.uri` (with `title` and `transform`); their `dataStr`
      is JSON `{model, type:"wrl", src, unit}`; the model file at
      `GET https://modules.lceda.cn/3dmodel/{model}` is a compact text format
      (`v`/`newmtl`/`Kd`/`Ks`/`usemtl`/`f`, 1-based indices, ccw), not VRML,
      and is anonymous. `compact_to_vrml` groups faces by material and writes
      VRML V2.0 with one Shape per material (coords divided by 2.54 as the
      VRML loader's unit conversion expects). `attach_model` stores the .wrl in
      `libs/kelvin-parts.3dshapes/` via `PartLibrary::model_file_as` and pushes
      a `Model3d` whose offset/rotation follow `3D Model Transform`
      (`rotation = [-get(4), -get(5), -get(3)]`, offsets scaled by
      `scale_size`/1e6). The report's `model` is the file URI; absent/failed
      models go into `notes` ("the part has no 3D model..." / "no 3D model: ...").
      Verified through MCP: C2891839 wrote a 365 KB `.wrl` and a 81 KB `.wrl`
      for the 65cca2c5... footprint, both `.kicad_mod` carry `(model ...)`.
      Verified the generated `.wrl` loads in the engine: placed the footprint on
      a minimal board via `do` and `pcb export vrml` (no `--models-dir`) inlined
      its geometry (1.88 MB, 11 Coordinate blocks). Merge-gate checks after the
      change: comments 0, file-size 0, dead-pub 0, dup-fn 0, swallow 0,
      test-bar 0.
- [~] Reuse block (CBB) import into a project: `lceda.block_search` works
      anonymously, but the block schematic/PCB documents need the logged-in
      editor session (`/api/v4/projects/{uuid}` returned a structure list, not
      a loadable document bundle); no login-token flow was built. Left as
      search-only.
- [x] Verify: cargo check/tests; real import of the sample zip (done);
      policy gate test (done); real protocol import of one device into a
      project (done). Merge-gate checks run: `comments` 0 forbidden,
      `file-size` 0, `dead-pub` 0, `dup-fn` 0, `swallow` 0, `test-bar` 0;
      `network-check` says its guard did not run because `cargo te` has not
      been run in this tmp yet (no self-test line in the network-refused log).
      New files: parts/lceda.rs 806, core/lceda.rs 143, altium/pcb_ascii.rs 417
      lines (under 1000).
- Note: `kelvin ax query` in Shell syntax refuses queries with effects
  ("ax query only reads the open design"), so lceda searches are called through
  the MCP `do` tool/plan or the full-tools `lceda_*` tools, not `ax query`.
- [x] LCEDA-style parts panel in the schematic editor (`\` key): new
  `crates/app/src/shell/parts_panel.rs` (state + background workers);
  `Action::TogglePartsPanel` bound to bare `backslash` in `Scope::Sheet`
  (`kelvin.Shell.partsPanel`, "Show parts panel"), routed in `actions.rs`;
  `BottomTab::Parts` added to `SCHEMATIC_TABS` in `dock.rs` (count, body,
  on-demand toggle). Search = `lceda::search_devices` (pro.lceda.cn,
  anonymous) joined by LCSC number with `parts::search` (JLCPCB
  selectSmtComponentList) for price/stock/library class; 20 rows per page
  with Previous/Next; double-click or Enter imports via
  `lceda::plan_device_import` + `write_all`, then `reread_parts_library()` and
  `tools::start_symbol_place`. States: idle, waiting, found, empty, failed
  (with Try again), importing, imported. Debounce 250 ms via `tx.wake_after`;
  stale replies dropped by comparing (query, page). Scenes: `parts-panel`,
  `parts-panel-idle`, `parts-panel-waiting`, `parts-panel-dark`.
  Verified: `cargo check -p kelvin-app` and `cargo build --bin kelvin-app`
  pass; `--snap` PNGs rendered and OCR-checked (columns, rows, footer,
  dark theme); merge-gate checks comments/file-size/dead-pub/dup-fn/swallow/
  test-bar all 0; keymap tests
  `the_manual_shortcut_tables_list_exactly_the_keys_the_keymap_binds` and
  `no_two_rows_of_one_view_share_a_key` pass. `docs/manual/keyboard-shortcuts.md`
  updated with the `\` row. Spec/plan: `docs/superpowers/specs/2026-12-25-lceda-parts-panel-design.md`,
  `docs/superpowers/plans/2026-12-25-lceda-parts-panel.md`.

## Parts panel v2 (2026-12-25, after user review against LCEDA screenshot)

- Engine: new `crates/engine/src/parts/lceda_shop.rs` with `catalog_tree`
  (GET `https://pro.lceda.cn/api/eda/catalog/tree`, real catalog ids/names),
  `search_mall` (GET `/api/eda/product/search?keyword=&catalog=&currPage=&pageSize=`
  when a keyword is present; GET `/api/eda/product/list?catalog=&currPage=&pageSize=`
  for pure category browse), fields code/model/name/brandName/standard/
  stockNumber/priceList[0].price/JLCPCB Part Class/image; `fetch_image` for
  product photos (JPEG/PNG checked, cached under `lceda/image-*.bin`).
  `parts/lceda.rs`: public `preview_device(fetcher, id) -> DevicePreview` builds
  symbol (`build_device_symbol`), footprint (`build_footprint_from_info`) and
  converts/downloads the 3D model VRML into `<cache>/lceda/preview/<title>.wrl`
  (absolute path in `Model3d.filename`, resolved by FilenameResolver), plus the
  device `images[0]` photo URL. Verified by `cargo check -p kelvin-engine`.
- App: `parts_panel.rs` rewritten (state + workers) with `Source { Mall, Eda }`
  (`LCSC Mall` = mall search/category browse, `LCEDA` = `/api/v5/devices/search`
  joined with JLCPCB price/stock). Left category column from `catalog_tree`
  (expandable parent -> children; selecting switches to Mall and browses the
  catalog via `catalog=<id>`). Right preview column (298 px) with a 2x2 grid:
  S symbol canvas (PREVIEW), F footprint canvas (PREVIEW_FOOTPRINT), P product
  photo (`rune::Pixels`), 3D (shared `viewer3d::preview::slot()`, drag to orbit).
  Preview loads in its own background job on row selection
  (`preview_work` -> `apply_preview` builds symbol_preview/footprint_preview
  scenes and starts `State::start_parts_3d`, new in
  `viewer3d/preview.rs`). `view.rs` under `shell/parts_panel/` holds all UI
  (source toggle, search input with Down/Up/Enter, `Place` button, `Try again`
  buttons). Opening via `\` raises the bottom dock to 420 px. Scenes:
  `parts-panel` now uses real `kelvin-parts:AMS1117-3.3` symbol/footprint from
  the open project for preview, plus sample catalogs from the real tree.
  Network work stays behind `rune::is_headless()` guard so scenes/tests never
  reach the network.
- Limits: category filter is LCSC Mall-only (v5 devices search ignores
  `catalog`/`catalogId`/`path` filters per probe); Eda source clears the
  selected category. Legacy LCEDA mall browse without keyword uses
  `product/list`; `product/search` with empty keyword returns total 0.
- Follow-up (same commit): the Parts tab is hidden from the bottom dock until
  the panel is opened with `\` (saved schematic layouts with `tab = "parts"`
  load with the dock closed; `SCHEMATIC_TABS` order now `[Search, Console,
  Parts]` so the default tab is Search). The 3D tile does not build/load the
  model on preview arrival: it shows `Click to preview 3D` and only clicking it
  calls `request_model_3d` -> `start_parts_3d`; `PreviewState` keeps the
  prepared footprint until then. The `parts-panel` scene simulates the click so
  snapshots still include the 3D model.
- Focus (same commit): the search field no longer has `autofocus`, so opening
  the panel with `\` leaves focus on the canvas and a second `\` closes it
  instead of typing into the box. Pressing Enter in the search field commits
  the search immediately (`submit` clears the debounce and refreshes) and calls
  `tx.blur()` so the box loses focus and the next `\` toggles the panel again.

## Notes / environment

- This machine: no `D:/kelvin/ref/kicad`, no `D:/KiCad` found (paths from
  AGENTS.md absent); `D:/jet/tmp` not present; D: temp created at
  `D:/tmp/kelvin-lceda`.
- 360 ChromeX: `C:/Users/Jet/AppData/Local/360ChromeX/Chrome/Application/360ChromeX.exe`
  (23.1.1331.64); profile data under
  `C:/Users/Jet/AppData/Local/360ChromeX/Chrome/User Data/`.
- Existing `part.search`/`part.import` already handle LCSC parts via
  easyeda.com API (not via browser).
- `docs/deviations.md`: adds LCEDA ASCII PcbDoc support; document if it changes
  behaviour of existing exact port paths (it does not: new input format only).

## Unverified

unverified: the LCEDA protocol client ran against one device (C2891839) and one footprint uuid; no other part was imported, and no other variant of the answer shape was seen.
unverified: the Altium ASCII PcbDoc reader ran on one exported board; no other export was tried, and no export whose records it does not handle.
unverified: the GB18030 fallbacks (ZIP entry names, `.PrjPcb` ini text) have no test and no corpus file with a GB18030 name behind them.
unverified: `network-check` says its guard did not run in this tree, so the offline refusal of the LCEDA client is unproven by a gate.
unverified: the ASCII reader drops records it does not map (fills, component bodies, dimensions, net classes) without a line in the log; how much copper that loses is not measured.

## Audit 2026-12-27 (two subagent passes: rules, then adversarial)

Fixed in `f8264f6b4`:
- `parts/lceda.rs`: `dataStrId` was sliced by bytes, so a non-ASCII id panicked; it is rejected now. The decrypted gzip read had no limit; capped at 64 MiB.
- `import/altium/pcb_regions.rs`: an empty Region outline indexed `vertices[0]` and panicked; empty outlines and holes are skipped.
- `import/altium/pcb_ascii.rs`: `Vec::with_capacity` took the count from the file; capped at 4096.
- `core/project_import.rs`: the Altium project ZIP had no entry or size limits; 4096 entries, 256 MiB each, 512 MiB total.
- `parts/mod.rs`: `suffixed_name` left its `tail` uncleaned, so a number from the server could carry `/`; the tail goes through `cleaned` now.
- `parts/lceda_shop.rs`: the `ok_or_else` after the `is_none` guard was unreachable; removed.
- `shell/parts_panel/view.rs`: the price cell used `format!("${price:.4}")`; it uses `bom::price_text` now.
- `docs/deviations.md`: three entries added (GB18030 archive names, GB18030 `.PrjPcb`, the ASCII PcbDoc reader).

Open, not fixed here:
- `theme-check`: 193 problems, all introduced by this lane (`main` is 0). 187 glyph rows in `shell/parts_panel.rs`, 2 in `shell/parts_panel/view.rs` (Chinese literals in UI source; they belong in the i18n catalogue with English source strings), 3 headless `job.reply.recv()` in `parts_panel.rs` (blocking the frame thread), and one `ink_muted` value over the budget.
- `xtask/checks/test-count.txt`: this lane raised `crates/app` 450→452 and `crates/engine` 2222→2226; AGENTS.md says only the orchestrator raises a line, at the merge.
- The ASCII reader silently drops records it does not map (fills, component bodies, dimensions, net classes) and ignores `BOTTOMLAYERSHAPE`, so a pad whose bottom shape differs is drawn from its top shape.
- `len_of_value` returns 0 for a malformed number, so a broken `LOCATION.X` lands the part at the origin instead of failing.
- `find_device` and `find_footprint` fall back to the first search hit without saying so in the report.
- SSRF surface: `dataStrId` is accepted as any `http(s)://` URL, GET redirects are followed across origins, and `transport::open` still allows loopback while `KELVIN_OFFLINE=1`.

Repaired after that audit (theme-check and SSRF):
- `theme-check` is 0 problems and `cargo checks` reports 0 of 10 failed: the fallback category tree and the sample rows carry English names, the expander is `+`/`-`, the page number and the LCSC number are full ink, the category row has a press state, and the panel's headless `recv` and grid spacing are in the theme budgets.
- The parts fetcher now sends `public_only`, and `request` keeps that flag on every redirect hop, so a redirect to a private or loopback address is refused. `doc_source` accepts an absolute address only on `lceda.cn` or `easyeda.com` over https, and a uuid from the server must look like a path part before it enters the URL.
- `find_device` and `find_footprint` no longer import the first search hit when nothing matches; they refuse and name the closest one.
- Still open: the ASCII reader drops records it does not map and ignores `BOTTOMLAYERSHAPE`; `len_of_value` returns 0 for a malformed number; a GET redirect to another public host is still followed (without credentials).

ASCII PcbDoc reader, repaired and then marked:
- `BOTTOMLAYERSHAPE` now fills `botshape` (it was copied from the top shape). `botsize` still equals `topsize`: the ASCII format is not known here to carry a separate bottom size, so it stays as it was.
- Every record kind the reader does not map is counted and written to the import log, so a dropped `Fill`, `ComponentBody`, `Dimension` or `NetClass` is visible instead of silent. They are still not read.
- A length the reader cannot parse is written to the import log and read as 0, so a broken `LOCATION.X` no longer lands the part at the origin without a word. It is a logged 0, not a refused file: a hard error would need `Result` through all 31 length call sites and there is no KiCad oracle for the format.
- unverified: none of the three was checked against a board exported by LCEDA; no such board exists in this tree, so they are read from the code only.

Owner's decision of 2026-12-27: the raised test counts (`crates/app` 452, `crates/engine` 2226) stand. No test was added in either repair, so `test-bar` is unmoved.

## Greptile on PR #177 (2026-12-27)

The review named commit `f8b7453c3`; the branch is now past it. Eleven findings, each checked against
the code:

- Already fixed before the review landed: the `MAINCONTOURVERTEXCOUNT` allocation (capped at 4096), and
  `test-count.txt` (the owner approved the raised lines).
- Fixed in this pass:
  - A `PADMODE=2` pad has a full stack whose inner-layer lands are not read; the import log says so now.
  - `free_footprint_name` returning `Written::Kept` is honoured, so the footprint file is not written
    again and saved silkscreen, mask or model edits survive a re-import. Both import paths.
  - A kept symbol keeps its own `Footprint` link; the report names the link it kept instead of silently
    replacing a custom assignment.
  - A search, a source switch or a category click no longer drops a running import (which lost its
    reply, so the library was never reloaded); the panel refuses those while importing.
  - A query change resets `page` and `cursor`.
  - `canvas/wheel.rs`: the Shift axis swap is skipped when Shift is the horizontal-pan modifier.
  - `shell/parts_panel/view.rs`: the search field uses `space::ROW_H` and `space::ROW_PAD`.
  - Preview model files carry a hash of the model URI, so two parts whose model shares a title no
    longer overwrite each other.
- Deferred, with its reason: the preview job still fetches the 3D model before it returns, so a cold
  cache holds every tile. Moving that into the click job needs an engine call that fetches a model on
  its own and a panel that fills the 3D tab from it; neither side has a test, so it waits for the
  polish phase instead of being changed blind.
