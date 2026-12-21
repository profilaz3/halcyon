//! The picture is a suggestion. It never replaces an existing background
//! as a side effect of selecting a style.
use super::*;

pub const DEFAULT_TINT: u8 = 65;

impl Family {
    pub const FEATURED: [Self; 9] = [
        Self::Orbit,
        Self::Ink,
        Self::Aurora,
        Self::Mist,
        Self::Signal,
        Self::Folio,
        Self::Edge,
        Self::Soda,
        Self::Air,
    ];

    pub fn picture(self) -> Option<&'static str> {
        Some(match self {
            Self::Ink | Self::Orbit => "eclipse",
            Self::Mist | Self::Folio => "treeline",
            Self::Edge | Self::Air => "sunwake",
            Self::Aurora => "halcyon-night",
            Self::Signal => "b-side",
            Self::Soda => "lemon-coast",
            _ => return None,
        })
    }
}

/// Computed on the wallpaper worker. Never stored in a shared look or used
/// to take ownership of the system color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lighting {
    pub stamp: u64,
    pub accent: Option<[u8; 3]>,
    pub second: Option<[u8; 3]>,
    pub focus: Option<[u8; 2]>,
}

/// Inputs shared by the card painter and the selected widget's artwork.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    pub family: Family,
    pub strength: f32,
    pub radius: f32,
    pub edge: f32,
    pub second: Color,
    pub focus: [f32; 2],
}

impl Finish {
    pub(super) fn resolve(a: Appearance, seed: [u8; 3], light: Option<Lighting>) -> Option<Self> {
        let family = a.family?;
        family.picture()?;
        if a.contrast_assist {
            return None;
        }
        let t = f32::from(a.widget_tint.min(100)) / 100.;
        let light = light.filter(|l| a.wallpaper_colors && l.accent == Some(seed));
        let hue = tone::lch(seed);
        let second = light.and_then(|l| l.second).unwrap_or_else(|| {
            // A monochromatic scene has no second peak. Give it a related
            // highlight, without inventing a hue for a neutral custom color.
            let turn: f32 = match family {
                Family::Aurora => 92.,
                Family::Soda => 147.,
                Family::Folio => -78.,
                Family::Orbit => -48.,
                _ => 26.,
            };
            tone::rgb(Lch {
                l: 0.84,
                c: hue.c.min(0.128),
                h: hue.h + turn.to_radians(),
            })
        });
        Some(Self {
            family,
            strength: t,
            radius: f32::from(a.corner_radius.min(32)),
            edge: f32::from(a.border_opacity.min(50)) / 50.,
            second: tone::color(second),
            focus: light
                .and_then(|l| l.focus)
                .map_or([0.18, 0.06], |xy| xy.map(|n| f32::from(n) / 100.)),
        })
    }
}

/// Scale saturation around the shipped setting, keeping the endpoint
/// neutral and preserving perceptual lightness and native color ownership.
pub(super) fn card_tint(surface: [u8; 3], strength: u8) -> [u8; 3] {
    if strength == DEFAULT_TINT {
        return surface;
    }
    let lch = tone::lch(surface);
    tone::rgb(Lch {
        c: lch.c * f32::from(strength.min(100)) / f32::from(DEFAULT_TINT),
        ..lch
    })
}

pub(super) const INK: StyleSpec = StyleSpec {
    id: "ink",
    title: "Ink",
    description: "Deep ink, lit from one side",
    accent: [140, 175, 255],
    surface: (0.234, 0.37, 0.052, (0., 0.)),
    geometry: (99, 17, 22),
    shadow: Shadow::Soft,
    bar: BarSpec {
        opacity: 0.97,
        radius: 17,
        padding: 8,
        spacing: 6,
        island_gap: 11,
        floating: true,
        glass_floor: 90,
    },
    wallpaper: ([3, 9, 32], [41, 71, 136]),
    ..SOFT
};

pub(super) const MIST: StyleSpec = StyleSpec {
    id: "mist",
    title: "Mist",
    description: "Pearl highlights on pale glass",
    accent: [129, 194, 158],
    surface: (0.946, 0.37, 0.049, (0., 0.)),
    geometry: (99, 17, 32),
    shadow: Shadow::Soft,
    clock: SOFT.clock,
    bar: BarSpec {
        opacity: 0.97,
        radius: 16,
        padding: 8,
        spacing: 6,
        island_gap: 12,
        floating: true,
        glass_floor: 90,
    },
    wallpaper: ([53, 85, 76], [149, 172, 152]),
    ..PAPER
};

pub(super) const EDGE: StyleSpec = StyleSpec {
    id: "edge",
    title: "Edge",
    description: "Fine color around graphite",
    accent: [247, 149, 81],
    surface: (0.216, 0.075, 0.012, (0., 0.)),
    geometry: (100, 14, 47),
    shadow: Shadow::Soft,
    border_width: 1.5,
    bar: BarSpec {
        opacity: 0.99,
        radius: 12,
        padding: 7,
        spacing: 6,
        island_gap: 10,
        floating: true,
        glass_floor: 92,
    },
    wallpaper: ([249, 175, 119], [111, 73, 55]),
    ..SOFT
};

pub(super) const ORBIT: StyleSpec = StyleSpec {
    id: "orbit",
    title: "Orbit",
    description: "A watch dial and ring gauges",
    accent: [140, 175, 255],
    surface: (0.193, 0.39, 0.055, (0., 0.)),
    geometry: (97, 30, 35),
    shadow: Shadow::Soft,
    clock: FontSpec {
        weight: Weight::Light,
        ..SOFT.clock
    },
    bar: BarSpec {
        opacity: 0.92,
        radius: 28,
        padding: 8,
        spacing: 8,
        island_gap: 14,
        floating: true,
        glass_floor: 86,
    },
    wallpaper: ([3, 5, 25], [23, 58, 133]),
    ..SOFT
};

pub(super) const AURORA: StyleSpec = StyleSpec {
    id: "aurora",
    title: "Aurora",
    description: "Two tones of luminous glass",
    accent: [155, 174, 238],
    surface: (0.237, 0.47, 0.068, (0., 0.)),
    geometry: (94, 23, 40),
    shadow: Shadow::Soft,
    clock: FontSpec {
        weight: Weight::Normal,
        ..SOFT.clock
    },
    bar: BarSpec {
        opacity: 0.93,
        radius: 22,
        padding: 8,
        spacing: 7,
        island_gap: 14,
        floating: true,
        glass_floor: 88,
    },
    wallpaper: ([17, 28, 62], [142, 86, 116]),
    ..SOFT
};

pub(super) const SIGNAL: StyleSpec = StyleSpec {
    id: "signal",
    title: "Signal",
    description: "LED clock and segmented meters",
    accent: [255, 137, 135],
    surface: (0.207, 0.22, 0.034, (0., 0.)),
    geometry: (100, 6, 26),
    body: FontSpec {
        names: &["JetBrains Mono", "DejaVu Sans Mono"],
        generic: Generic::Mono,
        weight: Weight::Normal,
    },
    clock: FontSpec {
        names: &["DejaVu Sans Mono"],
        generic: Generic::Mono,
        weight: Weight::Bold,
    },
    shadow: Shadow::Soft,
    bar: BarSpec {
        opacity: 0.98,
        radius: 6,
        padding: 6,
        spacing: 5,
        island_gap: 8,
        floating: true,
        glass_floor: 93,
    },
    wallpaper: ([26, 3, 10], [131, 13, 20]),
    ..SOFT
};

pub(super) const FOLIO: StyleSpec = StyleSpec {
    id: "folio",
    title: "Folio Print",
    description: "Warm paper and printed ink",
    accent: [129, 194, 158],
    surface: (0.955, 0.12, 0.023, (0.006, 0.021)),
    geometry: (100, 5, 25),
    shadow: Shadow::Soft,
    clock: FontSpec {
        names: &["Noto Serif", "DejaVu Serif"],
        ..PAPER.clock
    },
    bar: BarSpec {
        opacity: 1.,
        radius: 6,
        padding: 7,
        spacing: 6,
        island_gap: 11,
        floating: true,
        glass_floor: 94,
    },
    wallpaper: ([33, 61, 48], [128, 151, 131]),
    ..PAPER
};

pub(super) const SODA: StyleSpec = StyleSpec {
    id: "soda",
    title: "Soda",
    description: "Candy colors and bold outlines",
    accent: [124, 196, 152],
    surface: (0.933, 0.49, 0.057, (0., 0.)),
    geometry: (100, 21, 50),
    border_width: 2.5,
    // The sticker draws its own offset edge inside the widget bounds.
    shadow: Shadow::None,
    body: FontSpec {
        weight: Weight::Bold,
        ..SOFT.body
    },
    clock: FontSpec {
        weight: Weight::Black,
        ..SOFT.clock
    },
    bar: BarSpec {
        opacity: 1.,
        radius: 17,
        padding: 8,
        spacing: 8,
        island_gap: 13,
        floating: true,
        glass_floor: 95,
    },
    wallpaper: ([191, 232, 201], [17, 153, 192]),
    ..PAPER
};

pub(super) const AIR: StyleSpec = StyleSpec {
    id: "air",
    title: "Air",
    description: "Open type over the wallpaper",
    accent: [247, 149, 81],
    surface: (0.951, 0.28, 0.045, (0., 0.)),
    geometry: (95, 26, 0),
    transparent: true,
    clock: FontSpec {
        weight: Weight::Light,
        ..SOFT.clock
    },
    bar: BarSpec {
        opacity: 0.72,
        radius: 26,
        padding: 8,
        spacing: 7,
        island_gap: 15,
        floating: true,
        glass_floor: 55,
    },
    wallpaper: ([255, 210, 159], [233, 125, 70]),
    ..PAPER
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_preserves_the_default_and_changes_only_surface_chroma() {
        for family in Family::ALL {
            let surface = family.card_surface(family.accent());
            assert_eq!(card_tint(surface, DEFAULT_TINT), surface);
            let [r, g, b] = card_tint(surface, 0);
            assert!(r.abs_diff(g) <= 1 && r.abs_diff(b) <= 1, "{family:?}");
            let mut last = 0.;
            for n in [0, 30, DEFAULT_TINT, 85, 100] {
                let shade = tone::lch(card_tint(surface, n));
                assert!(shade.c + 0.004 >= last, "{family:?} at {n}");
                assert!((shade.l - tone::lch(surface).l).abs() < 0.008);
                last = shade.c;
            }
            assert_eq!(card_tint(surface, 255), card_tint(surface, 100));
        }
    }

    #[test]
    fn light_follows_the_selected_picture_and_cannot_recolor_a_fixed_accent() {
        let mut config = Config::default();
        let accent = Family::Aurora.accent();
        let warm = [235, 138, 112];
        config.appearance.family = Some(Family::Aurora);
        config.appearance.accent = Some(accent);
        config.appearance.wallpaper_colors = true;
        let original = config.theme_roles().unwrap().finish.unwrap();
        let lighting = Lighting {
            stamp: 1,
            focus: Some([80, 35]),
            second: Some(warm),
            accent: Some(accent),
        };
        config.wallpaper_lighting = Some(lighting);
        let lit = config.theme_roles().unwrap().finish.unwrap();
        assert_eq!(lit.focus, [0.80, 0.35]);
        assert_eq!(lit.second, tone::color(warm));
        assert_ne!(lit, original);
        config.wallpaper_lighting = Some(Lighting {
            accent: Some([189, 238, 203]),
            ..lighting
        });
        assert_eq!(config.theme_roles().unwrap().finish, Some(original));
        config.wallpaper_lighting = Some(lighting);
        config.appearance.wallpaper_colors = false;
        assert_eq!(config.theme_roles().unwrap().finish, Some(original));
        config.appearance.contrast_assist = true;
        assert!(config.theme_roles().unwrap().finish.is_none());
    }
}
