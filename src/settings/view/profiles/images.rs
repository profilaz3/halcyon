//! Compiled thumbnail pixels are paged in on demand. Each image keeps a stable renderer ID.
use cosmic::widget::image::Handle;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/gallery.rs"));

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

#[cfg(test)]
mod tests {
    use super::*;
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
