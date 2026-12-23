//! A random walk through Settings: clicks, keys, scrolling, page changes and
//! resizing on one window that keeps its widget state between frames, as a
//! real one does. Nothing a person can click or type may stop the program.
//!
//! The walk is repeatable: a failure names its seed and its last steps.
//! `HALCYON_WALK_SEED` and `HALCYON_WALK_STEPS` choose a longer one.
use super::*;
use crate::native_test::Native;
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};
use std::collections::VecDeque;

const SIZES: [Size; 3] = [
    Size::new(1180.0, 820.0),
    Size::new(854.0, 480.0),
    Size::new(480.0, 700.0),
];

struct Random(u64);
impl Random {
    fn below(&mut self, limit: usize) -> usize {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % limit
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

struct Walk {
    app: Settings,
    native: Native,
    random: Random,
    pointer: Point,
}

impl Walk {
    /// Work a message starts outside the window is dropped, never run.
    fn send(&mut self, event: Event) {
        let (messages, _) = self
            .native
            .event(self.app.settings_view(), event, self.pointer);
        for message in messages {
            drop(self.app.update(message));
        }
    }
    fn key(&mut self, key: keyboard::Key, text: Option<&str>) {
        for pressed in [true, false] {
            let physical_key =
                keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified);
            let location = keyboard::Location::Standard;
            let modifiers = keyboard::Modifiers::empty();
            self.send(Event::Keyboard(if pressed {
                keyboard::Event::KeyPressed {
                    key: key.clone(),
                    modified_key: key.clone(),
                    physical_key,
                    location,
                    modifiers,
                    text: text.map(Into::into),
                    repeat: false,
                }
            } else {
                keyboard::Event::KeyReleased {
                    key: key.clone(),
                    modified_key: key.clone(),
                    physical_key,
                    location,
                    modifiers,
                }
            }));
        }
    }
    fn click(&mut self, at: Point) {
        self.pointer = at;
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            self.send(Event::Mouse(event));
        }
    }
    fn step(&mut self) -> String {
        let size = self.native.size;
        match self.random.below(100) {
            // Any control on screen.
            0..60 => {
                let window = Rectangle::with_size(size);
                let stops: Vec<_> = self
                    .native
                    .focus_stops(self.app.settings_view())
                    .into_iter()
                    .filter(|stop| window.contains(stop.center()))
                    .collect();
                if stops.is_empty() {
                    return "nothing to click".into();
                }
                let at = stops[self.random.below(stops.len())].center();
                self.click(at);
                format!("click control {at:?}")
            }
            // Anywhere, for what isn't focusable.
            60..70 => {
                let at = Point::new(
                    self.random.below(size.width as usize) as f32,
                    self.random.below(size.height as usize) as f32,
                );
                self.click(at);
                format!("click {at:?}")
            }
            70..80 => {
                let y = self.random.below(1200) as f32 - 600.0;
                self.send(Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: 0.0, y },
                }));
                format!("scroll {y}")
            }
            80..90 => {
                let keys = [
                    Named::Tab,
                    Named::Enter,
                    Named::Escape,
                    Named::ArrowDown,
                    Named::ArrowUp,
                    Named::ArrowLeft,
                    Named::ArrowRight,
                    Named::Backspace,
                    Named::Home,
                    Named::End,
                ];
                let key = keys[self.random.below(keys.len())];
                self.key(keyboard::Key::Named(key), None);
                format!("key {key:?}")
            }
            90..93 => {
                let text = ["a", "7", "-", "é", "🙂", " "][self.random.below(6)];
                self.key(keyboard::Key::Character(text.into()), Some(text));
                format!("type {text}")
            }
            93..98 => {
                let page = Page::ALL[self.random.below(Page::ALL.len())];
                drop(self.app.update(Message::Page(page)));
                format!("open {}", page.key())
            }
            _ => {
                self.native.size = SIZES[self.random.below(SIZES.len())];
                format!("resize {:?}", self.native.size)
            }
        }
    }
}

#[test]
fn a_random_walk_through_settings_never_panics() {
    const TEST: &str = "HALCYON_WALK_TEST";
    let seed = number("HALCYON_WALK_SEED", 1);
    if std::env::var_os(TEST).is_none() {
        let fixture = crate::test_env::TempPath::new("settings-walk");
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        crate::test_env::configure(&mut command, &fixture);
        let result = command
            .args([
                "--exact",
                "settings::wander_tests::a_random_walk_through_settings_never_panics",
                "--nocapture",
            ])
            .env(TEST, "1")
            .env("GSETTINGS_BACKEND", "memory")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    crate::test_env::assert_isolated();
    let (app, _) = Settings::init(Core::default(), Page::Home);
    let mut walk = Walk {
        app,
        native: Native::new(SIZES[0]),
        random: Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        pointer: Point::ORIGIN,
    };
    let mut last = VecDeque::new();
    for step in 0..number("HALCYON_WALK_STEPS", 200) {
        let page = walk.app.page;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let done = walk.step();
            // Every frame is laid out and drawn before the next event.
            let _ = walk
                .native
                .render(walk.app.settings_view(), &cosmic::Theme::dark());
            done
        }));
        match result {
            Ok(done) => {
                last.push_back(format!("{step} on {}: {done}", page.key()));
                if last.len() > 12 {
                    last.pop_front();
                }
            }
            Err(panic) => {
                eprintln!("seed {seed}, step {step} on {}, after:", page.key());
                for line in &last {
                    eprintln!("  {line}");
                }
                std::panic::resume_unwind(panic);
            }
        }
    }
}
