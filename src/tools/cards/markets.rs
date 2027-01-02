use super::{Action, frame, label, line};
use crate::{
    config::Config,
    markets::{Point as PricePoint, Quote, State, currency_pair},
};
use cosmic::Element;
use cosmic::iced::{Color, Length, Point, Rectangle, mouse, widget::canvas};
use cosmic::widget::{button, column, container, row};

struct Chart<'a> {
    points: &'a [PricePoint],
    color: Color,
    calendar_days: bool,
}
impl<M> canvas::Program<M, cosmic::Theme> for Chart<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if self.points.len() < 2 {
            return vec![frame.into_geometry()];
        }
        let low = self
            .points
            .iter()
            .map(|p| p.close)
            .fold(f64::INFINITY, f64::min);
        let high = self
            .points
            .iter()
            .map(|p| p.close)
            .fold(f64::NEG_INFINITY, f64::max);
        let spread = high - low;
        let points: Vec<Point> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let fraction = if self.calendar_days {
                    let start = self.points[0].date;
                    (p.date - start).num_days() as f32
                        / (self.points.last().unwrap().date - start).num_days().max(1) as f32
                } else {
                    i as f32 / (self.points.len() - 1) as f32
                };
                let x = 3. + fraction * (bounds.width - 6.).max(0.);
                let y = if spread > 0. {
                    (1. - (p.close - low) / spread) as f32
                } else {
                    0.5
                };
                Point::new(x, 5. + y * (bounds.height - 10.).max(0.))
            })
            .collect();
        let last = points[points.len() - 1];
        let trace = |builder: &mut canvas::path::Builder| {
            builder.move_to(points[0]);
            for &point in &points[1..] {
                builder.line_to(point);
            }
        };
        let area = canvas::Path::new(|builder| {
            trace(builder);
            builder.line_to(Point::new(last.x, bounds.height));
            builder.line_to(Point::new(points[0].x, bounds.height));
            builder.close();
        });
        frame.fill(
            &area,
            Color {
                a: 0.09,
                ..self.color
            },
        );
        let path = canvas::Path::new(trace);
        frame.fill(&canvas::Path::circle(last, 2.6), self.color);
        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_width(2.)
                .with_color(self.color),
        );
        vec![frame.into_geometry()]
    }
}

pub fn markets<'a, M: Clone + 'static>(
    state: &'a State,
    config: &Config,
    action: Option<fn(Action) -> M>,
    size: Option<[f32; 2]>,
) -> Element<'a, M> {
    let _scope = crate::widget_style::scope(config);
    let p = config.palette();
    let preferences = if action.is_none() {
        state.source.as_ref().unwrap_or(&config.markets)
    } else {
        &config.markets
    };
    let options = &config.markets;
    let [width, requested_height] =
        size.unwrap_or_else(|| super::size(crate::drawer::Widget::Markets, config));
    let height = options
        .height_limit()
        .map_or(requested_height, |limit| requested_height.min(limit));
    let show_chart = options.show_chart && height >= 220.;
    let show_date = options.show_date && height >= 108.;
    let show_source = options.show_details && height >= if show_date { 128. } else { 108. };
    // Reserve room for every stock before adding optional chart details.
    let detailed =
        width >= 320. && height >= 360. + preferences.symbols.len().saturating_sub(3) as f32 * 22.;
    let pair = currency_pair(&preferences.selected);
    let compact = height < options.compact_quote_height()
        || (show_chart
            && (width < 320. || (width < 420. && height < 340.))
            && preferences
                .symbols
                .iter()
                .any(|s| currency_pair(s).is_some()))
        || (show_chart && height < 76. + 24. * preferences.symbols.len() as f32 + 70.);
    let selected = state
        .quotes
        .iter()
        .find(|q| q.symbol == preferences.selected);
    let gap = if detailed { 6.0 } else { 4.0 };
    let row_height = if !compact && !show_chart {
        let reserved =
            36. + 26. + gap + if show_date { 18. } else { 0. } + if show_source { 18. } else { 0. };
        ((height - reserved) / preferences.symbols.len().max(1) as f32 - 2.).clamp(22., 39.)
    } else if detailed {
        26.
    } else {
        22.
    };
    let mut title = row::with_children(vec![
        super::card_title("Markets", p),
        cosmic::iced::widget::space().width(Length::Fill).into(),
    ])
    .height(26.)
    .align_y(cosmic::iced::Alignment::Center);
    if !state.quotes.is_empty() {
        let issue = state
            .unavailable
            .get(&preferences.selected)
            .or(state.problem.as_ref())
            .map(|problem| problem.short(selected.is_some()))
            .or_else(|| (!state.unavailable.is_empty()).then_some("Partial data"));
        if let Some(issue) = issue {
            title = title.push(line(issue, 11., p.foreground));
        }
    }
    if compact && preferences.symbols.len() > 1 {
        let position = preferences
            .symbols
            .iter()
            .position(|s| s == &preferences.selected)
            .unwrap_or(0);
        let next = &preferences.symbols[(position + 1) % preferences.symbols.len()];
        title = title.push(
            button::custom(line("Next", 12., p.foreground))
                .class(cosmic::theme::Button::Text)
                .padding([2, 6])
                .on_press_maybe(action.map(|on| on(Action::MarketSelect(next.clone())))),
        );
    }
    let title: Element<'a, M> = if let Some(action) = action {
        // Asks every source now; waits while a request is out.
        let sync = button::icon(cosmic::widget::icon::from_name("view-refresh-symbolic").size(14))
            .extra_small()
            .tooltip("Refresh now")
            .id(cosmic::widget::Id::new("markets-refresh"))
            .on_press_maybe((!state.loading).then(|| action(Action::MarketsRefresh)));
        let edit = button::custom(line("Edit", 12., p.foreground))
            .class(super::quiet_button(p, 8.))
            .padding([2, 4])
            .on_press(action(Action::MarketsOpen));
        let live = title.push(sync).push(edit);
        if compact
            || state.loading
            || state.problem.is_some()
            || !state.unavailable.is_empty()
            || state.quotes.is_empty()
        {
            live.into()
        } else {
            let resting = row::with_children(vec![
                super::card_title("Markets", p),
                cosmic::iced::widget::space().width(Length::Fill).into(),
                line(
                    format!("{} watched", preferences.symbols.len()),
                    12.,
                    p.muted,
                ),
            ])
            .height(26.)
            .align_y(cosmic::iced::Alignment::Center);
            super::reveal(resting.into(), live.into())
        }
    } else {
        title.into()
    };
    let footer = || {
        line(
            if pair.is_some() {
                "ECB · daily reference rate".into()
            } else {
                let status = match selected.and_then(|q| q.market_open) {
                    Some(true) => "Market open",
                    Some(false) => "Market closed",
                    None => "prices may be delayed",
                };
                format!("{} · {status}", preferences.provider.label())
            },
            11.,
            p.foreground,
        )
    };
    let mut content = column::with_children(vec![title])
        .spacing(gap)
        .width(Length::Fill)
        .height(Length::Fill);
    if state.quotes.is_empty() {
        let message = state
            .unavailable
            .get(&preferences.selected)
            .or(state.problem.as_ref())
            .or_else(|| state.unavailable.values().next())
            .map(|p| p.text())
            .unwrap_or(if state.loading {
                "Fetching your watchlist…"
            } else {
                if pair.is_some() {
                    "ECB reference rates will appear here."
                } else if preferences.provider == crate::markets::Provider::Public {
                    "Public stock data will appear here. No API key needed."
                } else {
                    "Connect Twelve Data to see your stocks."
                }
            });
        if height < 170. {
            let short = state
                .unavailable
                .get(&preferences.selected)
                .or(state.problem.as_ref())
                .map(|p| p.short(false))
                .unwrap_or(if state.loading {
                    "Updating quotes…"
                } else {
                    "Waiting for quotes"
                });
            return frame(
                content.push(line(short, 13., p.foreground)).into(),
                config,
                height,
            );
        }
        content = content.push(label(message, 13., p.foreground));
        if show_source {
            content = content.push(footer());
        }
        return frame(content.into(), config, height);
    }
    if compact && show_chart {
        content = content.push(line(&preferences.selected, 22., p.foreground));
        if let Some(quote) = selected {
            let value = if let Some((base, counter)) = pair {
                format!("1 {base} = {} {counter}", rate(quote.price))
            } else {
                stock_price(quote)
            };
            content = content.push(line(value, 17., p.foreground));
            if options.show_change
                && let Some(change) = quote.percent
            {
                let reference = if pair.is_some() {
                    "previous rate"
                } else {
                    "previous close"
                };
                content = content.push(line(
                    format!("{change:+.2}% since {reference}"),
                    12.,
                    p.accent,
                ));
            }
        }
    } else {
        let mut watchlist = column::with_children(Vec::new()).spacing(2);
        for symbol in preferences
            .symbols
            .iter()
            .filter(|s| !compact || *s == &preferences.selected)
        {
            let quote = state.quotes.iter().find(|q| &q.symbol == symbol);
            let price = quote
                .map(|q| {
                    if currency_pair(symbol).is_some() {
                        format!("{} {}", rate(q.price), q.currency)
                    } else {
                        stock_price(q)
                    }
                })
                .unwrap_or_else(|| "No quote".into());
            let ink = if symbol == &preferences.selected {
                p.accent
            } else {
                p.foreground
            };
            // A price past its alert says which way, in the warning ink.
            let crossed = quote.and_then(|q| options.alerts.get(symbol)?.crossed(q.price));
            let price = match crossed {
                Some(crate::markets::Crossed::Above) => format!("▲ {price}"),
                Some(crate::markets::Crossed::Below) => format!("▼ {price}"),
                None => price,
            };
            let price_ink = if crossed.is_some() {
                crate::widget_style::warning()
            } else {
                p.foreground
            };
            let mut cells = row::with_children(vec![
                container(line(symbol, if row_height > 27. { 14. } else { 13. }, ink))
                    .width(Length::FillPortion(3))
                    .into(),
                container(line(
                    price,
                    if row_height > 27. { 14. } else { 12. },
                    price_ink,
                ))
                .width(Length::FillPortion(5))
                .align_x(cosmic::iced::Alignment::End)
                .into(),
            ])
            .spacing(4)
            .align_y(cosmic::iced::Alignment::Center);
            if options.show_change {
                let change = quote
                    .and_then(|q| q.percent)
                    .map(|n| format!("{n:+.2}%"))
                    .unwrap_or_else(|| "n/a".into());
                let delta = quote.and_then(|q| q.percent);
                let color = match delta {
                    Some(n) if n > 0. => {
                        crate::desktop_theme::ink(Color::from_rgb8(78, 198, 151), p.background)
                    }
                    Some(n) if n < 0. => {
                        crate::widget_style::error_ink(Color::from_rgb8(239, 135, 122))
                    }
                    _ => p.muted,
                };
                cells = cells.push(
                    container(line(change, if width >= 320. { 12. } else { 11. }, color))
                        .width(Length::FillPortion(2))
                        .align_x(cosmic::iced::Alignment::End),
                );
            }
            // The whole bounded row selects the stock, including at compact sizes.
            watchlist = watchlist.push(
                button::custom(container(cells).center_y(Length::Fill).width(Length::Fill))
                    .class(super::quiet_button(p, 8.))
                    .padding([2, 0])
                    .width(Length::Fill)
                    .height(row_height)
                    .on_press_maybe(action.map(|on| on(Action::MarketSelect(symbol.clone())))),
            );
        }
        content = content.push(watchlist);
    }
    if show_chart && let Some(quote) = selected {
        if detailed {
            let summary = if let Some((base, counter)) = pair {
                format!("1 {base} = {} {counter}", rate(quote.price))
            } else {
                quote.name.clone()
            };
            content = content.push(line(summary, 15., p.foreground));
        }
        let range = options.chart_range;
        if let Some(chart) = state
            .charts
            .get(&quote.symbol)
            .map(|points| range.of(points))
            .filter(|points| points.len() > 1)
        {
            let caption = if pair.is_some() {
                range.caption().into()
            } else if detailed {
                format!("{} · {} trading sessions", range.caption(), chart.len())
            } else {
                format!("{} · {}", quote.symbol, range.caption())
            };
            let mut head = row::with_children(vec![
                container(line(caption, 12., p.foreground))
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(2)
            .align_y(cosmic::iced::Alignment::Center);
            if let Some(action) = action {
                for choice in crate::markets::Range::ALL {
                    let chosen = choice == range;
                    head = head.push(
                        button::custom(line(
                            choice.label(),
                            11.,
                            if chosen { p.accent } else { p.foreground },
                        ))
                        .class(cosmic::theme::Button::Text)
                        .padding([1, 5])
                        .id(cosmic::widget::Id::new(match choice {
                            crate::markets::Range::Week => "markets-range-week",
                            crate::markets::Range::Month => "markets-range-month",
                            crate::markets::Range::Quarter => "markets-range-quarter",
                        }))
                        .on_press_maybe((!chosen).then(|| action(Action::MarketRange(choice)))),
                    );
                }
            }
            content = content.push(head);
            content = content.push(
                canvas::Canvas::new(Chart {
                    points: chart,
                    color: p.accent,
                    calendar_days: pair.is_some(),
                })
                .width(Length::Fill)
                .height(Length::Fill),
            );
            if detailed && options.show_details {
                let low = chart.iter().map(|p| p.close).fold(f64::INFINITY, f64::min);
                let high = chart
                    .iter()
                    .map(|p| p.close)
                    .fold(f64::NEG_INFINITY, f64::max);
                content = content.push(line(
                    if pair.is_some() {
                        format!("Low {} · High {} {}", rate(low), rate(high), quote.currency)
                    } else {
                        format!("Low {low:.2} · High {high:.2} {}", quote.currency)
                    },
                    12.,
                    p.foreground,
                ));
            }
            let date_format = if detailed { "%b %-d, %Y" } else { "%b %-d" };
            let first = chart.first().unwrap().date.format(date_format);
            let last = chart.last().unwrap().date.format(date_format);
            if !compact && options.show_details {
                content = content.push(line(format!("{first} to {last}"), 11., p.foreground));
            }
        } else {
            content = content.push(
                container(line(
                    if state.loading {
                        "Fetching chart…"
                    } else {
                        "Chart unavailable"
                    },
                    12.,
                    p.foreground,
                ))
                .height(Length::Fill),
            );
        }
    } else if show_chart {
        content = content
            .push(container(line("Quote unavailable", 12., p.foreground)).height(Length::Fill));
    }
    if show_date
        && let Some(at) = selected.and_then(|q| chrono::DateTime::from_timestamp(q.timestamp, 0))
    {
        let when = if pair.is_some() {
            at.format("Published %b %-d, %Y").to_string()
        } else {
            let time = crate::config::time_of_day(&at, config.clock.is_24h());
            format!("{}, {time} UTC", at.format("%b %-d"))
        };
        content = content.push(line(when, 11., p.foreground));
    }
    if show_source {
        content = content.push(footer());
    }
    frame(content.into(), config, height)
}

fn stock_price(quote: &crate::markets::Quote) -> String {
    if quote.price > 0. && quote.price < 0.0001 {
        return format!("{:.3e} {}", quote.price, quote.currency);
    }
    let precision = if quote.price < 1. { 4 } else { 2 };
    format!("{:.*} {}", precision, quote.price, quote.currency)
}

fn rate(value: f64) -> String {
    // ECB publishes varying precision (e.g. 0.83305 GBP). Retain six
    // significant digits for cross rates and at least four decimal places.
    let precision = (5. - value.log10().floor()).clamp(4., 10.) as usize;
    let mut text = format!("{value:.precision$}");
    let minimum = text.find('.').unwrap_or(text.len()) + 5;
    while text.len() > minimum && text.ends_with('0') {
        text.pop();
    }
    text
}

#[cfg(test)]
pub fn sample() -> State {
    sample_for(&crate::markets::Preferences::default())
}

pub fn sample_for(preferences: &crate::markets::Preferences) -> State {
    use chrono::{Datelike, Weekday};
    let quotes: Vec<_> = preferences
        .symbols
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let (name, price, percent) = match symbol.as_str() {
                "AAPL" => ("Apple", 190.12, 1.24),
                "MSFT" => ("Microsoft", 410.32, -0.52),
                "NVDA" => ("NVIDIA", 140.64, 2.15),
                "EUR/USD" => ("EUR/USD", 1.0854, 0.24),
                "EUR/GBP" => ("EUR/GBP", 0.8421, -0.12),
                _ if currency_pair(symbol).is_some() => (symbol.as_str(), 1.2542, 0.31),
                _ => (symbol.as_str(), 100. + index as f64 * 15., 0.8),
            };
            Quote {
                symbol: symbol.clone(),
                name: name.into(),
                currency: currency_pair(symbol)
                    .map_or("USD", |(_, counter)| counter)
                    .into(),
                price,
                change: None,
                percent: Some(percent),
                timestamp: 1794859200,
                market_open: None,
            }
        })
        .collect();
    let selected_price = quotes
        .iter()
        .find(|q| q.symbol == preferences.selected)
        .map_or(100., |q| q.price);
    let end = chrono::DateTime::from_timestamp(1794859200, 0)
        .unwrap()
        .date_naive();
    let mut dates: Vec<_> = (0..)
        .map(|days| end - chrono::Duration::days(days))
        .filter(|d| !matches!(d.weekday(), Weekday::Sat | Weekday::Sun))
        .take(30)
        .collect();
    if currency_pair(&preferences.selected).is_some() {
        dates.retain(|date| (end - *date).num_days() < 30);
    }
    dates.reverse();
    let last = dates.len().saturating_sub(1);
    let chart = dates
        .into_iter()
        .enumerate()
        .map(|(i, date)| {
            let remaining = (last - i) as f64;
            PricePoint {
                date,
                close: selected_price * (1. - remaining * 0.0015 + (remaining * 0.7).sin() * 0.012),
            }
        })
        .collect();
    State {
        source: Some(preferences.clone()),
        quotes,
        charts: [(preferences.selected.clone(), chart)].into(),
        ..State::default()
    }
}
