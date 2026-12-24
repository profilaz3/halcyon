//! Shared preview presentation. A preview is always shown, without a
//! caption or collapse control: it is the page's picture, not a section.
use super::*;

impl Settings {
    pub(in crate::settings) fn scene_open(&self) -> bool {
        true
    }
}
