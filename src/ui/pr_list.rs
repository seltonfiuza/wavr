use chrono::Utc;
use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, LoadStatus, Message, pr_list_scroll_id, username_input_id};
use crate::domain::filter::{PrScope, StateFilter};
use crate::domain::pr::{
    CheckState, PrState, PullRequestSummary, ReviewDecision, format_relative_time,
};
use crate::ui::theme;

const MAX_CARD_LABELS: usize = 4;

pub fn view<'a>(app: &'a App, visible_prs: Vec<&'a PullRequestSummary>) -> Element<'a, Message> {
    let heading_title = match &app.selected_repo {
        Some(repo) => format!("PRs — {}", repo.as_str()),
        None => "All Pull Requests".to_string(),
    };

    let count_label = if matches!(app.status, LoadStatus::Loading) && !app.all_prs.is_empty() {
        format!("Refreshing... ({} shown)", visible_prs.len())
    } else if app.total_count > app.all_prs.len() {
        format!(
            "{} shown · {} of {} loaded",
            visible_prs.len(),
            app.all_prs.len(),
            app.total_count
        )
    } else if visible_prs.len() != app.all_prs.len() {
        format!("{} of {} shown", visible_prs.len(), app.all_prs.len())
    } else {
        format!("{} PRs", visible_prs.len())
    };

    let has_active_filter = app.selected_repo.is_some() || !app.search_query.trim().is_empty();

    let auto_enabled = app.auto_refresh_interval.seconds().is_some();
    let auto_btn_label = format!("Auto: {}", app.auto_refresh_interval.short_label());

    let mut header = row![
        text(heading_title)
            .size(15)
            .color(theme::palette().text_primary)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
        text(count_label)
            .size(12)
            .color(theme::palette().text_muted),
        button(text(auto_btn_label).size(11.5).color(if auto_enabled {
            theme::palette().color_open
        } else {
            theme::palette().text_muted
        }),)
        .padding([3, 8])
        .style(theme::subtle_button_style)
        .on_press(Message::CycleAutoRefreshInterval),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if has_active_filter {
        header = header.push(
            button(text("Reset").size(11.5))
                .padding([3, 8])
                .style(theme::ghost_button_style)
                .on_press(Message::ClearFilters),
        );
    }

    // Contextual query controls (username, scope, state) right in the PR Explorer pane
    let username_input = text_input("GitHub username...", &app.username_input)
        .id(username_input_id())
        .on_input(Message::UsernameChanged)
        .on_submit(Message::FetchPrs)
        .padding([5, 9])
        .size(12.5)
        .style(theme::input_style)
        .width(Length::Fixed(160.0));

    let show_me_btn = app.viewer_login.as_deref().is_some_and(|viewer| {
        !viewer.eq_ignore_ascii_case(app.username_input.trim().trim_start_matches('@'))
    });

    let scope_picker = pick_list(PrScope::ALL, Some(app.scope), Message::ScopeChanged)
        .padding([5, 9])
        .text_size(12.5)
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style)
        .width(Length::Fixed(148.0));

    let state_picker = pick_list(
        StateFilter::ALL,
        Some(app.state_filter),
        Message::StateFilterChanged,
    )
    .padding([5, 9])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(92.0));

    let mut query_controls: Vec<Element<'a, Message>> = vec![username_input.into()];
    if show_me_btn && let Some(viewer) = &app.viewer_login {
        query_controls.push(
            button(text(format!("@{viewer}")).size(11.5))
                .padding([5, 8])
                .style(theme::subtle_button_style)
                .on_press(Message::UseViewerLogin)
                .into(),
        );
    }
    query_controls.push(scope_picker.into());
    query_controls.push(state_picker.into());

    let query_bar = row(query_controls)
        .spacing(7)
        .align_y(Alignment::Center)
        .wrap();

    let body: Element<'a, Message> = match &app.status {
        LoadStatus::Loading if app.all_prs.is_empty() => container(
            column![
                text(format!(
                    "Fetching pull requests from {}...",
                    app.active_server.name
                ))
                .size(14)
                .color(theme::palette().text_primary),
                text(format!("Querying {} · {}", app.scope, app.state_filter))
                    .size(12)
                    .color(theme::palette().text_muted),
            ]
            .spacing(6),
        )
        .padding(24)
        .width(Length::Fill)
        .style(theme::section_card_style)
        .into(),
        LoadStatus::Error(err) if app.all_prs.is_empty() => container(
            column![
                text("Could not load pull requests")
                    .size(15)
                    .color(theme::palette().color_closed),
                text(err)
                    .size(13)
                    .color(theme::palette().text_secondary)
                    .wrapping(text::Wrapping::WordOrGlyph),
                button(text("Retry").size(13))
                    .padding([6, 14])
                    .style(theme::open_button_style(false))
                    .on_press(Message::FetchPrs),
            ]
            .spacing(10),
        )
        .padding(20)
        .width(Length::Fill)
        .style(theme::banner_style(theme::palette().color_closed))
        .into(),
        _ if visible_prs.is_empty() => {
            let mut empty_col = column![].spacing(10);
            if app.all_prs.is_empty() {
                let msg = if app.username_input.trim().is_empty() {
                    "Enter a GitHub username above and press Refresh."
                } else {
                    "No pull requests matched this query."
                };
                empty_col = empty_col.push(
                    text(msg)
                        .size(14)
                        .color(theme::palette().text_muted)
                        .wrapping(text::Wrapping::WordOrGlyph),
                );
            } else {
                empty_col = empty_col
                    .push(
                        text("No pull requests match the current repository or text filter.")
                            .size(14)
                            .color(theme::palette().text_muted)
                            .wrapping(text::Wrapping::WordOrGlyph),
                    )
                    .push(
                        button(text("Clear Filters").size(12.5))
                            .padding([6, 14])
                            .style(theme::subtle_button_style)
                            .on_press(Message::ClearFilters),
                    );
            }
            container(empty_col)
                .padding(24)
                .width(Length::Fill)
                .style(theme::section_card_style)
                .into()
        }
        _ => {
            let now = Utc::now();
            let opened_key = app.opened_pr.as_ref().map(|o| &o.key);
            let highlighted_key = app.highlighted_pr.as_ref();
            let show_repo_name = app.selected_repo.is_none();

            let mut list_col = column![]
                .spacing(8)
                .width(Length::Fill)
                .padding(theme::scroll_padding());

            for pr in visible_prs {
                let is_opened = opened_key == Some(&pr.key);
                let is_highlighted = highlighted_key == Some(&pr.key);
                list_col =
                    list_col.push(pr_card(pr, is_opened, is_highlighted, show_repo_name, now));
            }

            if app.has_next_page {
                let is_loading = matches!(app.status, LoadStatus::Loading);
                let mut load_more = button(
                    text(if is_loading {
                        "Loading more..."
                    } else {
                        "Load more PRs"
                    })
                    .size(13),
                )
                .padding([8, 16])
                .style(theme::subtle_button_style);

                if !is_loading {
                    load_more = load_more.on_press(Message::LoadMorePrs);
                }

                list_col = list_col.push(container(load_more).padding([6, 0]));
            }

            scrollable(list_col)
                .id(pr_list_scroll_id())
                .direction(theme::thin_scrollbar())
                .style(theme::scrollable_style)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    };

    column![header, query_bar, body]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn pr_card<'a>(
    pr: &'a PullRequestSummary,
    is_opened: bool,
    is_highlighted: bool,
    show_repo_name: bool,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let (state_text, state_color) = if pr.is_draft && pr.state == PrState::Open {
        ("Draft", theme::palette().color_draft)
    } else {
        let color = match pr.state {
            PrState::Open => theme::palette().color_open,
            PrState::Merged => theme::palette().color_merged,
            PrState::Closed => theme::palette().color_closed,
        };
        (pr.state.label(), color)
    };

    let mut top_row = row![
        container(text(state_text).size(10.5))
            .padding([2, 7])
            .style(theme::pill_style(state_color)),
        text(format!("#{}", pr.number))
            .size(12.5)
            .color(theme::palette().text_muted),
        text(&pr.title)
            .size(13.5)
            .color(theme::palette().text_primary)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    if is_opened {
        top_row = top_row.push(
            container(text("Viewing").size(10.5))
                .padding([2, 7])
                .style(theme::pill_style(theme::palette().color_accent)),
        );
    }

    let mut badges: Vec<Element<'a, Message>> = Vec::new();

    if show_repo_name {
        badges.push(
            text(pr.repo.as_str())
                .size(12)
                .color(theme::palette().color_accent)
                .wrapping(text::Wrapping::WordOrGlyph)
                .into(),
        );
    }

    badges.push(
        text(format!("@{}", pr.author))
            .size(12)
            .color(theme::palette().text_secondary)
            .into(),
    );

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
        text(format!("· {}", format_relative_time(pr.updated_at, now)))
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
