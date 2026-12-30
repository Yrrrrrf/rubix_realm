# GWA GPUI

A minimal GWA variant: Rust all the way, rendered by [GPUI](https://github.com/zed-industries/gpui/tree/v0.3.0/crates/gpui)
(Zed's standalone UI framework), using crates.io `0.3.0`.

## Run

Keep the [Sonar](apps/sonar/README.md) and dtp checkouts beside this repository. Cargo resolves `../sonar` and `../dtp` as local dependencies for this workspace.

```sh
nix develop
just run            # interactive app picker (gum / sk / fzf)
just run showcase   # the GPUI tour
just run rubik      # the 3D Rubik's Cube
just run bezier     # the Bézier drawing canvas
just run canvas     # the shared viewport demo
just run canvas3d   # the 3D viewport with orbit camera and gyroscope
just run lab        # the 3D math & physics lab (orrery, waves, chaos, solids)
just run graph      # the knowledge graph and Markdown explorer
just run image_alchemy  # photo editor and collage studio
just run sonar       # acoustic modem, silent simulator and live audio
```

Without Nix: install Rustup, Just, pkg-config, CMake, Clang, and the development
packages for fontconfig, freetype, libxkbcommon, Wayland, libxcb, libX11,
OpenSSL, ALSA, and Vulkan.

| Command | Result |
| --- | --- |
| `just run [app]` | Run an app (`minimal`, `showcase`, `rubik`, `bezier`, `canvas`, `canvas3d`, `lab`, `graph`, `image_alchemy`, `sonar`), or open an interactive picker when omitted |
| `just fmt` | Format |
| `just check` | Format check and Clippy, warnings are errors |
| `just test` | Domain tests and headless UI tests |
| `just build` | Optimized binaries in `target/release/` |
| `just cycle` | Check, test, build |

## Where each thing is written once

| Path | Owns |
| --- | --- |
| `Cargo.toml` | Version, edition, authors, GPUI version, lints, profiles |
| `apps/*/Cargo.toml` | Each app's name and description |
| `assets/` | Fonts, font license, logo, icon |
| `sdk/core/` | Counter behavior, colors and limits, UI copy. No GPUI dependency |
| `sdk/ui/` | Window setup, focus and zoom keys, assets, shared components |
| `apps/minimal/` | The starter screen and its tests |
| `apps/showcase/` | The tour; `channels.rs` is its navigation table, `pages/` one file per channel |
| `apps/rubik/` | The 3×3×3 puzzle, 3D viewport, and notation and matrix controls |
| `apps/bezier/` | Variable-degree Bézier chains and drawing controls |
| `apps/canvas/` | Shared camera, pointer routing, clipping, grid, and viewport demo |
| `apps/canvas3d/` | Shared 3D viewport, orbit/pan/zoom camera, gyroscope gizmo, and shaded scene |
| `apps/lab/` | Interactive 3D lab built on `gwa-canvas3d` (orrery, wave surface, Lorenz chaos, Platonic solids) |
| `apps/graph/` | Knowledge graph, force simulation, and read-only Markdown index |
| [`apps/image_alchemy/`](apps/image_alchemy/README.md) | Non-destructive image editor, collage layouts, project files and export |
| [`apps/sonar/`](apps/sonar/README.md) | Sonar acoustic modem with real-time waveforms, frequency history and live messaging |

For another app, add a package under `apps/` and register it in the workspace.

## Showcase

A Discord-inspired layout: server rail, channel list, page, and the APIs used on
that page (hidden in narrow windows). It covers text, boxes, graphics, motion,
buttons, drag and drop, a chat text field, virtualized rows, async tasks,
overlays, and system calls.

GPUI provides primitives, not a widget kit: the buttons and the chat field are
built here. The field has no cursor movement or selection. Menus, notifications,
credentials and accessibility roles are not demonstrated.

## Rubik

Drag the cube to orbit it. In **Algorithm**, enter a sequence such as
`R U R' U R U2 R'` and press Enter or **Play**. Notation supports `R L U D F B`,
`M E S`, `x y z`, and wide turns such as `Rw` or `r`, with `'` and `2` suffixes.
With the viewport focused, a letter applies a face turn, slice, or rotation.
Hold Shift for the inverse. **Stop** keeps the moves that finished.
Click **Shuffle** in either tab to start from a fresh scramble. This cancels
any moves still playing and keeps the current view.

Open **Algorithms** for the four Fridrich (CFOP) stages. In **Cross**, choose
any of the six center colors. **Solve cross** rotates the chosen center to D
and aligns its four edges with the side centers. The default is yellow.
**F2L** includes front-right pair inserts, **OLL** orients the last layer, and
**PLL** moves its oriented pieces into place. Each case shows its move sequence
and when to use it. Select a case to keep its affected cubies highlighted in
violet through playback. Hover another case for a temporary preview. Gold
marks the next or current turn in both the notation and the viewport.

Click **Practice case** to load the selected case's setup. **Retry** restores
that setup. Use **Step** for one move, **Slow** for half-speed playback, or
**Apply** to play the algorithm on the current cube. After a step, **Play rest**
continues from the highlighted move. **Undo** restores the cube before the
last action, such as one keyboard turn or one whole **Apply**. Practice,
Retry, Shuffle, and Reset cube start a new undo history.

Click **Solve** for Cross → F2L → OLL → PLL using the selected cross color.
Practice setups and the stage solve buttons use that same color. In a stage
tab, **Solve F2L**, **Solve OLL**, or **Solve PLL** runs just
that stage once the earlier stage is complete. The transcript lists each
algorithm and its setup and alignment turns. **Pause**, **Step**, **Slow**, and
**Play** let you follow the highlighted move at your own pace. Pause keeps
the moves that finished and resumes at the next uncommitted move.

`cube/cfop/` holds the shared catalog and stage planners. F2L tries its named
inserts and searches pair triggers when needed. OLL and PLL use the catalog's
two-look cases. `controls/algorithms/` presents the library, and
`controls/solution.rs` shows the transcript. `cube/practice.rs` builds practice
setups, `cube/playback.rs` owns timing and undo, and `viewport/` draws highlights.

The **Affine matrix** editor accepts four values in each of the first three
rows. The fourth row is `0 0 0 1`. For example, change the first row to
`1 0 0 0.75` and press **Apply** to translate the cube on X. The matrix acts
before the orbit rotation. **Reset view** restores both. **Reset cube** solves
the puzzle. The shared 50–200% UI zoom works while either editor is focused.

## Bézier

The canvas starts with 3 control points per segment. Place the start and
handle, then move the mouse to see a thin preview with the pointer as its
endpoint. The third click commits the quadratic curve. The next segment
starts with the same endpoint and tangent, so moving the mouse previews it
immediately. Each click then adds another quadratic segment. Use **Degree**
to select degrees 2–15, corresponding to 3–16 control points. Higher degrees
take extra clicks for their remaining handles. Changes made mid-segment apply
to the following segment. Press `C` or click **Reset** to clear the canvas and
keep the selected degree.

## Graph

Run `just run graph` to explore 54 workspace topics. Hover to highlight
connections. Click a node to inspect incoming and outgoing links. Click any
link in the inspector to center that topic. Press `/` to search, then Enter
to jump to the first match or Escape to clear the query.

Drag a node to move it, or press `P` to pin the selected node. Drag the
background or scroll to pan. Pinch or Ctrl/Cmd+scroll to zoom at the pointer.
Use `F` to fit, `T` for labels, Space to pause or resume, and `R` to restart
the simulation. Select a node and scroll over **Neighborhood depth** or click a number.
**0** shows all nodes, **1** shows the selected node and its direct neighbors,
and **2** or **3** follows links that many steps in either direction.
Press `L` to toggle the local graph. **Global** or **0** restores the previous camera. Local and global views share positions and pins.

**Open folder** reads a snapshot of UTF-8 Markdown files. It follows
`[[wikilinks]]`, including headings and display aliases, and relative
`[links](note.md)`. Missing targets appear as hollow nodes. Colors repeat
by top-level folder. Hidden entries, symlinks inside the folder, `target`,
and `node_modules` are skipped. A nested `SKILL.md` uses its parent
directory as its display name. Reopen the folder to refresh, or choose
**Demo** to return to the example. Neither notes nor positions are saved.

The pairwise simulation targets small collections. Imports are limited to
512 nodes including unresolved links and 32 MiB of Markdown. A failed
import keeps the previous graph open.

## Scope

- Desktop only. GPUI at this tag has no Android backend.
- The app root owns the state and passes a handle down; there is no global state.
- Tab and Shift+Tab move between buttons; Enter or Space activates.
- Ctrl (Cmd on macOS) with `=` or `+` zooms in, `-` zooms out, `0` resets: 10%
  steps from 50% to 200%. Write sizes with `dp()` so they scale; `px` does not.

## Minimal and showcase validation (2 December 2026, NixOS x86_64, Rust 1.100.0)

- Format, Clippy, 15 tests (3 domain, 4 minimal, 8 showcase), release build.
- Offscreen renders of the minimal app and of every showcase channel were
  inspected.
- Both release binaries start with `ZED_HEADLESS=1`.

Not checked: a visible window with real mouse and keyboard, input method
composition, the system prompt, file dialog, links, second window, window
decorations under your compositor, X11, macOS, Windows.

## Known differences from a CSS version

- No letter spacing.
- Zed's `[patch.crates-io]` overrides do not apply to downstream projects.
