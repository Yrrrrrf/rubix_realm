use super::*;
use image::{Rgba, RgbaImage, imageops};

pub(super) fn texture(mut pixels: RgbaImage) -> Arc<RenderImage> {
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

// An original, offline sample doubles as the welcome illustration.
pub(super) fn dusk(width: u32) -> RgbaImage {
    let h = width * 2 / 3;
    let blend = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
    };
    let mut seed = 42u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / u32::MAX as f32 - 0.5
    };
    RgbaImage::from_fn(width, h, |i, j| {
        let x = i as f32 / width as f32;
        let y = j as f32 / h as f32;
        let ripple = (y * 700.).sin() * 0.016 + (y * 318.).cos() * 0.03;
        let water = y > 0.68;
        let u = if water {
            x + ripple + noise() * 0.035
        } else {
            x
        };
        let v = if water { 1.36 - y + ripple * 0.32 } else { y };
        let sun = ((u - 0.46) * 1.5).hypot(v - 0.27);
        let sky = blend([58., 65., 127.], [241., 125., 125.], v * 2.4);
        let mut color = blend(
            sky,
            [255., 198., 120.],
            (v - 0.35) * 3. + (0.45 - sun).max(0.),
        );
        if sun < 0.107 {
            color = [255., 242., 187.];
        }
        for (k, paint) in [
            [183., 92., 116.],
            [124., 77., 125.],
            [56., 64., 108.],
            [24., 45., 78.],
        ]
        .into_iter()
        .enumerate()
        {
            let t = k as f32;
            let z = u * 7.2 + t * 2.1;
            let ridge = 0.35
                + t * 0.09
                + 0.125 * (z * 0.8 - 0.9).sin()
                + 0.038 * (z * 2.6).sin()
                + 0.012 * (z * 7.).cos()
                + 0.004 * (z * 19.).sin();
            if v > ridge {
                color = paint;
            }
        }
        if water {
            color = blend(color, [27., 88., 113.], 0.32 + (y - 0.68) * 1.4);
            if (u - 0.46).abs() < noise() * 0.22 && ripple > 0.002 {
                color = blend(color, [255., 203., 140.], 0.78);
            }
        }
        if y > 0.95 - (x * 6.4 + 1.4).cos() * 0.09 - 0.015 * (x * 27.).sin() {
            color = [14., 27., 52.];
        }
        let grain = noise() * 9.;
        let [r, g, b] = color.map(|v| (v + grain) as u8);
        Rgba([r, g, b, 255])
    })
}

pub(super) struct Gallery {
    source: Arc<Source>,
    pub tiles: Vec<Arc<RenderImage>>,
    pub tone: [i16; 9],
}

impl Gallery {
    fn build(source: Arc<Source>) -> Self {
        let src = source.small.as_ref().unwrap_or(&source.full);
        let (w, h) = src.dimensions();
        let cw = w.min(h * 3 / 2).max(1);
        let ch = h.min(w * 2 / 3).max(1);
        let crop = imageops::crop_imm(src, (w - cw) / 2, (h - ch) / 2, cw, ch);
        let thumb = imageops::thumbnail(&*crop, 108, 72);
        let tiles = EFFECTS
            .iter()
            .map(|&effect| {
                let mut tile = thumb.clone();
                raster::develop(
                    &mut tile,
                    &Edit {
                        effect,
                        ..Default::default()
                    },
                );
                texture(tile)
            })
            .collect();
        let bins = raster::histogram(&imageops::thumbnail(src, 128, 128));
        let tone = auto_tone(&bins);
        Self {
            source,
            tiles,
            tone,
        }
    }
}

pub(super) fn auto_tone(bins: &[u32; 256]) -> [i16; 9] {
    let count = bins.iter().sum::<u32>();
    let mut tone = [0; 9];
    if count == 0 {
        return tone;
    }
    let percentile = |percent: u32| {
        let mut sum = 0;
        bins.iter()
            .position(|&n| {
                sum += n;
                sum * 100 >= count * percent
            })
            .unwrap_or(255) as i16
    };
    let (dark, mid, light) = (percentile(3), percentile(50), percentile(97));
    tone[1] = ((125 - mid) / 3).clamp(-24, 24);
    tone[2] = ((205 - (light - dark)) / 3).clamp(0, 28);
    tone[3] = (210 - light).clamp(-20, 8);
    tone[4] = (32 - dark).clamp(-6, 20);
    tone[5] = 8;
    tone
}

impl Editor {
    pub(super) fn welcome(&self) -> bool {
        self.state().revision == 0
            && self.state().board.empty()
            && self.state().board.layout == Layout::Single
            && self.state().board.size == Board::default().size
    }
    pub(super) fn gallery(&self) -> Option<&Gallery> {
        let src = self.slot().source.as_ref()?;
        self.gallery
            .as_ref()
            .filter(|g| Arc::ptr_eq(src, &g.source))
    }
    pub(super) fn update_gallery(&mut self, cx: &mut Context<Self>) {
        if self.gallery().is_some() || self.gallery_busy {
            return;
        }
        if let Some(old) = self.gallery.take() {
            for tile in old.tiles {
                cx.drop_image(tile, None);
            }
        }
        let Some(src) = self.slot().source.clone() else {
            return;
        };
        self.gallery_busy = true;
        let task = cx.background_spawn(async move { Gallery::build(src) });
        cx.spawn(async move |this, cx| {
            let gallery = task.await;
            _ = this.update(cx, |s, cx| {
                s.gallery_busy = false;
                s.gallery = Some(gallery);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn sample(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.status = "Preparing sample…".into();
        let task = cx.background_spawn(async move { Slot::new("Dusk.png".into(), dusk(1200)) });
        cx.spawn(async move |this, cx| {
            let slot = task.await;
            _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.import_images(vec![slot], false);
                cx.notify();
            });
        })
        .detach();
    }
}
