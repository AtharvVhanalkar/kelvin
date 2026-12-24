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
      New files: parts/lceda.rs 553, core/lceda.rs 143, altium/pcb_ascii.rs 416
      lines (under 1000).
- Note: `kelvin ax query` in Shell syntax refuses queries with effects
  ("ax query only reads the open design"), so lceda searches are called through
  the MCP `do` tool/plan or the full-tools `lceda_*` tools, not `ax query`.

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
