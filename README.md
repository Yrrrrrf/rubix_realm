# GWA GPUI

A minimal GWA variant: Rust all the way, rendered by [GPUI](https://github.com/zed-industries/zed/tree/v1.31.0/crates/gpui)
(Zed's UI framework), pinned to tag `v1.31.0`.

## Run

```sh
nix develop
just run            # the minimal app
just run showcase   # the GPUI tour
just run rubik      # the 3D Rubik's Cube
just run bezier     # the Bézier drawing canvas
```

Without Nix: install Rustup, Just, pkg-config, CMake, Clang, and the development
packages for fontconfig, freetype, libxkbcommon, Wayland, libxcb, libX11,
OpenSSL, and Vulkan.

| Command | Result |
| --- | --- |
| `just run [app]` | Run `minimal` (default), `showcase`, `rubik`, or `bezier` |
| `just fmt` | Format |
| `just check` | Format check and Clippy, warnings are errors |
| `just test` | Domain tests and headless UI tests |
| `just build` | Optimized binaries in `target/release/` |
| `just cycle` | Check, test, build |

## Where each thing is written once

| Path | Owns |
| --- | --- |
| `Cargo.toml` | Version, edition, authors, GPUI tag, lints, profiles |
| `apps/*/Cargo.toml` | Each app's name and description |
| `rust-toolchain.toml` | Compiler |
| `assets/` | Fonts, font license, logo, icon |
| `sdk/core/` | Counter behavior, colors and limits, UI copy. No GPUI dependency |
| `sdk/ui/` | Window setup, focus and zoom keys, assets, shared components |
| `apps/minimal/` | The starter screen and its tests |
| `apps/showcase/` | The tour; `channels.rs` is its navigation table, `pages/` one file per channel |
| `apps/rubik/` | The 3×3×3 puzzle, 3D viewport, and notation and matrix controls |
| `apps/bezier/` | Cubic Bézier chains, drawing canvas, and click controls |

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
