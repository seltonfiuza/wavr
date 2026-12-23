use chrono::Utc;
use iced::widget::{
    button, checkbox, column, container, rich_text, row, scrollable, span, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::{App, LoadStatus, Message, pr_list_scroll_id};
use crate::domain::filter::normalize_repo_input;
use crate::domain::pr::{
    CheckState, PrState, PullRequestSummary, ReviewDecision, format_relative_time,
};
use crate::ui::theme;

const MAX_CARD_LABELS: usize = 4;

pub fn view<'a>(app: &'a App, visible_prs: Vec<&'a PullRequestSummary>) -> Element<'a, Message> {
    let now = Utc::now();
    let is_loading = matches!(app.watch_status, LoadStatus::Loading);
    let unseen_count = app.unseen_watch_prs.len();

    let poll_label = app.watch_poll_interval.short_label();
    let status_subtitle = if app.watched_repos.is_empty() {
        "Search and register repositories below to watch for PRs opened by teammates".to_string()
    } else if is_loading {
        format!("Checking {} watched repos...", app.watched_repos.len())
    } else if let Some(checked) = app.watch_last_checked {
        format!(
            "Watching {} {} · auto-checks every {poll_label} · checked {}",
            app.watched_repos.len(),
            if app.watched_repos.len() == 1 {
                "repo"
            } else {
                "repos"
            },
            format_relative_time(checked, now)
        )
    } else {
        format!(
            "Watching {} {} · auto-checks every {poll_label}",
            app.watched_repos.len(),
            if app.watched_repos.len() == 1 {
                "repo"
            } else {
                "repos"
            }
        )
    };

    let mut header_actions: Vec<Element<'a, Message>> = vec![
        button(
            text(if app.notify_on_new_pr {
                "Mac Alerts: On"
            } else {
                "Mac Alerts: Off"
            })
            .size(11.5)
            .color(if app.notify_on_new_pr {
                theme::palette().color_open
            } else {
                theme::palette().text_muted
            }),
        )
        .padding([5, 10])
        .style(theme::subtle_button_style)
        .on_press(Message::ToggleNotifyOnNewPr(!app.notify_on_new_pr))
        .into(),
        button(text("Test Alert").size(11.5))
            .padding([5, 10])
            .style(theme::subtle_button_style)
            .on_press(Message::SendTestNotification)
            .into(),
    ];

    if unseen_count > 0 {
        header_actions.push(
            button(text(format!("Mark Read ({unseen_count})")).size(11.5))
                .padding([5, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::MarkAllWatchedSeen)
                .into(),
        );
    }

    header_actions.push(
        button(
            text(if is_loading {
                "Checking..."
            } else {
                "Check Now"
            })
            .size(11.5),
        )
        .padding([5, 11])
        .style(theme::open_button_style(false))
        .on_press_maybe(
            (!is_loading && !app.watched_repos.is_empty()).then_some(Message::PollWatchedRepos),
        )
        .into(),
    );

    let header = row![
        column![
            text("Need Review")
                .size(16)
                .color(theme::palette().text_primary),
            text(status_subtitle)
                .size(11.5)
                .color(theme::palette().text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill),
        row(header_actions)
            .spacing(6)
            .align_y(Alignment::Center)
            .wrap(),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // Watch registration + fuzzy repo search card
    let mut add_repo_row = row![
        text_input(
            "Fuzzy search repos to watch (e.g. 'wavr', 'acbk', or owner/repo)...",
            &app.watch_repo_input,
        )
        .on_input(Message::WatchRepoInputChanged)
        .on_submit(Message::AddWatchedRepo)
        .padding([6, 10])
        .size(12.5)
        .style(theme::input_style)
        .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !app.watch_repo_input.is_empty() {
        add_repo_row = add_repo_row.push(
            button(text("Clear").size(11.5))
                .padding([5, 8])
                .style(theme::ghost_button_style)
                .on_press(Message::WatchRepoInputChanged(String::new())),
        );
    }

    let query_trimmed = app.watch_repo_input.trim();
    let explicit_repo = normalize_repo_input(query_trimmed).ok();
    let fuzzy_matches = app.fuzzy_watch_suggestions(6);
    let can_submit =
        !query_trimmed.is_empty() && (explicit_repo.is_some() || !fuzzy_matches.is_empty());

    add_repo_row = add_repo_row.push(
        button(text("Watch").size(12.5))
            .padding([6, 14])
            .style(theme::open_button_style(false))
            .on_press_maybe(can_submit.then_some(Message::AddWatchedRepo)),
    );

    let mut watch_box_col = column![add_repo_row].spacing(8).width(Length::Fill);

    if let Some(err) = &app.watch_repo_error {
        watch_box_col = watch_box_col.push(
            text(err)
                .size(11.5)
                .color(theme::palette().color_closed)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    }

    // Active fuzzy search results dropdown while typing
    if !query_trimmed.is_empty() {
        let mut results_col = column![].spacing(4).width(Length::Fill);
        let is_explicit = explicit_repo.is_some();

        for (idx, repo) in fuzzy_matches.iter().enumerate() {
            let is_top_enter = idx == 0 && !is_explicit;
            let label_el: Element<'a, Message> = match repo.split_owner_repo() {
                Some((owner, name)) => rich_text::<(), Message, _, _>([
                    span(format!("{owner}/"))
                        .size(12)
                        .color(theme::palette().text_muted),
                    span(name.to_string())
                        .size(12.5)
                        .color(theme::palette().text_primary),
                ])
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill)
                .into(),
                None => text(repo.as_str().to_string())
                    .size(12.5)
                    .color(theme::palette().text_primary)
                    .width(Length::Fill)
                    .into(),
            };

            let mut item_row = row![label_el].spacing(8).align_y(Alignment::Center);
            if is_top_enter {
                item_row =
                    item_row.push(text("Enter").size(10.5).color(theme::palette().text_muted));
            }
            item_row = item_row.push(
                container(text("+ Watch").size(10.5))
                    .padding([1, 7])
                    .style(theme::pill_style(theme::palette().color_accent)),
            );

            results_col = results_col.push(
                button(item_row)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(theme::pr_card_button_style(false, is_top_enter))
                    .on_press(Message::QuickWatchRepo(repo.clone())),
            );
        }

        if let Some(explicit) = explicit_repo {
            let already_listed = fuzzy_matches
                .iter()
                .any(|r| r.as_str().eq_ignore_ascii_case(explicit.as_str()));
            let already_watched = app
                .watched_repos
                .iter()
                .any(|r| r.as_str().eq_ignore_ascii_case(explicit.as_str()));
            if !already_listed && !already_watched {
                results_col = results_col.push(
                    button(
                        row![
                            text(format!("Watch {}", explicit.as_str()))
                                .size(12.5)
                                .color(theme::palette().text_primary)
                                .width(Length::Fill),
                            text("Enter").size(10.5).color(theme::palette().text_muted),
                            container(text("+ Add").size(10.5))
                                .padding([1, 7])
                                .style(theme::pill_style(theme::palette().color_open)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(theme::pr_card_button_style(false, true))
                    .on_press(Message::QuickWatchRepo(explicit)),
                );
            }
        } else if fuzzy_matches.is_empty() {
            results_col = results_col.push(
                text(if app.accessible_repos_loading {
                    "Loading your repositories... or enter full owner/repo."
                } else {
                    "No fuzzy match in your accessible repos — enter full owner/repo or GitHub URL."
                })
                .size(11.5)
                .color(theme::palette().text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
            );
        }

        watch_box_col = watch_box_col.push(
            container(results_col)
                .padding(6)
                .width(Length::Fill)
                .style(theme::diff_box_style),
        );
    }

    // Registered watched repo pills
    if !app.watched_repos.is_empty() {
        let watched_chips: Vec<Element<'a, Message>> = app
            .watched_repos
            .iter()
            .map(|repo| {
                container(
                    row![
                        text(repo.as_str())
                            .size(11.5)
                            .color(theme::palette().text_primary),
                        button(text("×").size(12))
                            .padding([0, 5])
                            .style(theme::ghost_button_style)
                            .on_press(Message::RemoveWatchedRepo(repo.clone())),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([2, 6])
                .style(theme::pill_style(theme::palette().color_accent))
                .into()
            })
            .collect();

        watch_box_col = watch_box_col.push(
            row(watched_chips)
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap(),
        );
    }

    // Quick-add suggestions when search box is empty
    if query_trimmed.is_empty() {
        if !fuzzy_matches.is_empty() {
            let mut quick_items: Vec<Element<'a, Message>> = vec![
                text("Quick watch:")
                    .size(11)
                    .color(theme::palette().text_muted)
                    .into(),
            ];
            for repo in fuzzy_matches.iter().take(5) {
                quick_items.push(
                    button(text(format!("+ {}", repo.as_str())).size(11))
                        .padding([2, 8])
                        .style(theme::subtle_button_style)
                        .on_press(Message::QuickWatchRepo(repo.clone()))
                        .into(),
                );
            }
            watch_box_col = watch_box_col.push(
                row(quick_items)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .wrap(),
            );
        } else if app.accessible_repos_loading {
            watch_box_col = watch_box_col.push(
                text("Loading accessible repositories for fuzzy search...")
                    .size(11)
                    .color(theme::palette().text_muted),
            );
        }
    }

    let watch_card = container(watch_box_col)
        .padding([10, 12])
        .width(Length::Fill)
        .style(theme::section_card_style);

    // Filter row: always hides our own PRs
    let hiding_label = match app.current_user_login() {
        Some(me) => format!(
            "{} open {} from others (hiding @{me})",
            visible_prs.len(),
            if visible_prs.len() == 1 { "PR" } else { "PRs" }
        ),
        None => format!(
            "{} open {} from others",
            visible_prs.len(),
            if visible_prs.len() == 1 { "PR" } else { "PRs" }
        ),
    };

    let filters_row = row![
        checkbox(app.watch_exclude_drafts)
            .label("Hide drafts")
            .text_size(12)
            .size(15)
            .on_toggle(Message::ToggleWatchExcludeDrafts),
        text(hiding_label)
            .size(12)
            .color(theme::palette().text_muted)
            .width(Length::Fill),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let body: Element<'a, Message> = if app.watched_repos.is_empty() {
        container(
            column![
                text("No repositories watched yet")
                    .size(14.5)
                    .color(theme::palette().text_primary),
                text(format!(
                    "Start typing above to fuzzy-search your repositories (or paste owner/repo). Wavr will monitor them every {} and notify you when teammates open new PRs.",
                    app.watch_poll_interval.short_label()
                ))
                    .size(12.5)
                    .color(theme::palette().text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            ]
            .spacing(6),
        )
        .padding(22)
        .width(Length::Fill)
        .style(theme::section_card_style)
        .into()
    } else {
        match &app.watch_status {
            LoadStatus::Loading if app.watch_prs.is_empty() => container(
                text("Checking watched repositories for open pull requests...")
                    .size(13.5)
                    .color(theme::palette().text_muted),
            )
            .padding(22)
            .width(Length::Fill)
            .style(theme::section_card_style)
            .into(),
            LoadStatus::Error(err) if app.watch_prs.is_empty() => container(
                column![
                    text("Could not check watched repositories")
                        .size(14.5)
                        .color(theme::palette().color_closed),
                    text(err)
                        .size(12.5)
                        .color(theme::palette().text_secondary)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    button(text("Retry").size(12.5))
                        .padding([6, 14])
                        .style(theme::open_button_style(false))
                        .on_press(Message::PollWatchedRepos),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(theme::banner_style(theme::palette().color_closed))
            .into(),
            _ if visible_prs.is_empty() => container(
                text(if app.watch_prs.iter().all(|p| app.is_my_pr(p)) {
                    "All clear! No open pull requests from other authors in your watched repositories."
                } else {
                    "No open pull requests match the current filter or search query."
                })
                .size(13.5)
                .color(theme::palette().text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding(22)
            .width(Length::Fill)
            .style(theme::section_card_style)
            .into(),
            _ => {
                let opened_key = app.opened_pr.as_ref().map(|o| &o.key);
                let highlighted_key = app.highlighted_pr.as_ref();

                let mut list_col = column![]
                    .spacing(8)
                    .width(Length::Fill)
                    .padding(theme::scroll_padding());

                if let LoadStatus::Error(err) = &app.watch_status {
                    list_col = list_col.push(
                        container(
                            text(format!("Last poll failed: {err}"))
                                .size(12)
                                .wrapping(text::Wrapping::WordOrGlyph),
                        )
                        .padding([7, 10])
                        .width(Length::Fill)
                        .style(theme::banner_style(theme::palette().color_warn)),
                    );
                }

                for pr in visible_prs {
                    let is_opened = opened_key == Some(&pr.key);
                    let is_highlighted = highlighted_key == Some(&pr.key);
                    let is_new = app.unseen_watch_prs.contains(&pr.key);
                    list_col = list_col.push(watch_pr_card(
                        pr,
                        is_opened,
                        is_highlighted,
                        is_new,
                        now,
                    ));
                }

                scrollable(list_col)
                    .id(pr_list_scroll_id())
                    .direction(theme::thin_scrollbar())
                    .style(theme::scrollable_style)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
        }
    };

    column![header, watch_card, filters_row, body]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn watch_pr_card<'a>(
    pr: &'a PullRequestSummary,
    is_opened: bool,
    is_highlighted: bool,
    is_new: bool,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let (state_text, state_color) = if pr.is_draft && pr.state == PrState::Open {
        ("Draft", theme::palette().color_draft)
    } else {
        ("Open", theme::palette().color_open)
    };

    let mut top_row = row![].spacing(7).align_y(Alignment::Center);

    if is_new {
        top_row = top_row.push(
            container(text("NEW").size(10))
                .padding([2, 6])
                .style(theme::pill_style(theme::palette().color_open)),
        );
    }

    top_row = top_row
        .push(
            container(text(state_text).size(10.5))
                .padding([2, 7])
                .style(theme::pill_style(state_color)),
        )
        .push(
            text(format!("#{}", pr.number))
                .size(12.5)
                .color(theme::palette().text_muted),
        )
        .push(
            text(&pr.title)
                .size(13.5)
                .color(theme::palette().text_primary)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        );

    if is_opened {
        top_row = top_row.push(
            container(text("Viewing").size(10.5))
                .padding([2, 7])
                .style(theme::pill_style(theme::palette().color_accent)),
        );
    }

    let mut badges: Vec<Element<'a, Message>> = vec![
        text(pr.repo.as_str())
            .size(12)
            .color(theme::palette().color_accent)
            .wrapping(text::Wrapping::WordOrGlyph)
            .into(),
        text(format!("@{}", pr.author))
            .size(12)
            .color(theme::palette().text_secondary)
            .into(),
    ];

    if let Some(check) = pr.check_state {
        let color = match check {
            CheckState::Success => theme::palette().color_open,
            CheckState::Pending | CheckState::Expected => theme::palette().color_warn,
            CheckState::Failure | CheckState::Error => theme::palette().color_closed,
        };
        badges.push(
            container(text(format!("CI: {}", check.label())).size(10.5))
                .padding([1, 7])
                .style(theme::pill_style(color))
                .into(),
        );
    }

    if let Some(review) = pr.review_decision {
        let color = match review {
            ReviewDecision::Approved => theme::palette().color_open,
            ReviewDecision::ChangesRequested => theme::palette().color_closed,
            ReviewDecision::ReviewRequired => theme::palette().color_warn,
        };
        badges.push(
            container(text(review.label()).size(10.5))
                .padding([1, 7])
                .style(theme::pill_style(color))
                .into(),
        );
    }

    badges.push(
        row![
            text(format!("+{}", pr.additions))
                .size(11.5)
                .color(theme::palette().color_open),
            text(format!("-{}", pr.deletions))
                .size(11.5)
                .color(theme::palette().color_closed),
        ]
        .spacing(4)
        .into(),
    );

    badges.push(
        text(format!(
            "· opened {}",
            format_relative_time(pr.created_at, now)
        ))
        .size(11.5)
        .color(theme::palette().text_muted)
        .into(),
    );

    let meta_row = row(badges).spacing(6).align_y(Alignment::Center).wrap();

    let mut card_col = column![top_row, meta_row].spacing(7).width(Length::Fill);

    if !pr.labels.is_empty() {
        let mut label_els: Vec<Element<'a, Message>> = pr
            .labels
            .iter()
            .take(MAX_CARD_LABELS)
            .map(|label| {
                let color =
                    theme::parse_hex_color(&label.color).unwrap_or(theme::palette().color_accent);
                container(text(&label.name).size(10.5))
                    .padding([1, 7])
                    .style(theme::pill_style(color))
                    .into()
            })
            .collect();

        if pr.labels.len() > MAX_CARD_LABELS {
            label_els.push(
                text(format!("+{}", pr.labels.len() - MAX_CARD_LABELS))
                    .size(10.5)
                    .color(theme::palette().text_muted)
                    .into(),
            );
        }

        card_col = card_col.push(row(label_els).spacing(5).align_y(Alignment::Center).wrap());
    }

    button(card_col)
        .padding([10, 12])
        .width(Length::Fill)
        .clip(true)
        .style(theme::pr_card_button_style(is_opened, is_highlighted))
        .on_press(Message::OpenPr(pr.key.clone()))
        .into()
}
