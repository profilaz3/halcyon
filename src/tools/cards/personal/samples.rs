//! Synthetic feeds for the gallery, widget pages and test captures. Never
//! borrow local history, repository names, network details or audio clients.
use super::*;

pub(super) fn readings(widget: Widget, c: &mut Config) -> State {
    let now = Local::now();
    let day = now.date_naive();
    let mut s = State::default();
    match widget {
        Widget::Briefing => {}
        Widget::QuickLaunch => {
            use crate::widgets::desk::{Shortcut, Target};
            c.quick_launch.items = [
                ("Files", "com.system76.CosmicFiles", "system-file-manager"),
                ("Browser", "firefox", "web-browser"),
                ("Terminal", "com.system76.CosmicTerm", "utilities-terminal"),
                (
                    "Editor",
                    "com.system76.CosmicEdit",
                    "accessories-text-editor",
                ),
                ("Music", "com.system76.CosmicPlayer", "folder-music"),
                ("Photos", "com.system76.CosmicViewer", "folder-pictures"),
                ("Calendar", "org.gnome.Calendar", "org.gnome.Calendar"),
                ("Design", "folder-blue", "folder-blue"),
            ]
            .into_iter()
            .map(|(name, id, icon)| Shortcut {
                name: name.into(),
                target: Target::App {
                    id: id.into(),
                    icon: icon.into(),
                },
            })
            .collect();
        }
        Widget::Scratchpad => {
            s.pad.history.private = false;
            for note in [
                "Train tickets for Friday",
                "https://example.org/trails",
                "Pack a spare battery",
            ] {
                s.pad.history.push(clipboard::Clip::Text(note.into()));
            }
        }
        Widget::Countdown => {
            c.countdown.event = countdown::Event::new(
                "Coastal weekend",
                &(day + Duration::days(12)).to_string(),
                "",
                now - Duration::days(20),
            )
            .ok();
        }
        Widget::Habits => {
            c.habits.items = [
                "Walk outside",
                "Read a chapter",
                "Practice guitar",
                "Stretch",
            ]
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let id = index as u64 + 1;
                for n in [0, 1, 0, 1][index]..[8, 4, 12, 2][index] {
                    s.habits.history.set(id, day - Duration::days(n), true);
                }
                habits::Habit {
                    id,
                    name: name.into(),
                }
            })
            .collect();
            s.habits.loaded = true;
        }
        Widget::Storage => {
            let gb = 1_000_000_000;
            s.disk.volumes = Some(vec![
                storage::Volume {
                    name: "System disk".into(),
                    root: "/".into(),
                    total: 512 * gb,
                    free: 183 * gb + 400_000_000,
                },
                storage::Volume {
                    name: "Archive".into(),
                    root: "/media/Archive".into(),
                    total: 1_000 * gb,
                    free: 532 * gb,
                },
            ]);
        }
        Widget::Mixer => {
            use mixer::Kind::*;
            let channels = [
                (Output, "Speakers", 64, false),
                (Input, "Microphone", 38, true),
                (App, "Music", 72, false),
                (App, "Browser", 42, false),
                (Output, "Headphones", 46, false),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (kind, name, level, muted))| mixer::Channel {
                target: mixer::Target {
                    kind,
                    index: i as u32,
                    identity: name.into(),
                },
                label: name.into(),
                level,
                muted,
                default: i < 2,
            })
            .collect();
            s.audio.mix = Some(mixer::Mix { channels });
        }
        Widget::Github => {
            c.github.repository = github::Repository::new("halcyon/desktop", true).ok();
            s.github.repository = c.github.repository.clone();
            s.github.snapshot = Some(github::Snapshot {
                pulls: [
                    (126, "Refine the music player"),
                    (118, "Update translations"),
                    (102, "New glass finish"),
                ]
                .into_iter()
                .map(|(number, title)| github::Pull {
                    number,
                    title: title.into(),
                    draft: false,
                })
                .collect(),
                run: Some(github::Run {
                    id: 12,
                    name: "Build and test".into(),
                    status: github::Build::Passed,
                }),
                chart: Some(github::Activity {
                    days: [
                        2, 1, 0, 3, 8, 0, 0, 1, 2, 4, 7, 6, 0, 1, 3, 0, 6, 2, 2, 0, 0, 1, 3, 0, 7,
                        9, 4, 2, 3, 4, 8, 9, 1, 0, 0, 2, 3, 1, 3, 0, 1, 6,
                    ],
                    personal: true,
                    truncated: false,
                }),
                checked: now,
                warning: None,
            });
        }
        Widget::Clipboard => {
            c.clipboard.capture = true;
            s.clips.private = false;
            s.clips.supported = Some(true);
            for text in [
                "Walk by the lake",
                "Review notes for Friday",
                "https://example.org/design",
                "Window layout sketches",
            ] {
                s.clips.push(clipboard::Clip::Text(text.into()));
            }
        }
        Widget::Network => {
            s.traffic.latest = Some(network::Sample {
                link: network::Link {
                    name: "Wi-Fi".into(),
                    index: 1,
                    gateway: Some([192, 168, 0, 1].into()),
                },
                quality: Some("86% signal".into()),
                down: 0,
                up: 0,
                at: std::time::Instant::now(),
                day,
            });
            s.traffic.today = [2_483_530_000, 615_840_000];
            let downloads = [
                2, 2, 3, 6, 7, 6, 4, 6, 10, 8, 7, 6, 5, 8, 17, 15, 16, 10, 9, 9, 11, 6, 5, 5, 2, 3,
                6, 4, 5, 4, 3, 2, 2, 4, 8, 14, 13, 7, 7, 8, 12, 14, 11, 9, 8,
            ];
            for (i, n) in downloads.iter().enumerate() {
                s.traffic.points.push_back(Some(network::Rate {
                    elapsed: network::INTERVAL,
                    per_second: [
                        *n as f32 * 1_050_000.,
                        downloads[(i + 14) % downloads.len()] as f32 * 268_000.,
                    ],
                }));
            }
        }
        _ => {}
    }
    s
}
