//! Static wallpaper finishes. Each visible card keeps just its most recent
//! vector mask. Resizing or changing the palette invalidates that mask, while
//! updates to the text, clock and sensor readings leave it alone.
use crate::config::Palette;
use crate::desktop_theme::{Family, Finish, bytes, luminance};
use crate::drawer::Widget;
use cosmic::Renderer;
use cosmic::iced::advanced::{
    Renderer as _, renderer,
    svg::{Handle, Renderer as _, Svg},
};
use cosmic::iced::{Border, Color, Rectangle, Shadow};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub finish: Finish,
    pub palette: Palette,
    pub widget: Option<Widget>,
    pub shadow: Shadow,
}

#[derive(Default)]
pub(super) struct Cache(RefCell<Option<(Frame, [f32; 2], Handle)>>);

pub(crate) fn rgb(c: Color) -> String {
    let [r, g, b] = bytes(c);
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Frame {
    pub(super) fn draw(
        self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        viewport: &Rectangle,
        cache: &Cache,
    ) {
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let [w, h] = [bounds.width, bounds.height];
        if w < 2. || h < 2. {
            return;
        }
        let mut cached = cache.0.borrow_mut();
        if cached
            .as_ref()
            .is_none_or(|(paint, size, _)| *paint != self || *size != [w, h])
        {
            *cached = Some((
                self,
                [w, h],
                Handle::from_memory(self.svg(w, h).into_bytes()),
            ));
        }
        if self.palette.background.a > 0. && self.shadow.color.a > 0. {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius: self.finish.radius.into(),
                        ..Default::default()
                    },
                    shadow: self.shadow,
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
        }
        if let Some((_, _, handle)) = cached.as_ref() {
            renderer.draw_svg(Svg::new(handle.clone()), bounds, clip);
        }
    }

    /// Choose the strongest highlight that still leaves the foreground,
    /// auxiliary labels and accent readable at the selected opacity.
    fn wash(&self, ink: Color, share: f32) -> Color {
        let p = self.palette;
        let base = p.background;
        let tint = |amount| Color {
            a: base.a,
            ..crate::widget_style::blend(ink, base, amount)
        };
        let valid = |c| {
            [p.foreground, p.muted, p.accent]
                .into_iter()
                .all(|i| crate::widget_style::worst_ratio(i, c, base.a) >= 4.5)
        };
        if valid(tint(share)) {
            return tint(share);
        }
        let (mut low, mut high) = (0., share);
        for _ in 0..7 {
            let mid = (low + high) * 0.5;
            if valid(tint(mid)) {
                low = mid;
            } else {
                high = mid;
            }
        }
        tint(low)
    }

    pub(crate) fn svg(&self, width: f32, height: f32) -> String {
        let p = self.palette;
        let f = self.finish;
        let t = f.strength;
        let [x, y] = f.focus.map(|n| (n * 100.).clamp(2., 98.));
        let base = rgb(p.background);
        let ink = rgb(p.foreground);
        let a = rgb(p.accent);
        let b = rgb(f.second);
        let (mut start, mut end) = (base.clone(), base.clone());
        let mut rim = a.clone();
        let mut detail = String::new();
        let mut defs = String::new();
        let mut stroke = f.family.spec().border_width;
        let mut edge = f.edge;
        let mut radial = false;
        let (w, h) = (width, height);
        let r = f.radius.min(w.min(h) * 0.5);
        let alpha = p.background.a;
        let paper = luminance(p.foreground) < 0.4;
        if alpha == 0. {
            // Keep the outline open on all four sides. The feather goes
            // underneath the text, including the smallest labels.
            let veil = if paper { Color::WHITE } else { Color::BLACK };
            let shade = rgb(crate::widget_style::blend(p.accent, veil, 0.22 * t));
            return format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><defs>
              <linearGradient id="veil"><stop stop-color="{shade}" stop-opacity="0"/><stop offset=".07" stop-color="{shade}" stop-opacity=".5"/><stop offset=".5" stop-color="{shade}" stop-opacity=".58"/><stop offset=".93" stop-color="{shade}" stop-opacity=".5"/><stop offset="1" stop-color="{shade}" stop-opacity="0"/></linearGradient>
              <linearGradient id="fade" x2="0" y2="1"><stop stop-color="white" stop-opacity="0"/><stop offset=".1" stop-color="white"/><stop offset=".9" stop-color="white"/><stop offset="1" stop-color="white" stop-opacity="0"/></linearGradient>
              <mask id="soften"><rect width="{w}" height="{h}" fill="url(#fade)"/></mask>
            </defs><rect width="{w}" height="{h}" rx="{r}" mask="url(#soften)" fill="url(#veil)"/></svg>"#
            );
        }
        let wash = |color, amount| rgb(self.wash(color, amount));
        match f.family {
            Family::Ink => {
                radial = true;
                start = wash(p.accent, 0.04 + 0.23 * t);
                end = wash(Color::BLACK, 0.23);
                rim = wash(Color::WHITE, 0.32);
                edge *= 0.68;
            }
            Family::Mist => {
                start = wash(Color::WHITE, 0.91);
                end = wash(p.accent, 0.17 * t);
                rim = rgb(Color::WHITE);
                edge *= 0.92;
            }
            Family::Edge => {
                start = wash(Color::WHITE, 0.037);
                let rail = wash(Color::WHITE, 0.12);
                defs = format!(
                    r#"<linearGradient id="edge" x1="{x}%" y1="{y}%" x2="{}%" y2="{}%">
                  <stop stop-color="{a}" stop-opacity="{}"/><stop offset=".45" stop-color="{rail}"/>
                  <stop offset=".75" stop-color="{rail}"/><stop offset="1" stop-color="{b}" stop-opacity="{}"/>
                </linearGradient>"#,
                    100. - x,
                    100. - y,
                    0.26 + t * 0.74,
                    0.16 + t * 0.84
                );
                rim = "url(#edge)".into();
            }
            Family::Orbit => {
                radial = true;
                start = wash(p.accent, 0.055 + 0.12 * t);
                end = wash(Color::BLACK, 0.16);
                if w > 16. && h > 16. {
                    detail = format!(
                        r#"<rect x="3.5" y="3.5" width="{}" height="{}" rx="{}" fill="none" stroke="{a}" stroke-opacity="{}"/>"#,
                        w - 7.,
                        h - 7.,
                        (r - 3.5).max(0.),
                        0.12 * edge
                    );
                }
                edge *= 0.6;
            }
            Family::Aurora => {
                start = wash(p.accent, 0.05 + t * 0.34);
                end = wash(f.second, 0.03 + t * 0.32);
                defs = format!(
                    r#"<linearGradient id="edge" x2="100%" y2="76%"><stop stop-color="{a}"/><stop offset=".48" stop-color="{a}" stop-opacity=".12"/><stop offset="1" stop-color="{b}"/></linearGradient>
                  <radialGradient id="arc" r="95%" cx="110%" cy="122%"><stop offset=".5" stop-color="{b}" stop-opacity="0"/><stop offset=".78" stop-color="{a}" stop-opacity="{}"/><stop offset="1" stop-color="{a}" stop-opacity="0"/></radialGradient>"#,
                    0.19 * t
                );
                let flip = if self.widget == Some(Widget::Weather) {
                    format!("translate({w} 0) scale(-1 1)")
                } else {
                    String::new()
                };
                detail = format!(
                    r#"<rect width="{w}" height="{h}" rx="{r}" transform="{flip}" fill="url(#arc)"/>"#
                );
                rim = "url(#edge)".into();
                stroke = 1.35;
            }
            Family::Signal | Family::Folio => {
                let led = f.family == Family::Signal;
                let pitch = if led { 6 } else { 4 };
                let dot = if led { 0.62 } else { 0.4 };
                let amount = if led { 0.13 } else { 0.085 };
                let print = if led { &a } else { &ink };
                start = wash(
                    if led { p.accent } else { Color::WHITE },
                    if led { 0.095 * t } else { 0.31 },
                );
                end = wash(
                    if led { Color::BLACK } else { f.second },
                    if led { 0.2 } else { 0.14 * t },
                );
                defs = format!(
                    r#"<pattern id="dots" width="{pitch}" height="{pitch}" patternUnits="userSpaceOnUse">
                    <circle cx="1.5" cy="1.5" r="{dot}" fill="{print}" fill-opacity="{amount}"/></pattern>"#
                );
                detail = format!(r#"<rect width="{w}" height="{h}" rx="{r}" fill="url(#dots)"/>"#);
                if led && w > 55. {
                    detail.push_str(&format!(r#"<rect x="18" y="0" width="32" height="2.4" rx="1" fill="{a}" opacity="{edge}"/>"#));
                } else if !led && w > 20. && h > 20. {
                    let d = w - 5.;
                    let y = h - 4.;
                    detail.push_str(&format!(r#"<path d="M5 {y} H{d} M5 {} H{d}" stroke="{ink}" stroke-width=".7" opacity="{}"/>"#,y+2.,0.5*edge));
                }
                edge *= 0.68;
            }
            Family::Soda => {
                let pigment = match self.widget {
                    Some(Widget::Weather | Widget::Music | Widget::Focus | Widget::Github) => {
                        let mut lch = crate::desktop_theme::tone::lch(bytes(f.second));
                        lch.l = 0.86;
                        lch.h += 82_f32.to_radians();
                        crate::desktop_theme::tone::color(crate::desktop_theme::tone::rgb(lch))
                    }
                    Some(Widget::Devbox | Widget::Notes | Widget::Folder | Widget::Calendar) => {
                        Color::from_rgb8(255, 247, 228)
                    }
                    _ => {
                        let mut lch = crate::desktop_theme::tone::lch(bytes(p.accent));
                        lch.l = 0.86;
                        crate::desktop_theme::tone::color(crate::desktop_theme::tone::rgb(lch))
                    }
                };
                start = wash(pigment, t);
                end = start.clone();
                rim = ink;
                if w > 18. && h > 18. && edge > 0. {
                    // A surface ends at its card bounds. Reserve the offset
                    // inside those bounds so none of the shadow is clipped.
                    let offset = 3. * edge;
                    let inset = stroke * 0.5;
                    let rw = w - offset - stroke;
                    let rh = h - offset - stroke;
                    let corner = (r - inset).max(0.);
                    return format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">
                        <mask id="outside"><rect width="{w}" height="{h}" fill="white"/><rect x="{inset}" y="{inset}" width="{rw}" height="{rh}" rx="{corner}" fill="black"/></mask>
                        <rect x="{offset}" y="{offset}" width="{}" height="{}" rx="{r}" fill="{rim}" opacity="{}" mask="url(#outside)"/>
                        <rect x="{inset}" y="{inset}" width="{rw}" height="{rh}" rx="{corner}" fill="{start}" fill-opacity="{alpha}" stroke="{rim}" stroke-width="{stroke}" stroke-opacity="{edge}"/></svg>"#,
                        w - offset,
                        h - offset,
                        edge * alpha
                    );
                }
            }
            Family::Air => {
                start = wash(Color::WHITE, 0.4);
            }
            _ => {}
        }
        let gradient = if radial {
            format!(
                r#"<radialGradient id="base" cx="{x}%" cy="{y}%" r="96%"><stop stop-color="{start}"/><stop offset=".75" stop-color="{base}"/><stop offset="1" stop-color="{end}"/></radialGradient>"#
            )
        } else {
            let middle = if f.family == Family::Soda {
                &start
            } else {
                &base
            };
            let (x, y) = if (x - 50.).abs() + (y - 50.).abs() < 18. {
                (8., 0.)
            } else {
                (x, y)
            };
            format!(
                r#"<linearGradient id="base" x1="{x}%" y1="{y}%" x2="{}%" y2="{}%"><stop stop-color="{start}"/><stop offset=".6" stop-color="{middle}"/><stop offset="1" stop-color="{end}"/></linearGradient>"#,
                100. - x,
                100. - y
            )
        };
        let inset = stroke / 2.;
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><defs>{gradient}{defs}</defs>
            <g opacity="{alpha}"><rect width="{w}" height="{h}" rx="{r}" fill="url(#base)"/>{detail}</g>
            <rect x="{inset}" y="{inset}" width="{}" height="{}" rx="{}" fill="none" stroke="{rim}" stroke-width="{stroke}" stroke-opacity="{edge}"/></svg>"#,
            (w - stroke).max(0.),
            (h - stroke).max(0.),
            (r - inset).max(0.)
        )
    }
}
