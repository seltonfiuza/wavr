use iced::widget::{
    button, column, container, rich_text, row, rule, scrollable, span, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message, SidebarSection};
use crate::domain::filter::{filter_repos, normalize_repo_input};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = theme::palette();
    let need_review_selected = app.active_section == SidebarSection::NeedReview;
    let unseen_count = app.unseen_watch_prs.len();
    let visible_watch_count = app.visible_watch_prs().len();

    let need_review_badge_text = if unseen_count > 0 {
        format!("{unseen_count} new")
    } else {
        format!("{visible_watch_count}")
    };
    let need_review_badge_color = if unseen_count > 0 {
        p.color_open
    } else if need_review_selected {
        p.color_accent
    } else {
        p.text_muted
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
                        p.text_primary
                    } else {
                        p.text_secondary
                    })
                    .width(Length::Fill),
                container(text(need_review_badge_text).size(10.5))
                    .padding([1, 7])
                    .style(theme::pill_style(need_review_badge_color)),
            ]
            .align_y(Alignment::Center)
            .spacing(6),
            text(watch_hint).size(11).color(p.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::repo_tab_button_style(need_review_selected))
    .on_press(Message::SelectSidebarSection(SidebarSection::NeedReview));

    let agent_selected = app.active_section == SidebarSection::Agent;
    let running_agents = app.running_agent_count();
    let agent_badge_text = if running_agents > 0 {
        format!("{running_agents} running")
    } else if !app.agent_threads.is_empty() {
        format!("{}", app.agent_threads.len())
    } else {
        format!("{}", app.agents.len())
    };
    let agent_badge_color = if running_agents > 0 {
        p.color_open
    } else if agent_selected {
        p.color_accent
    } else {
        p.text_muted
    };
    let agent_hint = if running_agents > 0 {
        "Streaming review...".to_string()
    } else if app.agents.is_empty() {
        "Register claude, omp, agy...".to_string()
    } else {
        format!(
            "{} {}",
            app.agents.len(),
            if app.agents.len() == 1 {
                "agent ready"
            } else {
                "agents ready"
            }
        )
    };

    let agent_tab = button(
        column![
            row![
                text("Agent")
                    .size(13)
                    .color(if agent_selected {
                        p.text_primary
                    } else {
                        p.text_secondary
                    })
                    .width(Length::Fill),
                container(text(agent_badge_text).size(10.5))
                    .padding([1, 7])
                    .style(theme::pill_style(agent_badge_color)),
            ]
            .align_y(Alignment::Center)
            .spacing(6),
            text(agent_hint).size(11).color(p.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::repo_tab_button_style(agent_selected))
    .on_press(Message::SelectSidebarSection(SidebarSection::Agent));

    // === Starred Repositories Header + Inline Fuzzy Adder ===
    let starred_header = row![
        text("★ STARRED")
            .size(11)
            .color(p.color_warn)
            .width(Length::Fill),
        button(
            text(if app.show_star_repo_input {
                "×"
            } else {
                "+ Add"
            })
            .size(11)
        )
        .padding([2, 7])
        .style(theme::subtle_button_style)
        .on_press(Message::ToggleStarRepoInput),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut starred_section = column![starred_header].spacing(6).width(Length::Fill);

    if app.show_star_repo_input {
        let star_input = text_input("Fuzzy search or owner/repo...", &app.star_repo_input)
            .on_input(Message::StarRepoInputChanged)
            .on_submit(Message::AddStarredRepo)
            .padding([5, 8])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fill);

        let mut adder_col = column![star_input].spacing(5).width(Length::Fill);

        if let Some(err) = &app.star_repo_error {
            adder_col = adder_col.push(
                text(err)
                    .size(11)
                    .color(p.color_closed)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
        }

        let query_trimmed = app.star_repo_input.trim();
        let explicit = normalize_repo_input(query_trimmed).ok();
        let suggestions = app.fuzzy_star_suggestions(5);

        let mut picks = column![].spacing(3).width(Length::Fill);
        for (idx, repo) in suggestions.iter().enumerate() {
            let is_top = idx == 0 && !query_trimmed.is_empty() && explicit.is_none();
            let label_el: Element<'_, Message> = match repo.split_owner_repo() {
                Some((owner, name)) => rich_text::<(), Message, _, _>([
                    span(format!("{owner}/")).size(11).color(p.text_muted),
                    span(name.to_string()).size(12).color(p.text_primary),
                ])
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill)
                .into(),
                None => text(repo.as_str().to_string())
                    .size(12)
                    .color(p.text_primary)
                    .width(Length::Fill)
                    .into(),
            };

            picks = picks.push(
                button(
                    row![label_el, text("+").size(12).color(p.color_accent)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .padding([4, 7])
                .width(Length::Fill)
                .style(theme::pr_card_button_style(false, is_top))
                .on_press(Message::QuickStarRepo(repo.clone())),
            );
        }

        if let Some(explicit_repo) = explicit {
            let already_listed = suggestions
                .iter()
                .any(|r| r.as_str().eq_ignore_ascii_case(explicit_repo.as_str()));
            if !already_listed && !app.is_repo_starred(&explicit_repo) {
                picks = picks.push(
                    button(
                        row![
                            text(format!("+ Star {}", explicit_repo.as_str()))
                                .size(11.5)
                                .color(p.text_primary)
                                .wrapping(text::Wrapping::WordOrGlyph)
                                .width(Length::Fill),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 7])
                    .width(Length::Fill)
                    .style(theme::pr_card_button_style(false, true))
                    .on_press(Message::QuickStarRepo(explicit_repo)),
                );
            }
        } else if suggestions.is_empty() {
            picks = picks.push(
                text(if app.accessible_repos_loading {
                    "Loading repositories..."
                } else {
                    "Type owner/repo and press Enter"
                })
                .size(11)
                .color(p.text_muted),
            );
        }

        adder_col = adder_col.push(
            container(picks)
                .padding(5)
                .width(Length::Fill)
                .style(theme::diff_box_style),
        );

        starred_section = starred_section.push(adder_col);
    }

    let in_repos = app.active_section == SidebarSection::Repositories;

    // Scrollable body combines Starred list + Repositories list smoothly
    let mut list_col = column![]
        .spacing(4)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    if app.starred_repos.is_empty() {
        if !app.show_star_repo_input {
            list_col = list_col.push(
                text("Pin repos here (even with 0 PRs)")
                    .size(11.5)
                    .color(p.text_muted),
            );
        }
    } else {
        for repo in &app.starred_repos {
            let is_selected = in_repos
                && app
                    .selected_repo
                    .as_ref()
                    .is_some_and(|sel| sel.as_str().eq_ignore_ascii_case(repo.as_str()));
            let count = app.pr_count_for_repo(repo);

            let label_el: Element<'_, Message> = match repo.split_owner_repo() {
                Some((owner, name)) => rich_text::<(), Message, _, _>([
                    span(format!("{owner}/")).size(11.5).color(p.text_muted),
                    span(name).size(12.5).color(if is_selected {
                        p.text_primary
                    } else {
                        p.text_secondary
                    }),
                ])
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill)
                .into(),
                None => text(repo.as_str())
                    .size(12.5)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill)
                    .into(),
            };

            let repo_tab = button(
                row![
                    label_el,
                    container(text(format!("{count}")).size(10.5))
                        .padding([1, 6])
                        .style(theme::pill_style(if is_selected {
                            p.color_accent
                        } else {
                            p.text_muted
                        })),
                ]
                .align_y(Alignment::Center)
                .spacing(5),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(theme::repo_tab_button_style(is_selected))
            .on_press(Message::RepoSelected(Some(repo.clone())));

            let remove_btn = button(text("×").size(12))
                .padding([4, 6])
                .style(theme::ghost_button_style)
                .on_press(Message::RemoveStarredRepo(repo.clone()));

            list_col = list_col.push(
                row![repo_tab, remove_btn]
                    .spacing(2)
                    .align_y(Alignment::Center),
            );
        }
    }

    // Repositories section inside the scrollable area
    let repos = &app.repos;
    let repos_header = row![
        text("REPOSITORIES")
            .size(11)
            .color(p.text_muted)
            .width(Length::Fill),
        container(text(format!("{}", repos.len())).size(10.5))
            .padding([1, 7])
            .style(theme::pill_style(p.text_muted)),
    ]
    .align_y(Alignment::Center);

    let mut repo_search_row = row![
        text_input("Filter repos...", &app.repo_search_query)
            .on_input(Message::RepoSearchChanged)
            .padding([5, 8])
            .size(12)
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

    let all_selected = in_repos && app.selected_repo.is_none();
    let all_button = button(
        row![
            text("All Repositories")
                .size(13)
                .color(if all_selected {
                    p.text_primary
                } else {
                    p.text_secondary
                })
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
            container(text(format!("{}", app.all_prs.len())).size(11))
                .padding([1, 7])
                .style(theme::pill_style(if all_selected {
                    p.color_accent
                } else {
                    p.text_muted
                })),
        ]
        .align_y(Alignment::Center)
        .spacing(6),
    )
    .width(Length::Fill)
    .padding([7, 10])
    .style(theme::repo_tab_button_style(all_selected))
    .on_press(Message::RepoSelected(None));

    list_col = list_col
        .push(container(rule::horizontal(1).style(theme::rule_style)).padding([6, 0]))
        .push(repos_header)
        .push(container(repo_search_row).padding([4, 0]))
        .push(all_button);

    let filtered = filter_repos(repos, &app.repo_search_query);

    if filtered.is_empty() && !repos.is_empty() {
        list_col = list_col.push(
            container(
                text("No matching repositories")
                    .size(12)
                    .color(p.text_muted),
            )
            .padding([10, 8]),
        );
    } else {
        for repo_summary in filtered {
            let is_selected = in_repos
                && app.selected_repo.as_ref().is_some_and(|sel| {
                    sel.as_str()
                        .eq_ignore_ascii_case(repo_summary.repo.as_str())
                });
            let repo_id = repo_summary.repo.clone();

            let label_el: Element<'_, Message> =
                if let Some((owner, name)) = repo_summary.repo.split_owner_repo() {
                    rich_text::<(), Message, _, _>([
                        span(format!("{owner}/")).size(12).color(p.text_muted),
                        span(name).size(13).color(if is_selected {
                            p.text_primary
                        } else {
                            p.text_secondary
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
                            p.color_accent
                        } else {
                            p.text_muted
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
        column![need_review_tab, agent_tab]
            .spacing(4)
            .width(Length::Fill),
        rule::horizontal(1).style(theme::rule_style),
        starred_section,
        scrollable(list_col)
            .direction(theme::thin_scrollbar())
            .style(theme::scrollable_style)
            .width(Length::Fill)
            .height(Length::Fill),
        rule::horizontal(1).style(theme::rule_style),
        footer,
    ]
    .spacing(9)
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
