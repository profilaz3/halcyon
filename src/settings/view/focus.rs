//! Settings adapters for the keyboard-accessible native controls.
use super::Message;
use cosmic::{Element, Theme, iced::Length};

pub(in crate::settings) use crate::control_focus::control;
pub(super) use crate::control_focus::name_from_title;

/// COSMIC's switch, taking keyboard focus wherever it is placed.
pub(in crate::settings) struct Toggler<'a> {
    toggler: cosmic::widget::Toggler<'a, Message>,
    value: bool,
    name: Option<String>,
}
pub(in crate::settings) fn toggler<'a>(value: bool) -> Toggler<'a> {
    Toggler {
        toggler: cosmic::widget::toggler(value),
        name: None,
        value,
    }
}
impl<'a> Toggler<'a> {
    /// The visible label can be in a separate column alongside the switch.
    pub(in crate::settings) fn name(self, name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..self
        }
    }
    pub(in crate::settings) fn label(self, label: &'static str) -> Self {
        Self {
            name: Some(label.into()),
            toggler: self
                .toggler
                .label(label.to_owned())
                .spacing(16)
                .text_size(14)
                .text_alignment(cosmic::iced::alignment::Horizontal::Center.into()),
            ..self
        }
    }
    pub(in crate::settings) fn on_toggle(self, message: impl Fn(bool) -> Message + 'a) -> Self {
        Self {
            toggler: self.toggler.on_toggle(message),
            ..self
        }
    }
    pub(in crate::settings) fn on_toggle_maybe(
        self,
        message: Option<impl Fn(bool) -> Message + 'a>,
    ) -> Self {
        Self {
            toggler: self.toggler.on_toggle_maybe(message),
            ..self
        }
    }
    pub(in crate::settings) fn width(self, width: impl Into<Length>) -> Self {
        Self {
            toggler: self.toggler.width(width),
            ..self
        }
    }
}
impl<'a> From<Toggler<'a>> for Element<'a, Message> {
    fn from(toggler: Toggler<'a>) -> Self {
        control(toggler.name, Some(toggler.value), toggler.toggler.into())
    }
}

/// The native slider, stepped with the arrow keys once it has focus.
pub(in crate::settings) struct Slider<'a, T>(cosmic::iced::widget::Slider<'a, T, Message, Theme>);
pub(in crate::settings) fn slider<'a, T>(
    range: std::ops::RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> Slider<'a, T>
where
    T: Copy + From<u8> + PartialOrd,
{
    Slider(cosmic::widget::slider(range, value, on_change))
}
impl<'a, T> Slider<'a, T>
where
    T: Copy + From<u8> + PartialOrd,
{
    pub(in crate::settings) fn on_release(self, message: Message) -> Self {
        Self(self.0.on_release(message))
    }
    pub(in crate::settings) fn step(self, step: impl Into<T>) -> Self {
        Self(self.0.step(step))
    }
    pub(in crate::settings) fn width(self, width: impl Into<Length>) -> Self {
        Self(self.0.width(width))
    }
    /// What a screen reader calls it, when no row title names it.
    pub(in crate::settings) fn name(self, name: impl Into<String>) -> Self {
        Self(self.0.name(name.into()))
    }
}
impl<'a, T> From<Slider<'a, T>> for Element<'a, Message>
where
    cosmic::iced::widget::Slider<'a, T, Message, Theme>: Into<Element<'a, Message>>,
{
    fn from(slider: Slider<'a, T>) -> Self {
        crate::control_focus::settings_slider(slider.0.into())
    }
}
