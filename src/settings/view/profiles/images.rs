//! Compiled thumbnail pixels are paged in on demand. Each image keeps a stable renderer ID.
use cosmic::widget::image::Handle;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/gallery.rs"));

/// Native stills for the starter theme covers. Decoding is deferred until displayed.
pub(super) fn starter_cover(id: &str) -> Option<Handle> {
    macro_rules! cover {
        ($name:literal) => {{
            static IMAGE: OnceLock<Handle> = OnceLock::new();
            IMAGE
                .get_or_init(|| {
                    Handle::from_bytes(
                        &include_bytes!(concat!(
                            "../../../../assets/previews/",
                            $name,
                            "-cover.jpg"
                        ))[..],
                    )
                })
                .clone()
        }};
    }
    Some(match id {
        "halcyon-wing" => cover!("halcyon-wing"),
        "sunwake" => cover!("sunwake"),
        "folio" => cover!("folio"),
        "b-side" => cover!("b-side"),
        "treeline" => cover!("treeline"),
        "eclipse" => cover!("eclipse"),
        "blue-orbit" => cover!("blue-orbit"),
        "rose-silk" => cover!("rose-silk"),
        "inkstone" => cover!("inkstone"),
        "lemon-coast" => cover!("lemon-coast"),
        "racing-orange" => cover!("racing-orange"),
        "tidal-jade" => cover!("tidal-jade"),
        "dune-paper" => cover!("dune-paper"),
        "violet-hour" => cover!("violet-hour"),
        _ => return None,
    })
}

/// A starter theme's cover for a tile this wide. The rows of small tiles draw
/// every cover at once, and decoding them all held the first frame back.
pub(super) fn starter_tile(id: &str, width: f32) -> Option<Handle> {
    const SMALL: f32 = 200.;
    if width <= SMALL {
        compiled("cover", id)
    } else {
        starter_cover(id)
    }
}

pub(super) fn look(id: &str) -> Option<Handle> {
    match id {
        "tidal" => bundled("teal"),
        "paper-studio" => bundled("rose"),
        "carbon" => bundled("graphite"),
        "rain" => bundled("halcyon-rain"),
        "snow" => bundled("halcyon-snow"),
        "fog" => bundled("halcyon-fog"),
        "spine" => bundled("halcyon-workbench"),
        "ridge" => bundled("halcyon-ridge"),
        _ => compiled("wallpaper", id),
    }
}
pub(super) fn bundled(name: &str) -> Option<Handle> {
    compiled("bundled", name)
}
pub(super) fn comparison(name: &str) -> Option<Handle> {
    compiled("compare", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starter_covers_share_native_images_at_gallery_and_detail_sizes() {
        for id in crate::desktop::profiles::STARTER_THEMES {
            let cover = starter_cover(id).unwrap();
            assert_eq!(cover.id(), starter_cover(id).unwrap().id());
            let Handle::Bytes(_, bytes) = cover else {
                panic!("expected an embedded cover for {id}")
            };
            let pixels = image::load_from_memory(&bytes).unwrap();
            assert_eq!((pixels.width(), pixels.height()), (960, 540), "{id}");
        }
        assert!(starter_cover("calm").is_none());
    }

    #[test]
    fn small_tiles_draw_starter_covers_without_decoding_them() {
        for id in crate::desktop::profiles::STARTER_THEMES {
            let tile = starter_tile(id, 140.).unwrap();
            assert_eq!(tile.id(), starter_tile(id, 200.).unwrap().id());
            let Handle::Rgba { width, height, .. } = tile else {
                panic!("expected ready pixels for {id}")
            };
            assert_eq!((width, height), (384, 216), "{id}");
            let large = starter_tile(id, 320.).unwrap();
            assert_eq!(large.id(), starter_cover(id).unwrap().id());
        }
        assert!(starter_tile("calm", 140.).is_none());
    }

    #[test]
    fn fb10_gallery_pixels_are_bounded_shared_and_cover_new_presets() {
        for id in [
            "tidal",
            "paper-studio",
            "carbon",
            "rain",
            "snow",
            "fog",
            "halcyon",
            "calm",
            "evening",
            "focus",
            "paper",
            "rose",
        ] {
            let a = look(id).unwrap();
            let b = look(id).unwrap();
            assert_eq!(a.id(), b.id());
        }
        // Tidal and Sketchbook show their own pictures, not Slow morning's
        // and Writing desk's.
        assert_eq!(look("tidal").unwrap().id(), bundled("teal").unwrap().id());
        assert_eq!(
            look("paper-studio").unwrap().id(),
            bundled("rose").unwrap().id()
        );
        assert_ne!(look("tidal").unwrap().id(), look("calm").unwrap().id());
        assert_ne!(
            look("paper-studio").unwrap().id(),
            look("paper").unwrap().id()
        );
        for (name, _) in crate::desktop::wallpaper::BUNDLED {
            assert!(bundled(name).is_some(), "{name}");
        }
        assert!(look("unknown").is_none());
    }
}
