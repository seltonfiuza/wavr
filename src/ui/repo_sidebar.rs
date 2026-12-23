use iced::widget::{
    button, column, container, rich_text, row, rule, scrollable, span, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message, SidebarSection};
use crate::domain::filter::filter_repos;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let need_review_selected = app.active_section == SidebarSection::NeedReview;
    let unseen_count = app.unseen_watch_prs.len();
    let visible_watch_count = app.visible_watch_prs().len();

    let need_review_badge_text = if unseen_count > 0 {
        format!("{unseen_count} new")
    } else {
        format!("{visible_watch_count}")
    };
    let need_review_badge_color = if unseen_count > 0 {
        theme::palette().color_open
    } else if need_review_selected {
        theme::palette().color_accent
    } else {
        theme::palette().text_muted
    };

    let watch_hint = if app.watched_repos.is_empty() {
        "Watch repos for alerts".to_string()
    } else {
        format!(
            "Watching {} {}",
            app.watched_repos.len(),
            if app.watched_repos.len() == 1 {
                "repo"
            } else {
                "repos"
            }
        )
    };

    let need_review_tab = button(
        column![
            row![
                text("Need Review")
                    .size(13)
                    .color(if need_review_selected {
                        theme::palette().text_primary
                    } else {
                        theme::palette().text_secondary
                    })
                    .width(Length::Fill),
                container(text(need_review_badge_text).size(10.5))
                    .padding([1, 7])
                    .style(theme::pill_style(need_review_badge_color)),
            ]
            .align_y(Alignment::Center)
            .spacing(6),
            text(watch_hint).size(11).color(theme::palette().text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::repo_tab_button_style(need_review_selected))
    .on_press(Message::SelectSidebarSection(SidebarSection::NeedReview));

    let repos = &app.repos;
    let header = row![
        text("REPOSITORIES")
            .size(11.5)
            .color(theme::palette().text_muted)
            .width(Length::Fill),
        container(text(format!("{}", repos.len())).size(11))
            .padding([1, 7])
            .style(theme::pill_style(theme::palette().text_muted)),
    ]
    .align_y(Alignment::Center);

    let mut repo_search_row = row![
        text_input("Filter repos...", &app.repo_search_query)
            .on_input(Message::RepoSearchChanged)
            .padding([5, 8])
            .size(12.5)
            .style(theme::input_style)
            .width(Length::Fill),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    if !app.repo_search_query.is_empty() {
        repo_search_row = repo_search_row.push(
            button(text("×").size(13))
                .padding([3, 7])
                .style(theme::ghost_button_style)
                .on_press(Message::RepoSearchChanged(String::new())),
        );
    }

    let in_repos = app.active_section == SidebarSection::Repositories;
    let all_selected = in_repos && app.selected_repo.is_none();
    let all_button = button(
        row![
            text("All Repositories")
                .size(13)
                .color(if all_selected {
                    theme::palette().text_primary
                } else {
                    theme::palette().text_secondary
                })
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
            container(text(format!("{}", app.all_prs.len())).size(11))
                .padding([1, 7])
                .style(theme::pill_style(if all_selected {
                    theme::palette().color_accent
                } else {
                    theme::palette().text_muted
                })),
        ]
        .align_y(Alignment::Center)
        .spacing(6),
    )
    .width(Length::Fill)
    .padding([7, 10])
    .style(theme::repo_tab_button_style(all_selected))
    .on_press(Message::RepoSelected(None));

    let filtered = filter_repos(repos, &app.repo_search_query);

    let mut list_col = column![all_button]
        .spacing(4)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    if filtered.is_empty() && !repos.is_empty() {
        list_col = list_col.push(
            container(
                text("No matching repositories")
                    .size(12)
                    .color(theme::palette().text_muted),
            )
            .padding([10, 8]),
        );
    } else {
        for repo_summary in filtered {
            let is_selected = in_repos && app.selected_repo.as_ref() == Some(&repo_summary.repo);
            let repo_id = repo_summary.repo.clone();

            let label_el: Element<'_, Message> =
                if let Some((owner, name)) = repo_summary.repo.split_owner_repo() {
                    rich_text::<(), Message, _, _>([
                        span(format!("{owner}/"))
                            .size(12)
                            .color(theme::palette().text_muted),
                        span(name).size(13).color(if is_selected {
                            theme::palette().text_primary
                        } else {
                            theme::palette().text_secondary
                        }),
                    ])
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill)
                    .into()
                } else {
                    text(repo_summary.repo.as_str())
                        .size(13)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill)
                        .into()
                };

            let tab = button(
                row![
                    label_el,
                    container(text(format!("{}", repo_summary.count)).size(11))
                        .padding([1, 7])
                        .style(theme::pill_style(if is_selected {
                            theme::palette().color_accent
                        } else {
                            theme::palette().text_muted
                        })),
                ]
                .align_y(Alignment::Center)
                .spacing(6),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(theme::repo_tab_button_style(is_selected))
            .on_press(Message::RepoSelected(Some(repo_id)));

            list_col = list_col.push(tab);
        }
    }

    let p = theme::palette();
    let (auth_label, auth_color) = match (&app.auth, &app.rate_limit) {
        (Some(auth), Some(rl)) => {
            let color = if rl.remaining < 100 {
                p.color_closed
            } else if rl.remaining < 500 {
                p.color_warn
            } else {
                p.text_muted
            };
            (
                format!("{} · {}/{}", auth.source.label(), rl.remaining, rl.limit),
                color,
            )
        }
        (Some(auth), None) => (format!("Auth: {}", auth.source.label()), p.text_muted),
        (None, _) => ("No token".to_string(), p.color_closed),
    };

    let footer = column![
        row![
            button(
                text("Sessions")
                    .size(11.5)
                    .align_x(iced::alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .padding([5, 8])
            .width(Length::Fill)
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleSessionPanel),
            button(
                text("Servers")
                    .size(11.5)
                    .align_x(iced::alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .padding([5, 8])
            .width(Length::Fill)
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleServerPanel),
        ]
        .spacing(6)
        .width(Length::Fill),
        button(
            row![
                text(&app.active_server.name)
                    .size(11)
                    .color(p.text_secondary)
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill),
                text(auth_label).size(11).color(auth_color),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 8])
        .width(Length::Fill)
        .style(theme::ghost_button_style)
        .on_press(Message::ToggleAuthPanel),
    ]
    .spacing(6)
    .width(Length::Fill);

    let body = column![
        need_review_tab,
        rule::horizontal(1).style(theme::rule_style),
        header,
        repo_search_row,
        scrollable(list_col)
            .direction(theme::thin_scrollbar())
            .style(theme::scrollable_style)
            .width(Length::Fill)
            .height(Length::Fill),
        rule::horizontal(1).style(theme::rule_style),
        footer,
    ]
    .spacing(10)
    .width(Length::Fill)
    .height(Length::Fill);

    container(body)
        .padding(12)
        .width(Length::Fixed(255.0))
        .height(Length::Fill)
        .clip(true)
        .style(theme::sidebar_style)
        .into()
}
