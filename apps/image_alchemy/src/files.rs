use crate::model::{Board, Slot, Source};
use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage, imageops};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const MAGIC: &[u8] = b"Alchemy1";
const MAX_PIXELS: u64 = 48_000_000;

pub fn valid_size((w, h): (u32, u32)) -> bool {
    w > 0 && h > 0 && w.max(h) <= 16384 && u64::from(w) * u64::from(h) <= MAX_PIXELS
}

fn decode(reader: impl std::io::BufRead + Seek) -> Result<RgbaImage> {
    let mut decoder = ImageReader::new(reader)
        .with_guessed_format()?
        .into_decoder()?;
    ensure!(
        valid_size(decoder.dimensions()),
        "Image exceeds 48 MP or 16384 px per side"
    );
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

pub fn load(path: &Path) -> Result<Slot> {
    let image = decode(BufReader::new(File::open(path)?))
        .with_context(|| format!("Cannot open {}", path.display()))?;
    Ok(Slot::new(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        image,
    ))
}

pub fn project(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("alchemy"))
}

// Length-prefixed JSON recipe followed by lossless PNG originals in slot order.
// A project never references paths on the local machine.
fn write_project(board: &Board, mut out: impl Write + Seek) -> Result<()> {
    out.write_all(MAGIC)?;
    let recipe = serde_json::to_vec(board)?;
    out.write_all(&(recipe.len() as u64).to_le_bytes())?;
    out.write_all(&recipe)?;
    for slot in &board.slots {
        let mut data = std::io::Cursor::new(Vec::new());
        if let Some(src) = &slot.source {
            src.full.write_to(&mut data, ImageFormat::Png)?;
        }
        out.write_all(&data.position().to_le_bytes())?;
        out.write_all(data.get_ref())?;
    }
    Ok(())
}
fn block(input: &mut impl Read, max: u64) -> Result<Vec<u8>> {
    let mut len = [0; 8];
    input.read_exact(&mut len)?;
    let n = u64::from_le_bytes(len);
    ensure!(n <= max, "Project block too large");
    let mut bytes = Vec::new();
    input.take(n).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == n, "Incomplete project");
    Ok(bytes)
}
pub fn open_project(path: &Path) -> Result<Board> {
    let mut input = BufReader::new(File::open(path)?);
    let mut magic = [0; 8];
    input.read_exact(&mut magic)?;
    ensure!(magic == MAGIC, "Unknown project version");
    let mut board: Board = serde_json::from_slice(&block(&mut input, 1024 * 1024)?)?;
    ensure!(
        valid_size(board.size) && board.gap <= 256,
        "Invalid canvas size"
    );
    for slot in &mut board.slots {
        let e = &slot.edit;
        ensure!(
            e.turns < 4
                && e.zoom <= 400
                && e.tone.iter().all(|v| (-100..=100).contains(v))
                && e.offset.iter().all(|v| (-1.0..=1.0).contains(v))
                && e.grain <= 100
                && e.vignette <= 100,
            "Invalid edit settings"
        );
        let bytes = block(&mut input, 256 * 1024 * 1024)?;
        if !bytes.is_empty() {
            slot.source = Some(Source::new(decode(std::io::Cursor::new(bytes))?));
        }
    }
    Ok(board)
}

pub fn save(path: &Path, board: &Board, as_project: bool) -> Result<()> {
    ensure!(
        as_project == project(path),
        "Use .alchemy for projects or an image extension for export"
    );
    let mut temp = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    {
        let mut out = BufWriter::new(temp.as_file_mut());
        if as_project {
            write_project(board, &mut out)?;
        } else {
            let format = ImageFormat::from_path(path)?;
            if !matches!(
                format,
                ImageFormat::Png
                    | ImageFormat::Jpeg
                    | ImageFormat::WebP
                    | ImageFormat::Tiff
                    | ImageFormat::Bmp
            ) {
                bail!("Choose PNG, JPEG, WebP, TIFF or BMP");
            }
            let pixels = crate::raster::compose(board, crate::raster::Quality::Export, false);
            if format == ImageFormat::Jpeg {
                let mut flat =
                    RgbaImage::from_pixel(pixels.width(), pixels.height(), image::Rgba([255; 4]));
                imageops::overlay(&mut flat, &pixels, 0, 0);
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 94)
                    .encode_image(&DynamicImage::ImageRgba8(flat).into_rgb8())?;
            } else {
                pixels.write_to(&mut out, format)?;
            }
        }
        out.flush()?;
    }
    temp.persist(path)?;
    Ok(())
}
