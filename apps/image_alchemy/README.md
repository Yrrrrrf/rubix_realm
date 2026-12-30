# Image Alchemy

A Rust and GPUI 0.3.0 photo and collage editor. The Python project and its assets are optional. Run from the repository root.

```sh
just run image_alchemy
cargo run --locked -p image_alchemy -- photo.jpg
cargo run --locked -p image_alchemy -- left.png right.png portrait.jpg
cargo run --locked -p image_alchemy -- Studio.alchemy
```

## Start here

Click **Try a sample** to experiment with an editable landscape, or open a photo. Select several photos at once to build a collage. The first image on a fresh single-photo board sets the output resolution. **Open** uses a new tab when you have work in progress.

### Edit a photo

1. Choose **Auto tone** for a starting point based on the selected photo’s light distribution. Adjust the sliders, then click any numeric value to reset just that slider.
2. **Effects** previews each filter on a small crop of the original photo. Each cell has one filter plus its own adjustments. **Reset look** clears both while keeping the framing.
3. Toggle **Before** to compare without filters and adjustments. **Focus** hides the side panels and selection outlines. Press Esc to return.
4. **History** lets you revisit the last 40 edits per tab. Editing after undo starts a new branch and clears redo.

### Build a collage

- Choose a starter layout or switch among all 11 layouts from the left panel. A smaller layout hides surplus images. Switching back restores them.
- Click or drop files onto an empty cell to fill consecutive empty cells. Dropping onto a filled cell opens a separate tab. Select **Replace** to change just one photo. **Move** swaps neighboring cells along with their edits.
- **Fill** crops the photo, **Fit photo** shows the entire frame, and **Stretch** changes proportions to fill the cell. Adjust **Crop zoom** and drag to reframe. **Copy look to all images** keeps individual crops and rotations.
- On narrow windows, use **Layout** and **Edit** to switch panels. The **Help** button opens the quick guide.

### Save and share

- **Resize** keeps proportions by default. Type a new width or height, or choose a square, portrait, story or HD preset. Press Enter or choose **Apply size**.
- **Save project** writes the current recipe and lossless PNG copies of every decoded original, including hidden slots, to a portable `.alchemy` file. Undo history lasts for the session.
- **Export** renders the visible layout from the originals. Select PNG, JPEG, WebP, TIFF or BMP and choose a location. The suggested filename includes the selected extension. Changing that extension changes the output format. JPEG flattens transparency onto white. Selection outlines, the grid and empty-cell markers stay out of exports.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O / Ctrl+R | Open files / remove selected image |
| Ctrl+S / Ctrl+Shift+S | Export image / save project |
| Ctrl+N / Ctrl+W / Ctrl+1…9 | New tab / close tab / switch tab |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| B / V | Toggle before view / focus mode |
| F1 / Esc | Quick guide / return to editing |
| F / 0 | Fit board / 100% |
| + / − / Ctrl+wheel | Zoom canvas |
| Ctrl++ / Ctrl+− / Ctrl+0 | Scale or reset the interface |

Use Cmd on macOS. On Linux, file dialogs use the desktop portal.

## Rendering and limits

The editor works in 8-bit RGBA and applies EXIF orientation on import. Animated images open as a single frame. Camera metadata and color profiles are not preserved. The limit is 48 megapixels per image or canvas and 16,384 pixels per side. Large projects can consume substantial RAM.

The histogram and hover color readout sample the preview, capped at 1,200 pixels on its long edge. A smaller draft renders during drags. Fine texture, grain and pixel-based effects may differ at export resolution. Use a release build for large files.

Run `cargo test --locked -p image_alchemy` for layout, pixel, file and headless GPUI interaction tests.
