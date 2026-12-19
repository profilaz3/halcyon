//! Annotations use normalized coordinates. The preview and the exported
//! PNG go through the same rasterizer, at their own native resolution.
use image::RgbaImage;
use resvg::tiny_skia::{self as sk, PathBuilder, Rect};

pub const WIDTH: u32 = 498;
pub const HEIGHT: u32 = 316;
pub const LIMIT: usize = 40;
pub const COLORS: [[u8; 3]; 4] = [
    [255, 83, 85],
    [255, 202, 74],
    [69, 205, 255],
    [255, 255, 255],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Arrow,
    Frame,
    Highlight,
    Cover,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub color: [u8; 3],
}

impl Mark {
    pub fn visible(self) -> bool {
        let [x, y] = self.from;
        let [u, v] = self.to;
        match self.tool {
            Tool::Arrow => (x - u).hypot(y - v) > 0.006,
            _ => (x - u).abs() > 0.003 && (y - v).abs() > 0.003,
        }
    }
}
pub fn render(mut img: RgbaImage, marks: &[Mark]) -> Result<RgbaImage, String> {
    if marks.is_empty() {
        return Ok(img);
    }
    if marks.len() > LIMIT {
        return Err("Too many marks".into());
    }
    let (w, h) = img.dimensions();
    // Only composite pixels touched by a mark. Premultiplying and converting
    // the entire source back would damage untouched translucent pixels.
    let mut pix = sk::Pixmap::new(w, h).ok_or("Could not create image")?;
    let (w, h) = (w as f32, h as f32);
    let weight = (w.max(h) / 190.).clamp(1., 64.);
    for &mark in marks {
        if !mark.visible()
            || !mark
                .from
                .into_iter()
                .chain(mark.to)
                .all(|v| (0.0..=1.0).contains(&v))
        {
            continue;
        }
        let [x, y] = [mark.from[0] * w, mark.from[1] * h];
        let [u, v] = [mark.to[0] * w, mark.to[1] * h];
        let rect = Rect::from_ltrb(x.min(u), y.min(v), x.max(u), y.max(v));
        let stroke = sk::Stroke {
            width: weight,
            line_cap: sk::LineCap::Round,
            line_join: sk::LineJoin::Round,
            ..Default::default()
        };
        let mut paint = sk::Paint::default();
        let [r, g, b] = mark.color;
        paint.set_color_rgba8(
            r,
            g,
            b,
            if mark.tool == Tool::Highlight {
                88
            } else {
                255
            },
        );
        let t = sk::Transform::identity();
        match mark.tool {
            Tool::Arrow => {
                let len = (x - u).hypot(y - v);
                let head = (4. * weight).min(len * 0.48);
                let dx = (x - u) * head / len;
                let dy = (y - v) * head / len;
                let mut path = PathBuilder::new();
                path.move_to(x, y);
                path.line_to(u, v);
                path.move_to(u + dx - dy * 0.60, v + dy + dx * 0.60);
                path.line_to(u, v);
                path.line_to(u + dx + dy * 0.60, v + dy - dx * 0.60);
                if let Some(path) = path.finish() {
                    pix.stroke_path(&path, &paint, &stroke, t, None);
                }
            }
            Tool::Frame => {
                if let Some(rect) = rect {
                    pix.stroke_path(&PathBuilder::from_rect(rect), &paint, &stroke, t, None);
                }
            }
            Tool::Highlight => {
                if let Some(rect) = rect {
                    pix.fill_rect(rect, &paint, t, None);
                }
            }
            Tool::Cover => {
                // Full, opaque pixels, no antialiasing or hidden source layer.
                paint.anti_alias = false;
                paint.set_color_rgba8(16, 17, 21, 255);
                if let Some(rect) = Rect::from_ltrb(
                    x.min(u).floor(),
                    y.min(v).floor(),
                    x.max(u).ceil(),
                    y.max(v).ceil(),
                ) {
                    pix.fill_rect(rect, &paint, t, None);
                }
            }
        }
    }
    for (pixel, mark) in img.pixels_mut().zip(pix.pixels()) {
        if mark.alpha() != 0 {
            let color = mark.demultiply();
            image::Pixel::blend(
                pixel,
                &image::Rgba([color.red(), color.green(), color.blue(), color.alpha()]),
            );
        }
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn untouched_translucent_pixels_are_bit_exact() {
        let img = RgbaImage::from_pixel(20, 20, image::Rgba([37, 137, 228, 3]));
        let out = render(
            img.clone(),
            &[Mark {
                tool: Tool::Cover,
                from: [0.25, 0.25],
                to: [0.75, 0.75],
                color: COLORS[0],
            }],
        )
        .unwrap();
        assert_eq!(out.get_pixel(0, 0), img.get_pixel(0, 0));
        assert_eq!(out.get_pixel(10, 10).0, [16, 17, 21, 255]);
    }
    #[test]
    fn annotations_cover_the_same_region_at_both_resolutions() {
        for (w, h) in [(160, 90), (1280, 720)] {
            let input = RgbaImage::from_pixel(w, h, image::Rgba([160, 166, 173, 255]));
            for tool in [Tool::Arrow, Tool::Frame, Tool::Highlight, Tool::Cover] {
                let mark = Mark {
                    tool,
                    from: [0.75, 0.75],
                    to: [0.25, 0.25],
                    color: COLORS[0],
                };
                let out = render(input.clone(), &[mark]).unwrap();
                assert_eq!(out.get_pixel(0, 0), input.get_pixel(0, 0));
                assert_ne!(input, out);
                if tool == Tool::Cover {
                    assert_eq!(out.get_pixel(w / 2, h / 2).0, [16, 17, 21, 255]);
                }
            }
        }
    }
}
