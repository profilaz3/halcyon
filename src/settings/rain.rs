use crate::drawer::Widget;
use crate::rain::{Effect, Preferences, gpu};
use cosmic::widget::image::Handle;
use std::{cell::RefCell, sync::Arc};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTab {
    #[default]
    Surface,
    Tint,
    Shape,
}

/// The card in the preview can stay the same when the user explicitly
/// switches between that card, a saved finish and the shared appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FinishTarget {
    #[default]
    Shared,
    Saved(u32),
    Individual(Widget),
}

impl FinishTarget {
    pub(super) fn saved(self) -> Option<u32> {
        match self {
            Self::Saved(id) => Some(id),
            _ => None,
        }
    }

    pub(super) fn individual(self) -> Option<Widget> {
        match self {
            Self::Individual(widget) => Some(widget),
            _ => None,
        }
    }

    pub(super) fn read(self, base: &Preferences) -> Preferences {
        let Some(widget) = self.individual() else {
            let mut sample = base.edit_finish(self.saved());
            if self.saved().is_some() {
                sample.enabled = true;
                sample.effect = Effect::Lens;
            }
            return sample;
        };
        if let Some(glass) = base.finishes.individual(widget) {
            let mut sample = base.clone();
            sample.glass = Some(glass);
            sample.enabled = true;
            sample.effect = Effect::Lens;
            sample
        } else {
            base.edit_finish(base.finishes.links.get(&widget).copied())
        }
    }

    pub(super) fn store(self, base: &Preferences, draft: Preferences) -> Preferences {
        match self {
            Self::Individual(widget) => {
                // The editor may show an enabled lens while the user's global
                // effect is rain, snow or off. Only commit the local finish.
                let mut next = base.clone();
                next.finishes.set_individual(widget, draft.glass);
                next
            }
            Self::Saved(id) => {
                if !base.finishes.entries.contains_key(&id) {
                    return base.clone();
                }
                let mut next = base.store_finish(draft, Some(id));
                next.enabled = base.enabled;
                next.effect = base.effect;
                next
            }
            Self::Shared => draft,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub preview: bool,
    pub glass_editor: bool,
    pub library_open: bool,
    pub current_finish: FinishTarget,
    pub finish_name: String,
    pub confirm_remove: bool,
    pub finish_widget: Option<crate::drawer::Widget>,
    pub glass_tab: GlassTab,
    /// The sample on the shared finish page. Always subordinate to a
    /// specific widget selected for editing. Never part of a saved finish.
    pub glass_example: Option<Widget>,
    pub lifecycle: crate::rain::lifecycle::State,
    /// The Weather widget's last reading for its city, from its cache. The
    /// Settings window never fetches weather itself.
    pub weather: Option<crate::rain::weather::Observation>,
    /// Which effect's controls show while Match the weather is on. Only
    /// this window's view: never saved, and it changes nothing that plays.
    /// `None` follows the weather's effect, else Moving effect.
    pub adjust: Option<crate::rain::Effect>,
    image: RefCell<Option<(Handle, Arc<gpu::Scene>)>>,
}
impl State {
    pub fn refresh_weather(&mut self, config: &crate::config::Config) {
        self.weather = config
            .location
            .as_ref()
            .and_then(crate::data::WeatherSnapshot::cached)
            .as_ref()
            .and_then(crate::rain::weather::Observation::from_snapshot);
    }
    pub fn scene(&self, handle: &Handle) -> Option<Arc<gpu::Scene>> {
        let mut cache = self.image.borrow_mut();
        if let Some((old, scene)) = &*cache
            && old.id() == handle.id()
        {
            return Some(scene.clone());
        }
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = handle
        else {
            return None;
        };
        let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
            width: *width,
            height: *height,
            rgba: pixels.to_vec(),
        });
        *cache = Some((handle.clone(), scene.clone()));
        Some(scene)
    }
    pub fn release_image(&self) {
        self.image.borrow_mut().take();
    }
    pub fn clear(&mut self) {
        self.preview = false;
        self.glass_editor = false;
        self.library_open = false;
        self.current_finish = FinishTarget::Shared;
        self.finish_name.clear();
        self.confirm_remove = false;
        self.finish_widget = None;
        self.glass_example = None;
        self.adjust = None;
        self.lifecycle = Default::default();
        self.image.get_mut().take();
    }
}
#[derive(Debug, Clone)]
pub enum Edit {
    OpenGlass,
    GlassTab(GlassTab),
    GlassExample(Widget),
    Library,
    OpenWidgetFinish(crate::drawer::Widget),
    SelectFinish(FinishTarget),
    FinishName(String),
    StoreFinish {
        copy: bool,
    },
    RemoveFinish,
    LinkFinish(crate::drawer::Widget, Option<u32>),
    ChooseEffect(Option<Effect>),
    Set(Preferences),
    Draft(Preferences),
    Commit,
    Preview(bool),
    /// Which effect's controls show while Match the weather is on.
    Adjust(crate::rain::Effect),
    Lifecycle(crate::rain::lifecycle::State),
}
