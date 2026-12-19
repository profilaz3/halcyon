use super::history::MetricHistories;
use super::*;
use crate::config::{DevboxPreferences, DevboxSection};
use cosmic::iced::Size;
use cosmic::iced::advanced::text::{self as advanced_text, Paragraph};
pub(super) mod marks;

// Primary readings share header and indicator slots, including optional swap.
const HEADER_HEIGHT: f32 = 16.;
const INDICATOR_HEIGHT: f32 = 5.;
const LINE_GAP: f32 = 4.;
const SECTION_GAP: f32 = 8.;
const EMPTY_HEIGHT: f32 = 20.;
/// Counted, with the card's 8px gap below it, by `devbox_content_height`.
const TITLE_HEIGHT: f32 = crate::layout_state::DEVBOX_TITLE_HEIGHT;

impl Cards {
    pub(super) fn devbox_natural_height(&self) -> f32 {
        natural_height(&self.config, self.metrics.gpus.len())
    }

    pub(super) fn devbox(&self) -> Element<'_, Message> {
        let _card = crate::widget_style::for_card(crate::drawer::Widget::Devbox);
        if let Some(recipe) = &self.config.recipes.devbox {
            return recipe::view(
                &self.config,
                recipe,
                Local::now().naive_local(),
                recipe::system::reading(recipe, &self.metrics),
                crate::widget_presentation::Context::Live,
                [
                    self.widget_size(Widget::Devbox)[0],
                    self.card_height(Widget::Devbox),
                ],
            );
        }
        view(
            &self.config,
            &self.metrics,
            &self.histories,
            self.card_height(Widget::Devbox),
        )
    }
}

pub(super) fn natural_height(config: &Config, gpu_count: usize) -> f32 {
    crate::layout_state::devbox_height(config, gpu_count)
}

/// The same card is used on the desktop and in Settings; rendering only reads
/// the supplied metrics and histories, and never starts a sample.
pub(super) fn view<'a>(
    config: &Config,
    m: &Metrics,
    histories: &'a MetricHistories,
    height: f32,
) -> Element<'a, Message> {
    let _style = crate::widget_style::scope(config);
    let p = config.palette();
    let preferences = &config.devbox;
    let indicator_height = indicator_height(preferences);
    let metric_section = |header, indicator| metric_row(header, indicator, indicator_height);
    let indicator = |section, fallback| {
        if MetricHistories::enabled(preferences, section) {
            histories.view(section, None, p)
        } else {
            fallback
        }
    };
    let mut rows = Vec::new();
    let mut sections = preferences.ordered_sections();
    sections.retain(|section| section.enabled(preferences));
    let mut available = height - 36. - TITLE_HEIGHT;
    let row_height = HEADER_HEIGHT + LINE_GAP + indicator_height + SECTION_GAP;
    let mut hidden = 0;
    let finish = crate::widget_style::finish();
    let mut extra = (height - natural_height(config, m.gpus.len())).max(0.);
    if let Some(finish) = finish
        && finish.family == crate::desktop_theme::Family::Orbit
    {
        let capacity = ((available + 0.5) / (2. * row_height)) as usize;
        let gauges = marks::orbit_gauges(&sections, preferences, m, capacity);
        let pairs = gauges.len();
        let bonus = extra.min(pairs as f32 * marks::ROW_GROWTH);
        for (i, pair) in gauges.into_iter().enumerate() {
            rows.push(marks::orbit_row(pair, i, finish, p, bonus / pairs as f32));
        }
        sections.drain(..2 * pairs);
        available -= 2. * pairs as f32 * row_height + bonus;
        extra -= bonus;
    }
    for section in sections {
        let cost = row_height
            * if section == DevboxSection::Gpu {
                m.gpus.len().max(1) as f32
            } else {
                1.
            };
        if hidden > 0 || cost > available + 0.5 {
            hidden += 1;
            continue;
        }
        available -= cost;
        rows.push(match section {
            DevboxSection::Cpu => {
                let hot = m.cpu_temperature.is_some_and(|value| value >= 85.);
                metric_section(
                    spread(
                        metric_name(section, "CPU", p),
                        reading(
                            if m.measured {
                                format!("{:.0}%", m.cpu)
                            } else {
                                MEASURING.into()
                            },
                            m.cpu_temperature.map(|value| format!("{value:.0}°C")),
                            if hot {
                                crate::widget_style::warning_ink(HOT)
                            } else {
                                p.foreground
                            },
                            p,
                        ),
                    ),
                    indicator(section, bar(&[(m.cpu / 100., p.accent)], p)),
                )
            }
            DevboxSection::Memory => {
                // Used, then cache in a lighter shade: cache is memory the
                // system hands back on demand, so it reads as softer use.
                let bar_indicator = if m.memory_total > 0. {
                    bar(
                        &[
                            (m.memory_used / m.memory_total, p.accent),
                            (
                                m.memory_cache / m.memory_total,
                                mix(p.accent, p.background, 0.45),
                            ),
                        ],
                        p,
                    )
                } else {
                    neutral_rule(p)
                };
                // Every reading sits in the RAM row: swap, cache, then used of total.
                metric_section(
                    memory_header(
                        memory_summary(m),
                        preferences.swap.then(|| swap_summary(m.swap)),
                        (preferences.memory_cache && m.memory_total > 0.)
                            .then(|| format!("Cache {:.1}", m.memory_cache)),
                        p,
                    ),
                    indicator(section, bar_indicator),
                )
            }
            DevboxSection::Disk => {
                let (summary, bar_indicator) = m
                    .disk
                    .map(|(used, total)| {
                        (
                            format!("{used:.0} / {total:.0} GB"),
                            bar(&[((used / total.max(1.)) as f32, p.accent)], p),
                        )
                    })
                    .unwrap_or_else(|| (unavailable(m), neutral_rule(p)));
                metric_section(
                    spread(
                        metric_name(section, "Disk", p),
                        metric_text(summary, 12., p.foreground),
                    ),
                    indicator(section, bar_indicator),
                )
            }
            DevboxSection::Network => {
                // Download is the main reading; upload is the muted detail.
                let (rate, upload) = match &m.network {
                    Some(network) if network.interfaces == 0 => ("No active link".into(), None),
                    Some(network) => match (network.download, network.upload) {
                        (Some(download), Some(upload)) => (
                            format!("↓ {}", throughput(download)),
                            Some(format!("↑ {}", throughput(upload))),
                        ),
                        _ => ("Measuring…".into(), None),
                    },
                    None => (unavailable(m), None),
                };
                metric_section(
                    spread(
                        metric_name(section, "Network", p),
                        reading(rate, upload, p.foreground, p),
                    ),
                    indicator(section, neutral_rule(p)),
                )
            }
            DevboxSection::Gpu => {
                if m.gpus.is_empty() {
                    metric_section(
                        spread(
                            metric_name(section, "GPU", p),
                            metric_text(
                                if m.measured {
                                    "No GPU detected"
                                } else {
                                    MEASURING
                                },
                                12.,
                                p.muted,
                            ),
                        ),
                        indicator(section, neutral_rule(p)),
                    )
                } else {
                    let devices: Vec<Element<'_, Message>> = m
                        .gpus
                        .iter()
                        .enumerate()
                        .map(|(index, gpu)| {
                            let title = gpu_title(index, m.gpus.len());
                            let utilization = gpu.utilization.filter(|_| !gpu.asleep);
                            let usage = if gpu.asleep {
                                "Sleeping".into()
                            } else {
                                utilization
                                    .map(|load| format!("{load:.0}%"))
                                    .unwrap_or_else(|| "No reading".into())
                            };
                            let detail = gpu_detail(gpu);
                            let indicator = if MetricHistories::enabled(preferences, section) {
                                histories.view(section, Some(&gpu.id), p)
                            } else {
                                utilization
                                    .map(|load| bar(&[(load / 100., p.accent)], p))
                                    .unwrap_or_else(|| neutral_rule(p))
                            };
                            metric_section(
                                spread(
                                    metric_name(section, title, p),
                                    reading(
                                        usage,
                                        (!detail.is_empty()).then_some(detail),
                                        p.foreground,
                                        p,
                                    ),
                                ),
                                indicator,
                            )
                        })
                        .collect();
                    column::with_children(devices).spacing(SECTION_GAP).into()
                }
            }
            DevboxSection::Power => {
                let (detail, main) = match m.power {
                    Some(power) => (power.detail(), power.summary()),
                    None if m.measured => (None, "No battery reading".into()),
                    None => (None, MEASURING.into()),
                };
                metric_section(
                    spread(
                        metric_name(section, "Power", p),
                        reading(main, detail, p.foreground, p),
                    ),
                    neutral_rule(p),
                )
            }
            DevboxSection::Uptime => metric_section(
                spread(
                    metric_name(section, "Uptime", p),
                    metric_text(
                        if m.uptime.is_empty() {
                            "—"
                        } else {
                            &m.uptime
                        },
                        12.,
                        p.foreground,
                    ),
                ),
                neutral_rule(p),
            ),
            DevboxSection::Services => {
                // One line: how many are up, and the first one that isn't.
                let up = m.services.iter().filter(|(_, state)| state.up()).count();
                let (summary, all_up) = match m.services.len() {
                    0 if config.devbox.watched.is_empty() => {
                        ("Choose in Settings".to_string(), false)
                    }
                    0 => ("Checking…".to_string(), false),
                    total => {
                        let down = m.services.iter().find(|(_, state)| !state.up());
                        let mut text = format!("{up} of {total} running");
                        if let Some((watched, state)) = down {
                            text.push_str(&format!(
                                " · {} {}",
                                watched.label(),
                                state.word(watched)
                            ));
                        }
                        (text, down.is_none())
                    }
                };
                metric_section(
                    spread(
                        metric_name(section, "Services", p),
                        service_status(&summary, all_up, p),
                    ),
                    neutral_rule(p),
                )
            }
        });
    }
    if rows.is_empty() && hidden == 0 {
        rows.push(
            container(spread(
                metric_text("All Devbox sections are hidden", 12., p.muted),
                action("Settings", Message::Settings, p.accent),
            ))
            .height(Length::Fixed(EMPTY_HEIGHT))
            .align_y(Alignment::Center)
            .into(),
        );
    }
    rows.insert(
        0,
        container(spread(
            label("System", crate::widget_style::TITLE, p.foreground),
            if hidden > 0 {
                action(
                    format!("{hidden} more →"),
                    Message::ReadingDetails(Widget::Devbox),
                    p.accent,
                )
            } else {
                label("", 11., p.muted)
            },
        ))
        .height(Length::Fixed(TITLE_HEIGHT))
        .align_y(Alignment::Center)
        .into(),
    );
    if finish.is_some() && extra > 0. && rows.len() > 1 {
        let gap = SECTION_GAP + (extra / (rows.len() - 1) as f32).min(19.);
        return card_frame(
            column::with_children(rows)
                .spacing(gap)
                .width(Length::Fill)
                .into(),
            p,
            config.appearance,
            height.into(),
        );
    }
    card(rows, p, config.appearance, Widget::Devbox, height)
}

const HOT: Color = Color::from_rgb(244. / 255., 132. / 255., 116. / 255.);

/// A row's reading: its main value at the right edge, so main values line
/// up down the card, and any detail before it, muted and smaller.
fn reading<'a>(
    main: String,
    detail: Option<String>,
    color: Color,
    p: Palette,
) -> Element<'a, Message> {
    let mut values = Vec::new();
    if let Some(detail) = detail {
        values.push(metric_text(detail, 11., p.muted));
    }
    values.push(metric_text(main, 12., color));
    row::with_children(values)
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// Before the first sample.
const MEASURING: &str = "Measuring…";
/// A reading that isn't there: not taken yet, or failed.
fn unavailable(metrics: &Metrics) -> String {
    if metrics.measured {
        "Unavailable"
    } else {
        MEASURING
    }
    .into()
}

fn memory_summary(metrics: &Metrics) -> String {
    if metrics.memory_total <= 0. {
        unavailable(metrics)
    } else {
        format!(
            "{:.1} / {:.0} GB",
            metrics.memory_used, metrics.memory_total
        )
    }
}

fn swap_summary(swap: Option<(f32, f32)>) -> String {
    match swap {
        Some((_, total)) if total <= 0. => "Swap off".into(),
        Some((used, total)) => format!("Swap {used:.1}/{total:.1}"),
        None => "Swap —".into(),
    }
}

fn memory_header(
    memory: String,
    swap: Option<String>,
    cache: Option<String>,
    p: Palette,
) -> Element<'static, Message> {
    cosmic::widget::responsive(move |bounds| {
        let measure = |value: &str, size: f32| {
            type NativeParagraph = <cosmic::Renderer as advanced_text::Renderer>::Paragraph;
            NativeParagraph::with_text(advanced_text::Text {
                content: value,
                bounds: Size::new(f32::INFINITY, f32::INFINITY),
                size: size.into(),
                line_height: advanced_text::LineHeight::Relative(1.25),
                font: crate::widget_style::font(),
                align_x: advanced_text::Alignment::Left,
                align_y: cosmic::iced::alignment::Vertical::Top,
                shaping: advanced_text::Shaping::Auto,
                wrapping: advanced_text::Wrapping::None,
                ellipsize: advanced_text::Ellipsize::None,
            })
            .min_bounds()
            .width
        };
        let gap = 8.;
        let gaps = gap * (usize::from(swap.is_some()) + usize::from(cache.is_some())) as f32;
        // Reserve the icon, name and spread gap; fit only when the full readings
        // need more room. Swap stays smaller than RAM at every supported width.
        let available = (bounds.width - 16. - 6. - measure("Memory", 12.) - 8. - gaps - 2.).max(1.);
        let needed = measure(&memory, 12.)
            + swap.as_ref().map_or(0., |value| measure(value, 11.))
            + cache.as_ref().map_or(0., |value| measure(value, 11.));
        let scale = (available / needed.max(1.)).min(1.);
        let reading = |value: String, size, color, id: &'static str| {
            container(
                text::body(value)
                    .size(size)
                    .line_height(1.25)
                    .font(crate::widget_style::font())
                    .wrapping(advanced_text::Wrapping::None)
                    .class(cosmic::theme::Text::Color(color)),
            )
            .id(cosmic::widget::Id::new(id))
            .into()
        };
        let mut values = Vec::new();
        if let Some(swap) = &swap {
            values.push(reading(swap.clone(), 11. * scale, p.muted, "swap-summary"));
        }
        if let Some(cache) = &cache {
            values.push(reading(
                cache.clone(),
                11. * scale,
                p.muted,
                "cache-summary",
            ));
        }
        values.push(reading(
            memory.clone(),
            12. * scale,
            p.foreground,
            "ram-summary",
        ));
        spread(
            metric_name(DevboxSection::Memory, "Memory", p),
            row::with_children(values)
                .spacing(gap)
                .align_y(Alignment::Center)
                .into(),
        )
    })
    .into()
}

fn gpu_detail(gpu: &data::GpuMetrics) -> String {
    if gpu.asleep {
        return String::new();
    }
    let memory = gpu
        .memory
        .filter(|&(_, total)| total > 0)
        .map(|(used, total)| {
            // Integrated GPUs can reserve less than a gigabyte. Keep the same
            // units on both sides and never round a real capacity down to zero.
            const MIB: u64 = 1 << 20;
            const GIB: u64 = 1 << 30;
            if total < MIB {
                let size = super::widget_details::size_text;
                format!("{} / {}", size(used), size(total))
            } else if total < GIB {
                format!(
                    "{:.0} / {:.0} MB",
                    used as f64 / MIB as f64,
                    total as f64 / MIB as f64
                )
            } else {
                let precision = usize::from(!total.is_multiple_of(GIB));
                let capacity = total as f64 / GIB as f64;
                format!(
                    "{:.1} / {capacity:.precision$} GB",
                    used as f64 / GIB as f64
                )
            }
        });
    [memory, gpu.temperature.map(|value| format!("{value:.0}°C"))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn gpu_title(index: usize, count: usize) -> String {
    // The model name stays out of the card: the row is about load, not
    // hardware, and long names crowded the readings.
    if count == 1 {
        "GPU".into()
    } else {
        format!("GPU {}", index + 1)
    }
}

fn metric_text<'a>(value: impl Into<String>, size: f32, color: Color) -> Element<'a, Message> {
    text::body(value.into())
        .size(size)
        .line_height(1.25)
        .font(crate::widget_style::font())
        .class(cosmic::theme::Text::Color(color))
        .into()
}

fn metric_name<'a>(
    section: DevboxSection,
    title: impl Into<String>,
    p: Palette,
) -> Element<'a, Message> {
    let svg: &'static [u8] = match section {
        DevboxSection::Cpu => include_bytes!("../../assets/devbox/cpu.svg"),
        DevboxSection::Memory => include_bytes!("../../assets/devbox/memory.svg"),
        DevboxSection::Disk => include_bytes!("../../assets/devbox/disk.svg"),
        DevboxSection::Network => include_bytes!("../../assets/devbox/network.svg"),
        DevboxSection::Gpu => include_bytes!("../../assets/devbox/gpu.svg"),
        DevboxSection::Power => include_bytes!("../../assets/devbox/power.svg"),
        DevboxSection::Uptime => include_bytes!("../../assets/devbox/uptime.svg"),
        DevboxSection::Services => include_bytes!("../../assets/devbox/services.svg"),
    };
    row::with_children(vec![
        container(
            cosmic::widget::icon::from_svg_bytes(svg)
                .symbolic(true)
                .icon()
                .size(16)
                .class(cosmic::theme::Svg::custom(move |_| {
                    cosmic::iced::widget::svg::Style {
                        color: Some(p.muted),
                    }
                })),
        )
        .width(16)
        .height(16)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into(),
        metric_text(title, 12., p.muted),
    ])
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn indicator_height(preferences: &DevboxPreferences) -> f32 {
    if MetricHistories::any_enabled(preferences) {
        history::HEIGHT
    } else {
        INDICATOR_HEIGHT
    }
}

fn metric_row<'a>(
    header: Element<'a, Message>,
    indicator: Element<'a, Message>,
    height: f32,
) -> Element<'a, Message> {
    column::with_children(vec![
        container(header)
            .height(Length::Fixed(HEADER_HEIGHT))
            .align_y(Alignment::Center)
            .into(),
        container(indicator)
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .align_y(Alignment::Center)
            .into(),
    ])
    .spacing(LINE_GAP)
    .into()
}

fn neutral_rule<'a>(p: Palette) -> Element<'a, Message> {
    // No fill or invented percentage for network, uptime and services, and
    // no empty track either (it read as a broken bar). The same height
    // keeps the rows aligned with the utilization bars.
    let _ = p;
    cosmic::iced::widget::space()
        .height(Length::Fixed(5.))
        .into()
}

fn service_status<'a>(status: &str, active: bool, p: Palette) -> Element<'a, Message> {
    row::with_children(vec![
        metric_text("●", 7., if active { p.accent } else { p.muted }),
        metric_text(status.to_string(), 12., p.foreground),
    ])
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

fn throughput(bytes_per_second: f64) -> String {
    if bytes_per_second >= 1_073_741_824. {
        format!("{:.1} GB/s", bytes_per_second / 1_073_741_824.)
    } else if bytes_per_second >= 1_048_576. {
        format!("{:.1} MB/s", bytes_per_second / 1_048_576.)
    } else if bytes_per_second >= 1_024. {
        format!("{:.0} KB/s", bytes_per_second / 1_024.)
    } else {
        format!("{bytes_per_second:.0} B/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::Application;

    #[test]
    fn gpu_labels_name_the_device_without_its_model() {
        assert_eq!(gpu_title(0, 1), "GPU");
        assert_eq!(gpu_title(1, 2), "GPU 2");
    }

    #[test]
    fn gpu_memory_uses_the_capacity_unit_and_hides_stale_samples() {
        let mut gpu = data::GpuMetrics {
            memory: Some((384 << 20, 512 << 20)),
            ..Default::default()
        };
        assert_eq!(gpu_detail(&gpu), "384 / 512 MB");
        gpu.memory = Some((1 << 30, 4 << 30));
        assert_eq!(gpu_detail(&gpu), "1.0 / 4 GB");
        gpu.memory = Some((1 << 30, 3 << 29));
        assert_eq!(gpu_detail(&gpu), "1.0 / 1.5 GB");
        gpu.temperature = Some(47.);
        gpu.asleep = true;
        assert!(gpu_detail(&gpu).is_empty());
    }

    #[test]
    fn power_shows_flow_on_the_card_and_only_samples_when_requested() {
        let mut config = Config::default();
        assert!(!config.devbox_sampling().power);
        config.devbox.power = true;
        let height = natural_height(&config, 1);
        let mut native = crate::native_test::Native::new(Size::new(360., height));
        let card = || crate::app::settings_devbox_preview_at(&config, height);
        native.capture(card(), &cosmic::Theme::dark(), "power-monitor");
        let words = native.all_text(card());
        assert!(words.iter().any(|w| w == "Power"));
        assert!(words.iter().any(|w| w.contains("12.6 W")));
        assert!(words.iter().any(|w| w.contains("3h 42m left")));
    }

    #[test]
    fn devbox_default_keeps_utilization_bars_together_even_in_a_short_card() {
        let config = Config::default();
        let full = natural_height(&config, 1);
        let labels = [
            "CPU", "Memory", "Disk", "GPU", "Network", "Uptime", "Services",
        ];
        let readings = |height| {
            let mut native = crate::native_test::Native::new(Size::new(360., height));
            let card = || crate::app::settings_devbox_preview_at(&config, height);
            native.capture(card(), &cosmic::Theme::dark(), &format!("monitor-{height}"));
            native
                .all_text(card())
                .into_iter()
                .filter(|label| labels.contains(&label.as_str()))
                .collect::<Vec<_>>()
        };
        assert_eq!(readings(full), labels[..6]);
        let four_rows = full - 2. * (HEADER_HEIGHT + LINE_GAP + INDICATOR_HEIGHT + SECTION_GAP);
        assert_eq!(readings(four_rows), labels[..4]);
    }

    #[test]
    fn a_smaller_saved_size_keeps_the_viewport_and_opens_full_readings() {
        // Saved geometry stays stable when more sections are enabled.
        let config = serde_json::from_value(serde_json::json!({
            "enabled_widgets":["devbox"],
            "widget_sizes":{"devbox":[360.0, 204.0]},
            "devbox":{"cpu":true,"memory":true,"disk":true,"network":true,
                "gpu":true,"uptime":true,"services":true,"swap":true,"memory_cache":true}
        }))
        .unwrap();
        let (mut cards, _) = Cards::init(Core::default(), config);
        cards.screen_size = [1920., 1080.];
        cards.metrics.gpus = vec![Default::default()];
        let natural = cards.devbox_natural_height();
        assert!(natural > 204., "{natural}");
        assert_eq!(cards.widget_size(Widget::Devbox), [360., 204.]);
        let mut native = crate::native_test::Native::new(Size::new(360., 204.));
        let texts = native.all_text(cards.devbox());
        assert!(texts.iter().any(|t| t.contains("more →")));
        assert!(native.scrollables(cards.devbox()).is_empty());
        let details = native.all_text(cards.reading_view(Widget::Devbox));
        assert!(details.iter().any(|t| t == "Services"));
        // A larger saved size is kept, and a tiny screen caps the growth.
        cards
            .config
            .widget_sizes
            .insert("devbox".into(), [360., 400.]);
        assert_eq!(cards.widget_size(Widget::Devbox)[1], 400.);
        cards
            .config
            .widget_sizes
            .insert("devbox".into(), [360., 100.]);
        cards.screen_size = [800., 300.];
        assert!(cards.widget_size(Widget::Devbox)[1] <= 300. - 96. + 0.01);
    }

    #[test]
    fn devbox_primary_metrics_share_slots_and_memory_needs_no_extra_row() {
        for key in [
            "cpu", "memory", "disk", "network", "gpu", "uptime", "services",
        ] {
            let mut devbox = serde_json::json!({
                "cpu":false, "memory":false, "disk":false, "network":false,
                "gpu":false, "uptime":false, "services":false, "swap":false
            });
            devbox[key] = true.into();
            let config = serde_json::from_value(serde_json::json!({
                "enabled_widgets":[], "devbox":devbox
            }))
            .unwrap();
            let (mut cards, _) = Cards::init(Core::default(), config);
            cards.metrics.gpus = vec![Default::default()];
            assert_eq!(
                cards.devbox_natural_height(),
                92.,
                "{key} reserves its metric slot and category labels"
            );
            cards.config.devbox.swap = true;
            cards.config.devbox.memory_cache = true;
            assert_eq!(
                cards.devbox_natural_height(),
                92.,
                "optional swap and cache fit inside the RAM header"
            );
        }
    }

    #[test]
    fn history_reserves_equal_indicator_slots_for_all_visible_sections() {
        for second in ["memory", "disk", "network", "gpu", "uptime", "services"] {
            let mut devbox = serde_json::json!({
                "cpu":true, "memory":false, "disk":false, "network":false,
                "gpu":false, "uptime":false, "services":false,
                "swap":false,
                "history":{"cpu":true}
            });
            devbox[second] = true.into();
            let config = serde_json::from_value(serde_json::json!({
                "enabled_widgets":[], "devbox":devbox
            }))
            .unwrap();
            let (mut cards, _) = Cards::init(Core::default(), config);
            cards.metrics.gpus = vec![Default::default()];
            assert_eq!(
                cards.devbox_natural_height(),
                171.,
                "CPU and {second} share indicator height; RAM keeps its labels"
            );
            for _ in 0..400 {
                cards
                    .histories
                    .record(&cards.metrics, &cards.config.devbox, true);
            }
            assert_eq!(
                cards.devbox_natural_height(),
                171.,
                "sample count must not resize the card"
            );
            cards.config.devbox.cpu = false;
            assert_eq!(
                cards.devbox_natural_height(),
                92.,
                "a hidden CPU history must not enlarge {second}"
            );
        }
    }

    #[test]
    fn saved_memory_and_disk_graphs_leave_their_bars_at_bar_height() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "enabled_widgets":[],
            "devbox":{"cpu":false, "memory":true, "disk":true, "network":false,
                "gpu":false, "uptime":false, "services":false,
                "history":{"memory":true, "disk":true}}
        }))
        .unwrap();
        let (cards, _) = Cards::init(Core::default(), config);
        // Two bar rows, no graph slots: 67 + 2 x 25 + 8.
        assert_eq!(cards.devbox_natural_height(), 125.);
        assert!(cards.config.devbox.memory_cache);
    }
}
