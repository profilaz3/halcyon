//! Browse Looks over the current window. Nothing changes until one is applied.
use super::*;
use crate::automation::ProfileRef;
use crate::desktop::profiles::{self, SourceLook, themes};
use crate::transition::easing::{Curve, Segment};
use cosmic::iced::keyboard::{Key, key::Named};
use cosmic::widget::{button, image::Handle};

const TRAVEL: Duration = Duration::from_millis(260);
/// Size and opacity of a cover by its distance from the middle. The widths
/// always add up to `SPAN`, so the row keeps its length while it moves.
const SCALE: [f32; 4] = [1., 0.62, 0.4, 0.];
const FADE: [f32; 4] = [1., 0.72, 0.36, 0.];
const SPAN: f32 = 3.04;
/// Two covers either side of the middle, and the one on its way in.
const SLOTS: usize = 6;
pub(super) const MIDDLE: usize = 2;
const GAP: f32 = 20.;
const MARGIN: f32 = 64.;

#[derive(Clone, Debug)]
pub struct Choice {
    look: ProfileRef,
    pub(super) name: String,
    cover: Option<Handle>,
}

pub(super) struct Switcher {
    pub id: window::Id,
    pub output: Option<crate::displays::WlOutput>,
    pub size: [f32; 2],
    pub(super) choices: Vec<Choice>,
    /// A place on an endless row. `index` folds it onto `choices`.
    pub(super) at: i32,
    travel: Option<Segment>,
    started: Instant,
    entering: bool,
}

fn between(steps: &[f32; 4], distance: f32) -> f32 {
    let at = distance.abs().min(3.);
    let low = (at as usize).min(2);
    steps[low] + (steps[low + 1] - steps[low]) * (at - low as f32)
}

impl Switcher {
    fn index(&self, at: i32) -> usize {
        at.rem_euclid(self.choices.len().max(1) as i32) as usize
    }
    pub(super) fn selected(&self) -> Option<&Choice> {
        self.choices.get(self.index(self.at))
    }
    pub(super) fn position(&self, now: Instant) -> f32 {
        self.travel.map_or(self.at as f32, |travel| travel.at(now))
    }
    pub(super) fn go(&mut self, to: i32, animate: bool, now: Instant) {
        let from = self.position(now);
        self.at = to;
        self.travel = animate.then(|| Segment::new(from, to as f32, now, TRAVEL, Curve::Reflow));
    }
    /// The nearest place that shows `index`, in either direction.
    fn nearest(&self, index: usize) -> i32 {
        let count = self.choices.len().max(1) as i32;
        let ahead = (index as i32 - self.at).rem_euclid(count);
        self.at
            + if ahead > count / 2 {
                ahead - count
            } else {
                ahead
            }
    }
    pub(super) fn active(&self) -> bool {
        self.entering || self.travel.is_some()
    }
    pub(super) fn advance(&mut self, now: Instant) {
        self.entering &= now.saturating_duration_since(self.started) < motion::PEEK;
        self.travel = self.travel.filter(|travel| travel.active(now));
    }
}

/// The starter themes, in gallery order. Pure data, with compiled covers.
fn starters() -> Vec<Choice> {
    profiles::STARTER_THEMES
        .into_iter()
        .filter_map(profiles::preset)
        .map(|preset| Choice {
            look: ProfileRef::Preset(preset.id.into()),
            cover: crate::settings::starter_cover(preset.id),
            name: preset.profile.name,
        })
        .collect()
}

/// Blocking: reads the library and decodes each saved picture once.
fn saved() -> Vec<Choice> {
    let Ok(store) = crate::desktop::DesktopStore::from_env() else {
        return Vec::new();
    };
    let Ok(entries) = profiles::ProfileLibrary::new(&store).list() else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter_map(|entry| {
            let profile = entry.profile.ok()?;
            let source = profile
                .wallpaper
                .as_ref()
                .and_then(|w| w.background.as_ref())
                .and_then(|b| b.source.as_ref());
            let cover = match source {
                Some(SourceLook::Bundled(name)) => crate::settings::bundled_cover(name),
                Some(SourceLook::Image(path)) => {
                    match crate::desktop::wallpaper::media::scene_preview(path) {
                        crate::desktop::wallpaper::media::Preview::Ready(p) => {
                            Some(Handle::from_rgba(p.width, p.height, p.rgba))
                        }
                        crate::desktop::wallpaper::media::Preview::None(_) => None,
                    }
                }
                _ => None,
            };
            Some(Choice {
                look: ProfileRef::Saved(entry.id.as_str().into()),
                name: profile.name,
                cover,
            })
        })
        .collect()
}

impl Cards {
    pub(super) fn close_look_switcher(&mut self) -> Task<Message> {
        self.look_switcher
            .take()
            .map_or_else(Task::none, |s| edge::destroy(s.id))
    }

    pub(super) fn toggle_look_switcher(&mut self) -> Task<Message> {
        if self.look_switcher.is_some() {
            return self.close_look_switcher();
        }
        if self.rain.lifecycle.locked || self.rain.lifecycle.sleeping {
            return Task::none();
        }
        let close_peek = self.close_peek();
        let id = window::Id::unique();
        let output = self
            .edge
            .menu_output
            .as_ref()
            .or(self.selected_output.as_ref());
        let size = output
            .and_then(|o| o.info.logical_size)
            .map_or(self.screen_size, |(w, h)| [w as f32, h as f32]);
        let target = output.map_or_else(
            || SctkLayerSurfaceSettings::default().output,
            |o| IcedOutput::Output(o.handle.clone()),
        );
        let choices = starters();
        // Start at the theme whose style and color are in use, if any.
        let at = profiles::STARTER_THEMES
            .into_iter()
            .filter_map(profiles::preset)
            .position(|preset| {
                themes::family(&preset.profile) == self.config.appearance.family
                    && themes::LookColor::of(&preset.profile)
                        == Some(themes::LookColor::applied(&self.config.appearance))
            })
            .unwrap_or(0) as i32;
        self.look_switcher = Some(Switcher {
            id,
            output: output.map(|o| o.handle.clone()),
            size,
            choices,
            at,
            travel: None,
            started: Instant::now(),
            entering: self.config.settings_animations,
        });
        self.sidebar.hide();
        Task::batch([
            close_peek,
            get_layer_surface(SctkLayerSurfaceSettings {
                id,
                output: target,
                layer: Layer::Overlay,
                anchor: Anchor::LEFT | Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM,
                size: Some((Some(0), Some(0))),
                exclusive_zone: -1,
                keyboard_interactivity: KeyboardInteractivity::Exclusive,
                namespace: "halcyon-look-switcher".into(),
                ..Default::default()
            }),
            cosmic::task::future(async move {
                let saved = tokio::task::spawn_blocking(saved).await.unwrap_or_default();
                Message::LookSwitcherSaved(id, saved)
            }),
        ])
    }

    pub(super) fn look_switcher_saved(&mut self, id: window::Id, saved: Vec<Choice>) {
        if let Some(s) = self.look_switcher.as_mut().filter(|s| s.id == id)
            && !saved.is_empty()
        {
            // Fold the place first: a longer row would map it elsewhere.
            s.at = s.index(s.at) as i32;
            s.travel = None;
            s.choices.extend(saved);
        }
    }

    /// Bring a cover to the middle, or apply the one already there.
    pub(super) fn look_switcher_press(&mut self, at: i32) -> Task<Message> {
        let animate = self.config.settings_animations;
        let Some(s) = &mut self.look_switcher else {
            return Task::none();
        };
        if s.at != at {
            s.go(at, animate, Instant::now());
            return Task::none();
        }
        let Some(choice) = s.selected().cloned() else {
            return Task::none();
        };
        let close = self.close_look_switcher();
        Task::batch([
            close,
            self.update(Message::ApplyLook(choice.look, choice.name)),
        ])
    }

    pub(super) fn look_switcher_key(&mut self, key: Key, back: bool) -> Task<Message> {
        let animate = self.config.settings_animations;
        let Some(s) = &mut self.look_switcher else {
            return Task::none();
        };
        let to = match key {
            Key::Named(Named::Escape) => return self.close_look_switcher(),
            Key::Named(Named::Enter) => {
                let at = s.at;
                return self.look_switcher_press(at);
            }
            Key::Named(Named::Tab) => {
                return Self::step_controls("look-switcher".into(), back);
            }
            Key::Named(Named::ArrowRight | Named::ArrowDown) => s.at + 1,
            Key::Named(Named::ArrowLeft | Named::ArrowUp) => s.at - 1,
            Key::Named(Named::Home) => s.nearest(0),
            Key::Named(Named::End) => s.nearest(s.choices.len().saturating_sub(1)),
            _ => return Task::none(),
        };
        s.go(to, animate, Instant::now());
        Task::none()
    }

    pub(super) fn look_switcher_view<'a>(
        &'a self,
        s: &'a Switcher,
        now: Instant,
    ) -> Element<'a, Message> {
        let shown = if s.entering {
            Curve::Open.progress(now.saturating_duration_since(s.started), motion::PEEK)
        } else {
            1.
        };
        let white = |a: f32| Color { a, ..Color::WHITE };
        let position = s.position(now);
        let width = ((s.size[0] - MARGIN - 4. * GAP) / SPAN)
            .min((s.size[1] - 220.) * 16. / 9.)
            .clamp(96., 640.);
        let (mut covers, mut length) = (Vec::new(), 0.);
        // Slots are named by place and only the last one comes and goes. A row
        // leaves out zero-width children, so a spacer here would shift every
        // cover onto its neighbor's state, which panics in the button.
        let low = position.floor();
        let mut centers = [0.; SLOTS];
        for (slot, center) in centers.iter_mut().enumerate() {
            let at = low as i32 + slot as i32 - MIDDLE as i32;
            let distance = at as f32 - position;
            let scale = between(&SCALE, distance);
            let Some(choice) = s.choices.get(s.index(at)).filter(|_| scale > 0.) else {
                *center = length;
                continue;
            };
            let [w, h] = [width * scale, width * scale * 9. / 16.];
            let alpha = between(&FADE, distance) * shown;
            let gap = GAP * (scale / SCALE[2]).min(1.) * 0.5;
            let face: Element<'_, Message> = match &choice.cover {
                Some(cover) => cosmic::widget::image(cover.clone())
                    .width(w)
                    .height(h)
                    .content_fit(cosmic::iced::ContentFit::Cover)
                    .border_radius(14. * scale)
                    .opacity(alpha)
                    .into(),
                None => text::body(&choice.name)
                    .class(cosmic::theme::Text::Color(white(alpha)))
                    .into(),
            };
            // An opaque back dims a cover without showing the desktop's text
            // through it. A Look without a picture stands on a lighter one.
            let tone = if choice.cover.is_some() { 0. } else { 0.16 };
            let face = container(face).center_x(w).center_y(h).clip(true).class(
                cosmic::theme::Container::custom(move |_| cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(Color::from_rgba(tone, tone, tone, shown))),
                    border: Border {
                        radius: (14. * scale).into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
            covers.push(
                container(
                    button::custom(face)
                        .id(cosmic::widget::Id::new(format!("look-switcher-{slot}")))
                        .name(if at == s.at {
                            format!("Apply {}", choice.name)
                        } else {
                            choice.name.clone()
                        })
                        .padding(0)
                        .width(w)
                        .height(h)
                        .class(cosmic::theme::Button::Transparent)
                        .on_press(Message::LookSwitcherPress(at)),
                )
                .padding([0., gap])
                .into(),
            );
            *center = length + gap + w * 0.5;
            length += w + gap * 2.;
        }
        // Hold the moving point in the middle of the display.
        let [before, after] = [centers[MIDDLE], centers[MIDDLE + 1]];
        let shift = length - 2. * (before + (after - before) * (position - low));

        let name = s.selected().map_or("", |choice| choice.name.as_str());
        let body = column::with_children(vec![
            container(
                row::with_children(covers)
                    .align_y(Alignment::Center)
                    .height(width * 9. / 16.),
            )
            .padding(cosmic::iced::Padding {
                left: shift.max(0.),
                right: (-shift).max(0.),
                ..Default::default()
            })
            .into(),
            text::title2(name)
                .class(cosmic::theme::Text::Color(white(shown)))
                .into(),
            row::with_children(vec![
                button::standard("Cancel")
                    .on_press(Message::LookSwitcher)
                    .into(),
                button::suggested("Apply")
                    .on_press(Message::LookSwitcherPress(s.at))
                    .into(),
            ])
            .spacing(8)
            .into(),
        ])
        .spacing(18)
        .align_x(Alignment::Center);
        mouse_area(
            container(
                mouse_area(container(body).id("look-switcher")).on_press(Message::PeekInside),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.02,
                        0.025,
                        0.035,
                        0.72 * shown,
                    ))),
                    ..Default::default()
                }
            })),
        )
        .on_press(Message::LookSwitcher)
        .into()
    }
}
