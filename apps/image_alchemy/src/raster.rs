use crate::model::{Board, Edit, Effect, Rect, Source};
use image::{
    Rgba, RgbaImage,
    imageops::{self, FilterType},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Quality {
    Draft,
    Preview,
    Export,
}

pub fn compose(board: &Board, quality: Quality, before: bool) -> RgbaImage {
    let (w, h) = board.size;
    let scale = match quality {
        Quality::Draft => (480.0 / w.max(h) as f64).min(1.),
        Quality::Preview => (1200.0 / w.max(h) as f64).min(1.),
        Quality::Export => 1.,
    };
    let scaled = |n: u32| (n as f64 * scale).round() as u32;
    let size = (scaled(w).max(1), scaled(h).max(1));
    let mut out = RgbaImage::from_pixel(size.0, size.1, Rgba(board.background));
    for (r, slot) in board.rects().into_iter().zip(&board.slots) {
        let Some(src) = &slot.source else { continue };
        let r = if slot.edit.contain {
            contained(r, src, &slot.edit)
        } else {
            r
        };
        let x = scaled(r.x);
        let y = scaled(r.y);
        let (width, height) = (scaled(r.x + r.w) - x, scaled(r.y + r.h) - y);
        if width == 0 || height == 0 {
            continue;
        }
        let mut tile = frame(src, &slot.edit, r, width, height, quality);
        if !before {
            develop(&mut tile, &slot.edit);
        }
        if board.background[3] == 0 {
            imageops::replace(&mut out, &tile, x.into(), y.into());
        } else {
            imageops::overlay(&mut out, &tile, x.into(), y.into());
        }
    }
    out
}

fn contained(mut rect: Rect, src: &Source, edit: &Edit) -> Rect {
    let (mut w, mut h) = src.full.dimensions();
    if edit.turns % 2 == 1 {
        std::mem::swap(&mut w, &mut h);
    }
    let scale = (rect.w as f64 / w as f64).min(rect.h as f64 / h as f64);
    let width = (w as f64 * scale).round() as u32;
    let height = (h as f64 * scale).round() as u32;
    rect.x += (rect.w - width) / 2;
    rect.y += (rect.h - height) / 2;
    rect.w = width.max(1).min(rect.w);
    rect.h = height.max(1).min(rect.h);
    rect
}

// Crop before scaling. Convert display-space pan into unrotated source coordinates.
fn frame(src: &Source, e: &Edit, r: Rect, mut w: u32, mut h: u32, quality: Quality) -> RgbaImage {
    let input = if quality != Quality::Export {
        src.small.as_ref().unwrap_or(&src.full)
    } else {
        &src.full
    };
    let (sw, sh) = input.dimensions();
    let [mut dx, mut dy] = e.offset;
    if e.mirror {
        dx = -dx;
    }
    if e.flip {
        dy = -dy;
    }
    let mut ratio = r.w as f32 / r.h as f32;
    for _ in 0..e.turns {
        (dx, dy) = (dy, -dx);
        std::mem::swap(&mut w, &mut h);
        ratio = 1. / ratio;
    }
    let zoom = 1. + e.zoom as f32 / 100.;
    let (mut cw, mut ch) = (sw as f32 / zoom, sh as f32 / zoom);
    if !e.stretch && !e.contain {
        cw = cw.min(ch * ratio);
        ch = ch.min(cw / ratio);
    }
    let (cw, ch) = (
        (cw.round() as u32).clamp(1, sw),
        (ch.round() as u32).clamp(1, sh),
    );
    let x = ((sw - cw) as f32 * (1. - dx) * 0.5).round() as u32;
    let y = ((sh - ch) as f32 * (1. - dy) * 0.5).round() as u32;
    let view = imageops::crop_imm(input, x, y, cw, ch);
    let filter = match quality {
        Quality::Draft => FilterType::Nearest,
        Quality::Preview => FilterType::Triangle,
        Quality::Export => FilterType::Lanczos3,
    };
    let mut result = imageops::resize(&*view, w, h, filter);
    result = match e.turns {
        1 => imageops::rotate90(&result),
        2 => imageops::rotate180(&result),
        3 => imageops::rotate270(&result),
        _ => result,
    };
    if e.mirror {
        imageops::flip_horizontal_in_place(&mut result);
    }
    if e.flip {
        imageops::flip_vertical_in_place(&mut result);
    }
    result
}

fn byte(v: f32) -> u8 {
    v.round().clamp(0., 255.) as u8
}
fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
fn rgb(p: &Rgba<u8>) -> [f32; 3] {
    [p[0] as f32, p[1] as f32, p[2] as f32]
}

pub fn histogram(img: &RgbaImage) -> [u32; 256] {
    let mut bins = [0; 256];
    for p in img.pixels().filter(|p| p[3] != 0) {
        bins[byte(luma(rgb(p))) as usize] += 1;
    }
    bins
}
fn equalize(img: &mut RgbaImage) {
    let mut bins = histogram(img);
    let min = bins.iter().copied().find(|&v| v > 0).unwrap_or(0);
    let max = bins.iter().sum::<u32>();
    if max == min {
        return;
    }
    let mut sum = 0;
    for v in &mut bins {
        sum += *v;
        *v = (sum.saturating_sub(min) as f32 * 255. / (max - min) as f32).round() as u32;
    }
    for p in img.pixels_mut() {
        let y = byte(luma(rgb(p)));
        let delta = bins[y as usize] as i16 - i16::from(y);
        for c in &mut p.0[..3] {
            *c = (i16::from(*c) + delta).clamp(0, 255) as u8;
        }
    }
}

fn neighborhood(img: &mut RgbaImage, effect: Effect) {
    use Effect::*;
    let src = img.clone();
    let (w, h) = img.dimensions();
    for (x, y, p) in img.enumerate_pixels_mut() {
        let mut samples = [[0.; 3]; 9];
        for (i, s) in samples.iter_mut().enumerate() {
            let ix = (x + i as u32 % 3).saturating_sub(1).min(w - 1);
            let iy = (y + i as u32 / 3).saturating_sub(1).min(h - 1);
            *s = rgb(src.get_pixel(ix, iy));
        }
        for c in 0..3 {
            let mut v = samples.map(|p| p[c]);
            let lap = 4. * v[4] - v[1] - v[3] - v[5] - v[7];
            p[c] = byte(match effect {
                Sharpen => v[4] + lap,
                Laplace => lap.abs(),
                Mean => v.iter().sum::<f32>() / 9.,
                Median => {
                    v.sort_unstable_by(f32::total_cmp);
                    v[4]
                }
                Emboss => 128. - 2. * v[0] - v[1] - v[3] + v[5] + v[7] + 2. * v[8],
                Sobel => {
                    let gx = v[2] + 2. * v[5] + v[8] - v[0] - 2. * v[3] - v[6];
                    let gy = v[6] + 2. * v[7] + v[8] - v[0] - 2. * v[1] - v[2];
                    gx.hypot(gy)
                }
                Bilateral => {
                    let mut weight = 0.;
                    let mut sum = 0.;
                    for (i, s) in v.iter().enumerate() {
                        let k = (-(s - v[4]).powi(2) / 3200.).exp()
                            * [1., 2., 1., 2., 4., 2., 1., 2., 1.][i];
                        weight += k;
                        sum += k * s;
                    }
                    sum / weight
                }
                _ => unreachable!(),
            });
        }
    }
}

// Reproducible noise keeps undo, project reload and repeated exports stable.
fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 9) as f32 + 0.5) / 8388608.
}

pub(super) fn develop(img: &mut RgbaImage, e: &Edit) {
    use Effect::*;
    match e.effect {
        Equalize => equalize(img),
        Gaussian => *img = imageops::blur(img, 2.),
        Sharpen | Laplace | Mean | Median | Emboss | Sobel | Bilateral => {
            neighborhood(img, e.effect)
        }
        _ => {}
    }
    if e.tone == [0; 9]
        && e.grain == 0
        && e.vignette == 0
        && matches!(
            e.effect,
            Natural
                | Gaussian
                | Sharpen
                | Laplace
                | Mean
                | Median
                | Emboss
                | Sobel
                | Bilateral
                | Equalize
        )
    {
        return;
    }
    let [
        exposure,
        brightness,
        contrast,
        high,
        low,
        sat,
        warm,
        gamma,
        tint,
    ] = e.tone.map(|v| v as f32 / 100.);
    let gain = (2. * exposure).exp2();
    let curve: [f32; 256] = std::array::from_fn(|i| 255. * (i as f32 / 255.).powf((-gamma).exp2()));
    let (w, h) = img.dimensions();
    let mut seed = 0x45abcd_u32;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let u = random(&mut seed);
        let noise = u - 0.5;
        let texture = match e.effect {
            NormalNoise => {
                24. * (-2. * u.ln()).sqrt() * (std::f32::consts::TAU * random(&mut seed)).cos()
            }
            Rayleigh => 18. * (-2. * u.ln()).sqrt(),
            LaplaceNoise => -16. * noise.signum() * (1. - 2. * noise.abs()).ln(),
            ExpNoise => -18. * u.ln(),
            Poisson => {
                let mut product = u;
                let mut count = 0.;
                while product > (-4_f32).exp() {
                    product *= random(&mut seed);
                    count += 1.;
                }
                (count - 4.) * 12.
            }
            _ => 0.,
        };
        let mut color = rgb(p);
        let lum = luma(color);
        let t = lum / 255.;
        let light = brightness * 100. + high * 100. * t * t + low * 100. * (1. - t).powi(2);
        let radius = ((2. * x as f32 + 1.) / w as f32 - 1.).powi(2)
            + ((2. * y as f32 + 1.) / h as f32 - 1.).powi(2);
        let edges = (1. - radius * e.vignette as f32 / 150.).max(0.);
        for (i, v) in color.iter_mut().enumerate() {
            let balance = [
                warm * 45. + tint * 16.,
                -tint * 32.,
                -warm * 45. + tint * 16.,
            ][i];
            let value = (((*v + (*v - lum) * sat) * gain - 128.) * (1. + contrast)
                + 128.
                + balance
                + light)
                .clamp(0., 255.);
            *v = curve[byte(value) as usize];
        }
        let y = luma(color);
        for (i, v) in color.into_iter().enumerate() {
            let value = match e.effect {
                Mono => y,
                Sepia => y * [1.16, 1., 0.78][i],
                Negative => 255. - v,
                Posterize => (v / 51.).round() * 51.,
                Solarize if v > 127. => 255. - v,
                Log => 255. * v.ln_1p() / 256_f32.ln(),
                Power => v * v / 255.,
                Exponential => 255. * (v / 255.).exp_m1() / 1_f32.exp_m1(),
                SCurve => (1.5 * v - 64.).clamp(0., 255.),
                SaltPepper if noise.abs() > 0.46 => {
                    if noise > 0. {
                        255.
                    } else {
                        0.
                    }
                }
                Salt if noise > 0.46 => 255.,
                Pepper if noise > 0.46 => 0.,
                Speckle => v * (1. + noise * 0.65),
                _ => v,
            };
            p[i] = byte(value * edges + noise * e.grain as f32 + texture);
        }
    }
}
