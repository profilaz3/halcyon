use super::*;

impl Pane<'_> {
    pub(super) fn storage(&self) -> Card {
        let p = self.p;
        let disk = &self.state.disk;
        let w = Widget::Storage;
        if disk.scanning {
            return self.message(
                w,
                "Measuring folders in Home…",
                Some(("Cancel", Action::CloseScan)),
            );
        }
        if let Some(result) = &disk.scan {
            let scan = match result {
                Err(reason) => return self.message(w, reason, Some(("Back", Action::CloseScan))),
                Ok(scan) if scan.top.is_empty() => {
                    return self.message(
                        w,
                        if scan.partial {
                            "No readable folders found in the time available."
                        } else {
                            "No files found in Home folders."
                        },
                        Some(("Back", Action::CloseScan)),
                    );
                }
                Ok(scan) => scan,
            };
            let capacity = ((self.h - 54.) / 32.).floor().max(1.) as usize;
            let (range, page) = self.page(w, scan.top.len(), capacity);
            let back = tool(
                "go-previous-symbolic",
                "Back to disks",
                Action::CloseScan,
                p.muted,
            );
            let mut rows = vec![across(
                vec![back, wide(card_title("Home", p))]
                    .into_iter()
                    .chain(page)
                    .collect(),
                7,
            )];
            let max = scan.top[0].bytes.max(1);
            for item in &scan.top[range] {
                let name = item
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let row = across(
                    vec![
                        wide(line(&name, 13., p.foreground)),
                        line(bytes(item.bytes), 12., p.muted),
                        ink_icon("go-next-symbolic", 13, p.muted),
                    ],
                    6,
                );
                let content = down(
                    vec![row, track(item.bytes as f32 / max as f32, p.accent, p)],
                    4,
                );
                rows.push(row_action(
                    content,
                    Some(Action::Inspect(item.path.clone())),
                    format!("Open {name}"),
                ));
            }
            rows.push(pad());
            let note = if scan.partial {
                "Partial scan · open a folder to inspect"
            } else {
                "On this disk · open a folder to inspect"
            };
            rows.push(line(
                note,
                11.,
                if scan.partial { warning() } else { p.muted },
            ));
            return down(rows, 5);
        }
        let Some(volumes) = &disk.volumes else {
            return self.message(w, "Reading disks…", None);
        };
        let Some(volume) = volumes.get(disk.selected) else {
            return self.message(w, "No local disks available.", None);
        };
        let title = press(
            line(&volume.name, 17., p.foreground),
            Some(Action::Inspect(volume.root.clone())),
            "Open this disk",
        );
        let mut head = vec![graphs::disk(p.accent), wide(title)];
        if volumes.len() > 1 {
            head.push(chip(
                Some("go-next-symbolic"),
                format!("{} / {}", disk.selected + 1, volumes.len()),
                Some(Action::Volume(
                    volumes[(disk.selected + 1) % volumes.len()].root.clone(),
                )),
                p,
                false,
            ));
        }
        let ring = (self.h - 72.).clamp(54., 96.).min(self.w * 0.31);
        let main = if self.w < 282. { 21. } else { 25. };
        let amount = (volume.total.saturating_sub(volume.free), volume.total);
        let secondary = if self.config.storage.show_used {
            format!("{} of {} used", bytes(amount.0), bytes(amount.1))
        } else {
            format!("{} capacity", bytes(amount.1))
        };
        let details = down(
            vec![
                line(format!("{} free", bytes(volume.free)), main, p.foreground),
                line(secondary, 12., p.muted),
            ],
            4,
        );
        let actions = across(
            vec![
                identified(
                    chip(
                        Some("edit-find-symbolic"),
                        "Scan Home",
                        Some(Action::Scan),
                        p,
                        false,
                    ),
                    "storage-scan",
                ),
                fill(),
                tool(
                    "folder-open-symbolic",
                    "Open this disk",
                    Action::Inspect(volume.root.clone()),
                    p.muted,
                ),
            ],
            6,
        );
        down(
            vec![
                across(head, 8),
                pad(),
                across(vec![graphs::capacity(volume, p, ring), wide(details)], 12),
                pad(),
                actions,
            ],
            3,
        )
    }

    pub(super) fn network(&self) -> Card {
        let p = self.p;
        let traffic = &self.state.traffic;
        let Some(sample) = traffic.latest.as_ref() else {
            return self.message(
                Widget::Network,
                if traffic.points.is_empty() {
                    "Finding the active connection…"
                } else {
                    "Offline · waiting for a connection."
                },
                None,
            );
        };
        let top = across(
            vec![
                graphs::network(p.accent),
                wide(line(&sample.link.name, 16., p.foreground)),
                line(sample.quality.clone().unwrap_or_default(), 12., p.muted),
            ],
            7,
        );
        let rates = traffic.points.back().copied().flatten();
        let figure = |i: usize, arrow: &str, color: Color| {
            let value = rates
                .map(|r| format!("{}/s", bytes(r[i].max(0.) as u64)))
                .unwrap_or_else(|| "—".into());
            wide(across(
                vec![
                    line(arrow, 17., color),
                    line(value, if self.w > 285. { 18. } else { 15. }, p.foreground),
                ],
                4,
            ))
        };
        let mut pieces = vec![
            top,
            across(
                vec![
                    figure(0, "↓", p.accent),
                    figure(1, "↑", graphs::upload_color(p)),
                ],
                12,
            ),
        ];
        let totals = self.config.network.show_totals;
        let chart = (self.h - if totals { 120. } else { 98. }).clamp(24., 140.);
        pieces.push(graphs::rates(traffic, p, chart));
        if totals {
            let totals = format!(
                "Measured today   ↓ {}   ↑ {}",
                bytes(traffic.today[0]),
                bytes(traffic.today[1])
            );
            pieces.push(line(totals, if self.w < 272. { 11. } else { 12. }, p.muted));
        }
        let duration = if rates.is_none() {
            "Measuring…".to_owned()
        } else if traffic.points.iter().skip(1).any(Option::is_none) {
            "Gaps in data".to_owned()
        } else {
            format!("Last {} s", traffic.points.iter().flatten().count() * 2)
        };
        let probe = if sample.link.gateway.is_none() {
            line("No IPv4 router", 12., p.muted)
        } else if traffic.probing {
            line("Testing router…", 12., p.muted)
        } else {
            let label = match traffic.latency {
                Some(Ok(ms)) => format!("Router  {ms:.1} ms"),
                Some(Err(_)) => "No reply · Retry".into(),
                None => "Test router".into(),
            };
            identified(
                chip(
                    None,
                    label,
                    Some(Action::Ping(sample.link.clone())),
                    p,
                    false,
                ),
                "network-probe",
            )
        };
        pieces.push(pad());
        pieces.push(across(vec![wide(line(duration, 12., p.muted)), probe], 4));
        down(pieces, 5)
    }

    pub(super) fn github(&self) -> Card {
        let p = self.p;
        let hub = &self.state.github;
        let w = Widget::Github;
        let Some(repo) = self.config.github.repository.as_ref() else {
            return self.setup(
                w,
                "Follow pull requests, checks and activity.",
                "Choose repository",
            );
        };
        let open = |page: &str| Action::GitOpen(repo.clone(), page.into());
        let refresh = if hub.refreshing {
            line("Updating…", 12., p.muted)
        } else {
            identified(
                tool(
                    "view-refresh-symbolic",
                    "Refresh GitHub",
                    Action::GitRefresh,
                    p.muted,
                ),
                "github-refresh",
            )
        };
        let head = across(
            vec![
                graphs::branch(p.accent),
                wide(press(
                    line(&repo.name, 16., p.foreground),
                    Some(open("")),
                    "Open repository",
                )),
                refresh,
            ],
            6,
        );
        let Some(snapshot) = hub
            .snapshot
            .as_ref()
            .filter(|_| hub.repository.as_ref() == Some(repo))
        else {
            let mut body = vec![
                head,
                pad(),
                label(hub.error.unwrap_or("Checking GitHub…"), 13., p.muted),
                pad(),
            ];
            if hub.error.is_some() {
                body.push(chip(
                    None,
                    "Edit repository",
                    Some(Action::Settings(w)),
                    p,
                    false,
                ));
            }
            return down(body, 6);
        };
        let mut parts = vec![head];
        let notice = hub.error.or(snapshot.warning);
        let concise = self.h < 194.;
        let can_show_chart = self.config.github.show_chart && (notice.is_none() || !concise);
        let has_chart = can_show_chart && snapshot.chart.is_some();
        let gap = if concise { 5 } else { 7 };
        let fixed = 28.
            + 22.
            + 21.
            + 3. * f32::from(gap)
            + if notice.is_some() {
                15. + f32::from(gap)
            } else {
                0.
            };
        let remaining = self.h - fixed;
        let max_rows = ((remaining - if has_chart { 43. + f32::from(gap) } else { 0. })
            / (20. + f32::from(gap)))
        .floor()
        .max(0.) as usize;
        let details = max_rows
            .min(snapshot.pulls.len())
            .min(if has_chart && self.h < 230. { 1 } else { 4 });
        if can_show_chart && let Some(chart) = &snapshot.chart {
            let n: u32 = chart.days.iter().map(|d| u32::from(*d)).sum();
            let total = if chart.truncated {
                format!("{n}+")
            } else {
                n.to_string()
            };
            let title = if chart.personal {
                "Your contributions"
            } else {
                "Repository commits"
            };
            let height = (remaining - details as f32 * (20. + f32::from(gap)) - f32::from(gap))
                .clamp(41., 90.);
            let counts = down(
                vec![
                    line(
                        format!("{total} in 6 weeks"),
                        if concise { 15. } else { 19. },
                        p.foreground,
                    ),
                    line(title, 12., p.muted),
                ],
                2,
            );
            parts.push(across(
                vec![graphs::activity(chart, p, height), wide(counts)],
                14,
            ));
        }
        if let Some(reason) = notice {
            let title = if hub.error.is_some() {
                format!(
                    "From {} · {reason}",
                    crate::config::time_of_day(&snapshot.checked, self.config.clock.format_24h)
                )
            } else {
                reason.to_owned()
            };
            parts.push(press(
                line(title, 12., warning()),
                Some(Action::Settings(w)),
                reason,
            ));
        }
        parts.push(pad());
        if let Some(run) = &snapshot.run {
            let tone = if run.status == github::Build::Failed {
                warning()
            } else {
                p.accent
            };
            let status = run.status.label();
            let run_row = across(
                vec![
                    wide(line(&run.name, 13., p.foreground)),
                    tinted(
                        line(status, 12., tone),
                        Color { a: 0.10, ..tone },
                        tone,
                        [3, 8],
                        12.,
                    ),
                ],
                8,
            );
            parts.push(identified(
                row_action(
                    run_row,
                    Some(open(&format!("/actions/runs/{}", run.id))),
                    "Open workflow run",
                ),
                "github-check",
            ));
        } else {
            parts.push(press(
                line("View workflows", 13., p.accent),
                Some(open("/actions")),
                "Open workflows",
            ));
        }
        let count = snapshot.pulls.len();
        let caption = match count {
            0 => "No open pull requests".into(),
            1 => "1 pull request".into(),
            21.. => "20+ pull requests".into(),
            n => format!("{n} pull requests"),
        };
        let mut bottom = vec![wide(row_action(
            line(caption, 13., p.foreground),
            Some(open("/pulls")),
            "Open pull requests",
        ))];
        let mut requests = Vec::new();
        for (i, pr) in snapshot.pulls.iter().take(details.max(1)).enumerate() {
            let number = format!("{}#{}", if pr.draft { "Draft " } else { "" }, pr.number);
            let badge = tinted(
                line(number, 12., p.accent),
                Color {
                    a: 0.10,
                    ..p.accent
                },
                p.accent,
                [2, 7],
                10.,
            );
            let id = if i == 0 {
                "github-latest".into()
            } else {
                format!("github-pr-{}", pr.number)
            };
            let link = Some(open(&format!("/pull/{}", pr.number)));
            let name = format!("Open pull request {} {}", pr.number, pr.title);
            if details == 0 {
                bottom.push(identified(press(badge, link, name), id));
            } else {
                let content = across(
                    vec![
                        badge,
                        wide(line(&pr.title, 13., p.foreground)),
                        ink_icon("go-next-symbolic", 13, p.muted),
                    ],
                    8,
                );
                requests.push(identified(row_action(content, link, name), id));
            }
        }
        if details > 0 && hub.error.is_none() {
            bottom.push(line(
                crate::config::time_of_day(&snapshot.checked, self.config.clock.format_24h),
                12.,
                p.muted,
            ));
        }
        parts.push(across(bottom, 6));
        parts.extend(requests);
        down(parts, gap)
    }
}
