use chrono::Utc;
use iced::widget::{
    Space, button, column, container, markdown, pick_list, rich_text, row, rule, scrollable, span,
    text, text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::agent;
use crate::app::{DetailTab, Message, OpenedPrState, PendingPrConfirm, pr_detail_scroll_id};
use crate::config::AgentConfig;
use crate::domain::diff::{DiffLine, DiffLineKind};
use crate::domain::pr::{
    ChangedFile, CheckState, MergeMethod, MergeableState, PrAction, PrState, PullRequestDetail,
    PullRequestSummary, ReviewDecision, format_relative_time,
};
use crate::ui::theme;

pub fn view<'a>(
    opened: &'a OpenedPrState,
    fallback_summary: Option<&'a PullRequestSummary>,
    is_my_pr: bool,
    agents: &'a [AgentConfig],
    copied_key: Option<&'a str>,
) -> Element<'a, Message> {
    let now = Utc::now();
    let summary = opened
        .detail
        .as_ref()
        .map(|d| &d.summary)
        .or(fallback_summary);

    let url_for_actions = summary.map(|s| s.url.clone());

    let mut toolbar_actions: Vec<Element<'a, Message>> = vec![
        button(
            text(if opened.loading {
                "Refreshing..."
            } else {
                "Refresh"
            })
            .size(11.5),
        )
        .padding([4, 9])
        .style(theme::subtle_button_style)
        .on_press_maybe((!opened.loading).then_some(Message::RefreshOpenedPr))
        .into(),
    ];

    if let Some(url) = url_for_actions {
        let url_copy_key = format!("pr-url-{}", opened.key);
        let url_copied = copied_key == Some(url_copy_key.as_str());
        toolbar_actions.push(
            button(
                text(if url_copied { "Copied" } else { "Copy URL" })
                    .size(11.5)
                    .color(if url_copied {
                        theme::palette().color_open
                    } else {
                        theme::palette().text_primary
                    }),
            )
            .padding([4, 9])
            .style(theme::subtle_button_style)
            .on_press(Message::CopyText {
                key: url_copy_key,
                value: url.clone(),
            })
            .into(),
        );
        toolbar_actions.push(
            button(text("Browser").size(11.5))
                .padding([4, 9])
                .style(theme::subtle_button_style)
                .on_press(Message::OpenExternalUrl(url))
                .into(),
        );
    }

    toolbar_actions.push(
        button(text(if opened.expanded { "Split" } else { "Expand" }).size(11.5))
            .padding([4, 9])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleExpandPr)
            .into(),
    );
    toolbar_actions.push(
        button(text("×").size(13))
            .padding([3, 8])
            .style(theme::ghost_button_style)
            .on_press(Message::ClosePr)
            .into(),
    );

    let top_toolbar = row![
        text(format!("{}", opened.key))
            .size(12)
            .color(theme::palette().color_accent)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
        row(toolbar_actions)
            .spacing(5)
            .align_y(Alignment::Center)
            .wrap(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let title_str = summary
        .map(|s| s.title.as_str())
        .unwrap_or("Loading pull request...");

    let mut header_col = column![
        top_toolbar,
        text(title_str)
            .size(16)
            .color(theme::palette().text_primary)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
    ]
    .spacing(7)
    .width(Length::Fill);

    if let Some(s) = summary {
        let branch_copy_key = format!("pr-branch-{}", opened.key);
        let branch_copied = copied_key == Some(branch_copy_key.as_str());
        let branch_btn = button(
            text(if branch_copied {
                "Copied".to_string()
            } else {
                format!("{} -> {}", s.head_ref, s.base_ref)
            })
            .size(11.5)
            .color(if branch_copied {
                theme::palette().color_open
            } else {
                theme::palette().text_secondary
            })
            .wrapping(text::Wrapping::WordOrGlyph),
        )
        .padding([2, 8])
        .style(theme::subtle_button_style)
        .on_press(Message::CopyText {
            key: branch_copy_key,
            value: s.head_ref.clone(),
        });

        let branch_and_stats = row![
            text(format!("@{}", s.author))
                .size(12)
                .color(theme::palette().text_primary),
            branch_btn,
            row![
                text(format!("+{}", s.additions))
                    .size(12)
                    .color(theme::palette().color_open),
                text(format!("-{}", s.deletions))
                    .size(12)
                    .color(theme::palette().color_closed),
                text(format!(
                    "· {} files · updated {}",
                    s.changed_files,
                    format_relative_time(s.updated_at, now)
                ))
                .size(11.5)
                .color(theme::palette().text_muted),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap();

        let (state_label, state_color) = if s.is_draft && s.state == PrState::Open {
            ("Draft", theme::palette().color_draft)
        } else {
            let color = match s.state {
                PrState::Open => theme::palette().color_open,
                PrState::Merged => theme::palette().color_merged,
                PrState::Closed => theme::palette().color_closed,
            };
            (s.state.label(), color)
        };

        let mut badges: Vec<Element<'a, Message>> = vec![
            container(text(state_label).size(11))
                .padding([2, 8])
                .style(theme::pill_style(state_color))
                .into(),
        ];

        // Mergeability only applies to open PRs (GitHub returns UNKNOWN for closed/merged)
        if s.state == PrState::Open
            && let Some(detail) = &opened.detail
        {
            let merge_color = match detail.mergeable {
                MergeableState::Mergeable => theme::palette().color_open,
                MergeableState::Conflicting => theme::palette().color_closed,
                MergeableState::Unknown => theme::palette().text_muted,
            };
            badges.push(
                container(text(detail.mergeable.label()).size(11))
                    .padding([2, 8])
                    .style(theme::pill_style(merge_color))
                    .into(),
            );
        }

        if let Some(check) = s.check_state {
            let check_color = match check {
                CheckState::Success => theme::palette().color_open,
                CheckState::Pending | CheckState::Expected => theme::palette().color_warn,
                CheckState::Failure | CheckState::Error => theme::palette().color_closed,
            };
            badges.push(
                container(text(format!("Checks: {}", check.label())).size(11))
                    .padding([2, 8])
                    .style(theme::pill_style(check_color))
                    .into(),
            );
        }

        if let Some(review) = s.review_decision {
            let rev_color = match review {
                ReviewDecision::Approved => theme::palette().color_open,
                ReviewDecision::ChangesRequested => theme::palette().color_closed,
                ReviewDecision::ReviewRequired => theme::palette().color_warn,
            };
            badges.push(
                container(text(review.label()).size(11))
                    .padding([2, 8])
                    .style(theme::pill_style(rev_color))
                    .into(),
            );
        }

        for label in &s.labels {
            let color =
                theme::parse_hex_color(&label.color).unwrap_or(theme::palette().color_accent);
            badges.push(
                container(text(&label.name).size(11))
                    .padding([2, 8])
                    .style(theme::pill_style(color))
                    .into(),
            );
        }

        header_col = header_col
            .push(branch_and_stats)
            .push(row(badges).spacing(6).align_y(Alignment::Center).wrap());
    }

    let discussion_count = opened
        .detail
        .as_ref()
        .map(|d| {
            let reviews = d
                .reviews
                .iter()
                .filter(|r| r.state != "COMMENTED" || !r.body.trim().is_empty())
                .count();
            reviews + d.comments.len()
        })
        .unwrap_or(0);

    let overview_label = if discussion_count > 0 {
        format!("Overview ({discussion_count})")
    } else {
        "Overview".to_string()
    };

    let checks_label = match &opened.detail {
        Some(detail) => {
            let failing = detail.checks.iter().filter(|c| c.is_failing()).count();
            if failing > 0 {
                format!("Checks ({} · {failing} failed)", detail.checks.len())
            } else {
                format!("Checks ({})", detail.checks.len())
            }
        }
        None => "Checks".to_string(),
    };

    let files_label = match (&opened.detail, summary) {
        (Some(detail), _) => format!(
            "Files ({})",
            detail.summary.changed_files.max(detail.files.len() as u64)
        ),
        (None, Some(s)) => format!("Files ({})", s.changed_files),
        (None, None) => "Files".to_string(),
    };

    let tabs = row![
        button(text(overview_label).size(12.5))
            .padding([5, 12])
            .style(theme::tab_button_style(
                opened.active_tab == DetailTab::Overview
            ))
            .on_press(Message::DetailTabSelected(DetailTab::Overview)),
        button(text(checks_label).size(12.5))
            .padding([5, 12])
            .style(theme::tab_button_style(
                opened.active_tab == DetailTab::Checks
            ))
            .on_press(Message::DetailTabSelected(DetailTab::Checks)),
        button(text(files_label).size(12.5))
            .padding([5, 12])
            .style(theme::tab_button_style(
                opened.active_tab == DetailTab::Files
            ))
            .on_press(Message::DetailTabSelected(DetailTab::Files)),
    ]
    .spacing(6)
    .wrap();

    let content: Element<'a, Message> = if opened.loading && opened.detail.is_none() {
        container(
            text("Loading pull request details via GraphQL...")
                .size(13.5)
                .color(theme::palette().text_muted),
        )
        .padding(20)
        .into()
    } else if let Some(err) = &opened.error {
        container(
            column![
                text("Failed to load pull request details")
                    .size(14)
                    .color(theme::palette().color_closed),
                text(err)
                    .size(12.5)
                    .color(theme::palette().text_secondary)
                    .wrapping(text::Wrapping::WordOrGlyph),
                button(text("Retry").size(12))
                    .padding([5, 12])
                    .style(theme::open_button_style(false))
                    .on_press(Message::RefreshOpenedPr),
            ]
            .spacing(8),
        )
        .padding(14)
        .width(Length::Fill)
        .style(theme::banner_style(theme::palette().color_closed))
        .into()
    } else if let Some(detail) = &opened.detail {
        match opened.active_tab {
            DetailTab::Overview => overview_tab(opened, detail, now),
            DetailTab::Checks => checks_tab(detail),
            DetailTab::Files => files_tab(opened, detail, copied_key),
        }
    } else {
        container(
            text("No details loaded.")
                .size(13)
                .color(theme::palette().text_muted),
        )
        .padding(20)
        .into()
    };

    let mut layout = column![
        header_col,
        rule::horizontal(1).style(theme::rule_style),
        tabs,
        scrollable(content)
            .id(pr_detail_scroll_id())
            .direction(theme::thin_scrollbar())
            .style(theme::scrollable_style)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(10)
    .width(Length::Fill)
    .height(Length::Fill);

    if let Some(s) = summary
        && let Some(action_footer) = pr_actions_footer(opened, s, is_my_pr, agents)
    {
        layout = layout.push(action_footer);
    }

    container(layout)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .style(theme::detail_panel_style)
        .into()
}

fn pr_actions_footer<'a>(
    opened: &'a OpenedPrState,
    summary: &'a PullRequestSummary,
    is_my_pr: bool,
    agents: &'a [AgentConfig],
) -> Option<Element<'a, Message>> {
    let mut footer_col = column![].spacing(8).width(Length::Fill);

    if let Some(err) = &opened.action_error {
        footer_col = footer_col.push(
            container(
                text(err)
                    .size(11.5)
                    .color(theme::palette().color_closed)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(theme::banner_style(theme::palette().color_closed)),
        );
    }

    if let Some(action) = opened.action_in_flight {
        footer_col = footer_col.push(
            container(
                row![
                    Space::new().width(Length::Fill),
                    text(action.in_flight_label())
                        .size(12.5)
                        .color(theme::palette().color_accent),
                ]
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::banner_style(theme::palette().color_accent)),
        );
        return Some(footer_col.into());
    }

    match opened.pending_confirm {
        Some(PendingPrConfirm::Merge) => {
            let method_picker = pick_list(
                MergeMethod::ALL,
                Some(opened.merge_method),
                Message::MergeMethodSelected,
            )
            .padding([5, 9])
            .text_size(12)
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style)
            .width(Length::Fixed(100.0));

            let has_conflicts = opened
                .detail
                .as_ref()
                .is_some_and(|d| d.mergeable == MergeableState::Conflicting);

            let mut bar = column![
                row![
                    text(format!("Merge #{} via", summary.number))
                        .size(12)
                        .color(theme::palette().text_primary),
                    method_picker,
                    Space::new().width(Length::Fill),
                    button(text("Cancel").size(12))
                        .padding([5, 11])
                        .style(theme::subtle_button_style)
                        .on_press(Message::CancelPrConfirm),
                    button(text("Confirm Merge").size(12))
                        .padding([5, 13])
                        .style(theme::solid_button_style(theme::palette().color_merged))
                        .on_press(Message::ConfirmPrAction),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(5);

            if has_conflicts {
                bar = bar.push(
                    text("Warning: GitHub reports merge conflicts on this PR.")
                        .size(11.5)
                        .color(theme::palette().color_closed),
                );
            }

            footer_col = footer_col.push(
                container(bar)
                    .padding([9, 12])
                    .width(Length::Fill)
                    .style(theme::banner_style(theme::palette().color_merged)),
            );
            return Some(footer_col.into());
        }
        Some(PendingPrConfirm::Close) => {
            footer_col = footer_col.push(
                container(
                    row![
                        text(format!("Close PR #{} without merging?", summary.number))
                            .size(12)
                            .color(theme::palette().text_primary)
                            .width(Length::Fill),
                        button(text("Cancel").size(12))
                            .padding([5, 11])
                            .style(theme::subtle_button_style)
                            .on_press(Message::CancelPrConfirm),
                        button(text("Confirm Close").size(12))
                            .padding([5, 13])
                            .style(theme::solid_button_style(theme::palette().color_closed))
                            .on_press(Message::ConfirmPrAction),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([9, 12])
                .width(Length::Fill)
                .style(theme::banner_style(theme::palette().color_closed)),
            );
            return Some(footer_col.into());
        }
        Some(PendingPrConfirm::SendToAgent) => {
            let selected_agent = opened
                .selected_agent_id
                .as_deref()
                .and_then(|id| agents.iter().find(|a| a.id == id))
                .or_else(|| agents.first());

            let model_choices = agent::model_choices_for_agent(selected_agent);
            let model_picker = pick_list(
                model_choices,
                Some(opened.model_override.choice.clone()),
                Message::SelectedPrModelChoiceChanged,
            )
            .padding([5, 9])
            .text_size(12)
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style)
            .width(Length::Fixed(148.0));

            let mut config_row = row![
                text(format!("Send #{} to", summary.number))
                    .size(12)
                    .color(theme::palette().text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if agents.len() > 1 {
                let agent_picker =
                    pick_list(agents, selected_agent, Message::SelectedPrAgentChanged)
                        .padding([5, 9])
                        .text_size(12)
                        .style(theme::pick_list_style)
                        .menu_style(theme::menu_style)
                        .width(Length::Fixed(145.0));
                config_row = config_row.push(agent_picker);
            } else if let Some(ag) = selected_agent {
                config_row = config_row.push(
                    container(text(&ag.name).size(11.5))
                        .padding([3, 8])
                        .style(theme::pill_style(theme::palette().color_accent)),
                );
            }

            config_row = config_row
                .push(text("Model:").size(11.5).color(theme::palette().text_muted))
                .push(model_picker);

            if opened.model_override.is_custom() {
                config_row = config_row.push(
                    text_input(
                        agent::custom_model_placeholder(selected_agent),
                        &opened.model_override.custom_input,
                    )
                    .on_input(Message::SelectedPrCustomModelChanged)
                    .on_submit(Message::ConfirmSendToAgent(opened.key.clone()))
                    .padding([5, 8])
                    .size(12)
                    .style(theme::input_style)
                    .width(Length::Fixed(195.0)),
                );
            }

            let buttons_row = row![
                Space::new().width(Length::Fill),
                button(text("Cancel").size(12).wrapping(text::Wrapping::None),)
                    .padding([5, 12])
                    .style(theme::subtle_button_style)
                    .on_press(Message::CancelPrConfirm),
                button(text("Run Review").size(12).wrapping(text::Wrapping::None),)
                    .padding([5, 14])
                    .style(theme::solid_button_style(theme::palette().color_accent))
                    .on_press(Message::ConfirmSendToAgent(opened.key.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let bar = column![config_row.wrap(), buttons_row]
                .spacing(8)
                .width(Length::Fill);

            footer_col = footer_col.push(
                container(bar)
                    .padding([9, 12])
                    .width(Length::Fill)
                    .style(theme::banner_style(theme::palette().color_accent)),
            );
            return Some(footer_col.into());
        }
        None => {}
    }

    let send_agent_label = if agents.len() == 1 {
        format!("Send to {}", agents[0].name)
    } else {
        "Send to Agent".to_string()
    };

    let mut right_buttons: Vec<Element<'a, Message>> = vec![
        button(text(send_agent_label).size(12))
            .padding([6, 11])
            .style(theme::open_button_style(false))
            .on_press(Message::SendPrToAgentClicked(opened.key.clone()))
            .into(),
    ];

    match summary.state {
        PrState::Open => {
            right_buttons.push(
                button(text("Close PR").size(12))
                    .padding([6, 11])
                    .style(theme::danger_button_style)
                    .on_press(Message::PromptPrConfirm(PendingPrConfirm::Close))
                    .into(),
            );

            if summary.is_draft {
                right_buttons.push(
                    button(text("Mark Ready").size(12))
                        .padding([6, 13])
                        .style(theme::solid_button_style(theme::palette().color_accent))
                        .on_press(Message::RequestPrAction(PrAction::MarkReady))
                        .into(),
                );
            } else {
                right_buttons.push(
                    button(text("Convert to Draft").size(12))
                        .padding([6, 11])
                        .style(theme::subtle_button_style)
                        .on_press(Message::RequestPrAction(PrAction::ConvertToDraft))
                        .into(),
                );
            }

            if !is_my_pr {
                right_buttons.push(
                    button(text("Approve").size(12))
                        .padding([6, 14])
                        .style(theme::solid_button_style(theme::palette().color_open))
                        .on_press(Message::RequestPrAction(PrAction::Approve))
                        .into(),
                );
            }

            if !summary.is_draft {
                right_buttons.push(
                    button(text("Merge").size(12))
                        .padding([6, 15])
                        .style(theme::solid_button_style(theme::palette().color_merged))
                        .on_press(Message::PromptPrConfirm(PendingPrConfirm::Merge))
                        .into(),
                );
            }
        }
        PrState::Closed => {
            right_buttons.push(
                button(text("Reopen PR").size(12))
                    .padding([6, 14])
                    .style(theme::solid_button_style(theme::palette().color_open))
                    .on_press(Message::RequestPrAction(PrAction::Reopen))
                    .into(),
            );
        }
        PrState::Merged => {}
    }

    let action_bar = container(
        row![
            text("PR ACTIONS")
                .size(11)
                .color(theme::palette().text_muted)
                .width(Length::Fill),
            row(right_buttons)
                .spacing(7)
                .align_y(Alignment::Center)
                .wrap(),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .width(Length::Fill)
    .style(theme::action_footer_style);

    footer_col = footer_col.push(action_bar);
    Some(footer_col.into())
}

fn overview_tab<'a>(
    opened: &'a OpenedPrState,
    detail: &'a PullRequestDetail,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let md_settings = theme::markdown_settings();
    let mut col = column![]
        .spacing(14)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    // Description
    let desc_section: Element<'a, Message> = if detail.body.trim().is_empty() {
        text("No description provided.")
            .size(13)
            .color(theme::palette().text_muted)
            .into()
    } else {
        markdown::view(&opened.body_md, md_settings).map(Message::MarkdownLinkClicked)
    };

    col = col.push(
        column![
            text("DESCRIPTION")
                .size(11)
                .color(theme::palette().text_muted),
            container(desc_section)
                .padding(12)
                .width(Length::Fill)
                .clip(true)
                .style(theme::section_card_style),
        ]
        .spacing(6),
    );

    // Filter out empty COMMENTED reviews (inline comment wrappers with no top-level body)
    let meaningful_reviews: Vec<(usize, &_)> = detail
        .reviews
        .iter()
        .enumerate()
        .filter(|(_, r)| r.state != "COMMENTED" || !r.body.trim().is_empty())
        .collect();

    if !meaningful_reviews.is_empty() {
        let mut reviews_col = column![
            text(format!("REVIEWS ({})", meaningful_reviews.len()))
                .size(11)
                .color(theme::palette().text_muted)
        ]
        .spacing(8);

        for (idx, review) in meaningful_reviews {
            let state_color = match review.state.as_str() {
                "APPROVED" => theme::palette().color_open,
                "CHANGES_REQUESTED" => theme::palette().color_closed,
                "DISMISSED" => theme::palette().color_warn,
                _ => theme::palette().text_muted,
            };

            let time_label = review
                .submitted_at
                .map(|t| format_relative_time(t, now))
                .unwrap_or_default();

            let mut card_col = column![
                row![
                    text(format!("@{}", review.author))
                        .size(13)
                        .color(theme::palette().text_primary),
                    container(text(review.state_label()).size(10.5))
                        .padding([1, 7])
                        .style(theme::pill_style(state_color)),
                    text(time_label).size(11).color(theme::palette().text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap(),
            ]
            .spacing(7);

            if !review.body.trim().is_empty()
                && let Some(items) = opened.review_md.get(idx)
            {
                card_col = card_col
                    .push(markdown::view(items, md_settings).map(Message::MarkdownLinkClicked));
            }

            reviews_col = reviews_col.push(
                container(card_col)
                    .padding(11)
                    .width(Length::Fill)
                    .clip(true)
                    .style(theme::section_card_style),
            );
        }

        col = col.push(reviews_col);
    }

    // Comments
    if !detail.comments.is_empty() {
        let mut comments_col = column![
            text(format!("COMMENTS ({})", detail.comments.len()))
                .size(11)
                .color(theme::palette().text_muted)
        ]
        .spacing(8);

        for (idx, comment) in detail.comments.iter().enumerate() {
            let mut card_col = column![
                row![
                    text(format!("@{}", comment.author))
                        .size(13)
                        .color(theme::palette().text_primary),
                    text(format_relative_time(comment.created_at, now))
                        .size(11)
                        .color(theme::palette().text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(7);

            if let Some(items) = opened.comment_md.get(idx) {
                card_col = card_col
                    .push(markdown::view(items, md_settings).map(Message::MarkdownLinkClicked));
            }

            comments_col = comments_col.push(
                container(card_col)
                    .padding(11)
                    .width(Length::Fill)
                    .clip(true)
                    .style(theme::section_card_style),
            );
        }

        col = col.push(comments_col);
    }

    if detail.comments.is_empty()
        && detail
            .reviews
            .iter()
            .all(|r| r.state == "COMMENTED" && r.body.trim().is_empty())
    {
        col = col.push(
            text("No reviews or comments yet.")
                .size(12.5)
                .color(theme::palette().text_muted),
        );
    }

    col.into()
}

fn checks_tab<'a>(detail: &'a PullRequestDetail) -> Element<'a, Message> {
    if detail.checks.is_empty() {
        return container(
            text("No status checks reported on the latest commit.")
                .size(13)
                .color(theme::palette().text_muted),
        )
        .padding(12)
        .into();
    }

    let failing = detail.checks.iter().filter(|c| c.is_failing()).count();
    let passing = detail.checks.iter().filter(|c| c.is_passing()).count();
    let pending = detail.checks.len().saturating_sub(failing + passing);

    let mut summary_pills: Vec<Element<'a, Message>> = Vec::new();
    if failing > 0 {
        summary_pills.push(
            container(text(format!("{failing} failed")).size(11))
                .padding([2, 8])
                .style(theme::pill_style(theme::palette().color_closed))
                .into(),
        );
    }
    if pending > 0 {
        summary_pills.push(
            container(text(format!("{pending} pending")).size(11))
                .padding([2, 8])
                .style(theme::pill_style(theme::palette().color_warn))
                .into(),
        );
    }
    if passing > 0 {
        summary_pills.push(
            container(text(format!("{passing} passed")).size(11))
                .padding([2, 8])
                .style(theme::pill_style(theme::palette().color_open))
                .into(),
        );
    }

    let mut col = column![
        row(summary_pills)
            .spacing(6)
            .align_y(Alignment::Center)
            .wrap()
    ]
    .spacing(6)
    .width(Length::Fill)
    .padding(theme::scroll_padding());

    for check in &detail.checks {
        let color = if check.is_passing() {
            theme::palette().color_open
        } else if check.is_failing() {
            theme::palette().color_closed
        } else {
            theme::palette().color_warn
        };

        let mut item_row = row![
            text(&check.name)
                .size(13)
                .color(theme::palette().text_primary)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
            container(text(check.display_state()).size(11))
                .padding([2, 8])
                .style(theme::pill_style(color)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some(url) = &check.url {
            item_row = item_row.push(
                button(text("Details").size(11))
                    .padding([3, 8])
                    .style(theme::subtle_button_style)
                    .on_press(Message::OpenExternalUrl(url.clone())),
            );
        }

        col = col.push(
            container(item_row)
                .padding([8, 10])
                .width(Length::Fill)
                .clip(true)
                .style(theme::section_card_style),
        );
    }

    col.into()
}

fn files_tab<'a>(
    opened: &'a OpenedPrState,
    detail: &'a PullRequestDetail,
    copied_key: Option<&'a str>,
) -> Element<'a, Message> {
    if detail.files.is_empty() {
        return container(
            text("No changed files returned.")
                .size(13)
                .color(theme::palette().text_muted),
        )
        .padding(12)
        .into();
    }

    let needle = opened.files_filter.trim().to_lowercase();
    let matching_files: Vec<(usize, &'a ChangedFile)> = detail
        .files
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            needle.is_empty()
                || f.path.to_lowercase().contains(&needle)
                || f.previous_path
                    .as_deref()
                    .is_some_and(|p| p.to_lowercase().contains(&needle))
        })
        .collect();

    let all_expanded = !matching_files.is_empty()
        && matching_files
            .iter()
            .all(|(_, f)| opened.expanded_files.contains(&f.path));
    let any_expanded = matching_files
        .iter()
        .any(|(_, f)| opened.expanded_files.contains(&f.path));

    let mut filter_row = row![
        text_input("Filter changed files by path...", &opened.files_filter)
            .on_input(Message::FilesFilterChanged)
            .padding([5, 9])
            .size(12.5)
            .style(theme::input_style)
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !opened.files_filter.is_empty() {
        filter_row = filter_row.push(
            button(text("Clear").size(11.5))
                .padding([4, 8])
                .style(theme::ghost_button_style)
                .on_press(Message::FilesFilterChanged(String::new())),
        );
    }

    filter_row = filter_row
        .push(
            button(text("Expand All").size(11.5))
                .padding([4, 9])
                .style(theme::subtle_button_style)
                .on_press_maybe(
                    (!all_expanded && !matching_files.is_empty())
                        .then_some(Message::ExpandAllFiles),
                ),
        )
        .push(
            button(text("Collapse All").size(11.5))
                .padding([4, 9])
                .style(theme::subtle_button_style)
                .on_press_maybe(any_expanded.then_some(Message::CollapseAllFiles)),
        );

    let summary_text = if detail.summary.changed_files as usize > detail.files.len() {
        format!(
            "Showing {} of {} loaded ({} total changed files) · click any file to view diff",
            matching_files.len(),
            detail.files.len(),
            detail.summary.changed_files
        )
    } else if matching_files.len() != detail.files.len() {
        format!(
            "Showing {} of {} files · click any file to view diff",
            matching_files.len(),
            detail.files.len()
        )
    } else {
        format!(
            "{} files changed · click any file to view diff",
            detail.files.len()
        )
    };

    let mut col = column![
        filter_row,
        text(summary_text)
            .size(11.5)
            .color(theme::palette().text_muted),
    ]
    .spacing(7)
    .width(Length::Fill)
    .padding(theme::scroll_padding());

    if let Some(patch_err) = &detail.patches_error {
        col = col.push(
            container(
                row![
                    text(format!("Could not fetch inline diffs: {patch_err}"))
                        .size(12)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                    button(text("Retry").size(11.5))
                        .padding([3, 9])
                        .style(theme::subtle_button_style)
                        .on_press(Message::RefreshOpenedPr),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([7, 10])
            .width(Length::Fill)
            .style(theme::banner_style(theme::palette().color_warn)),
        );
    }

    if matching_files.is_empty() {
        col = col.push(
            container(
                text("No files match this filter.")
                    .size(12.5)
                    .color(theme::palette().text_muted),
            )
            .padding([10, 4]),
        );
        return col.into();
    }

    let pr_files_url = format!("{}/files", detail.summary.url.trim_end_matches('/'));

    for (idx, file) in matching_files {
        let is_expanded = opened.expanded_files.contains(&file.path);
        let (badge, color) = match file.change_type.as_str() {
            "ADDED" => ("A", theme::palette().color_open),
            "DELETED" => ("D", theme::palette().color_closed),
            "RENAMED" => ("R", theme::palette().color_accent),
            _ => ("M", theme::palette().color_warn),
        };

        let chevron = if is_expanded { "▾" } else { "▸" };

        let path_el: Element<'a, Message> = match file.path.rsplit_once('/') {
            Some((dir, name)) => rich_text::<(), Message, _, _>([
                span(format!("{dir}/"))
                    .size(12.5)
                    .color(theme::palette().text_muted),
                span(name).size(13).color(theme::palette().text_primary),
            ])
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill)
            .into(),
            None => text(&file.path)
                .size(13)
                .color(theme::palette().text_primary)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill)
                .into(),
        };

        let header_row = row![
            text(chevron).size(12).color(if is_expanded {
                theme::palette().color_accent
            } else {
                theme::palette().text_muted
            }),
            container(text(badge).size(10.5))
                .padding([1, 6])
                .style(theme::pill_style(color)),
            path_el,
            text(format!("+{}", file.additions))
                .size(12)
                .color(theme::palette().color_open),
            text(format!("-{}", file.deletions))
                .size(12)
                .color(theme::palette().color_closed),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let header_btn = button(header_row)
            .padding([8, 10])
            .width(Length::Fill)
            .clip(true)
            .style(theme::file_header_button_style(is_expanded))
            .on_press(Message::ToggleFileDiff(file.path.clone()));

        if !is_expanded {
            col = col.push(header_btn);
            continue;
        }

        let diff_lines = opened.file_diffs.get(idx).map(Vec::as_slice).unwrap_or(&[]);

        let diff_panel = file_diff_view(
            file,
            diff_lines,
            detail.patches_error.as_deref(),
            &pr_files_url,
            copied_key,
        );

        col = col.push(
            column![header_btn, diff_panel]
                .spacing(4)
                .width(Length::Fill),
        );
    }

    col.into()
}

fn file_diff_view<'a>(
    file: &'a ChangedFile,
    lines: &'a [DiffLine],
    patches_error: Option<&'a str>,
    pr_files_url: &str,
    copied_key: Option<&'a str>,
) -> Element<'a, Message> {
    let path_copy_key = format!("file-path-{}", file.path);
    let path_copied = copied_key == Some(path_copy_key.as_str());
    let mut action_buttons: Vec<Element<'a, Message>> = vec![
        button(
            text(if path_copied { "Copied" } else { "Copy Path" })
                .size(11)
                .color(if path_copied {
                    theme::palette().color_open
                } else {
                    theme::palette().text_primary
                }),
        )
        .padding([3, 8])
        .style(theme::subtle_button_style)
        .on_press(Message::CopyText {
            key: path_copy_key,
            value: file.path.clone(),
        })
        .into(),
    ];

    if let Some(patch) = &file.patch {
        let diff_copy_key = format!("file-diff-{}", file.path);
        let diff_copied = copied_key == Some(diff_copy_key.as_str());
        action_buttons.push(
            button(
                text(if diff_copied { "Copied" } else { "Copy Diff" })
                    .size(11)
                    .color(if diff_copied {
                        theme::palette().color_open
                    } else {
                        theme::palette().text_primary
                    }),
            )
            .padding([3, 8])
            .style(theme::subtle_button_style)
            .on_press(Message::CopyText {
                key: diff_copy_key,
                value: patch.clone(),
            })
            .into(),
        );
    }

    let external_url = file
        .blob_url
        .clone()
        .unwrap_or_else(|| pr_files_url.to_string());
    action_buttons.push(
        button(text("Open on GitHub").size(11))
            .padding([3, 8])
            .style(theme::subtle_button_style)
            .on_press(Message::OpenExternalUrl(external_url))
            .into(),
    );

    let mut top_meta = row![].spacing(8).align_y(Alignment::Center);
    if let Some(prev) = &file.previous_path {
        top_meta = top_meta.push(
            text(format!("Renamed from {prev}"))
                .size(11.5)
                .color(theme::palette().text_muted)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        );
    } else {
        top_meta = top_meta.push(
            text(format!("{} lines in diff", lines.len()))
                .size(11)
                .color(theme::palette().text_muted)
                .width(Length::Fill),
        );
    }
    top_meta = top_meta.push(
        row(action_buttons)
            .spacing(5)
            .align_y(Alignment::Center)
            .wrap(),
    );

    let mut diff_col = column![container(top_meta).padding([6, 10])]
        .spacing(0)
        .width(Length::Fill);

    diff_col = diff_col.push(rule::horizontal(1).style(theme::rule_style));

    if lines.is_empty() {
        let fallback_msg = if let Some(err) = patches_error {
            format!("Inline diff unavailable ({err}). Use \"Open on GitHub\" to inspect this file.")
        } else if file.additions == 0 && file.deletions == 0 {
            "No text diff (file renamed, mode changed, or empty).".to_string()
        } else {
            "Binary file or diff too large for the GitHub API to include inline. Use \"Open on GitHub\" to view it.".to_string()
        };

        diff_col = diff_col.push(
            container(
                text(fallback_msg)
                    .size(12)
                    .color(theme::palette().text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding([10, 12])
            .width(Length::Fill),
        );
    } else {
        let mut lines_col = column![].spacing(0).width(Length::Fill);
        for line in lines {
            lines_col = lines_col.push(render_diff_line(line));
        }
        diff_col = diff_col.push(lines_col);
    }

    container(diff_col)
        .width(Length::Fill)
        .clip(true)
        .style(theme::diff_box_style)
        .into()
}

fn render_diff_line<'a>(line: &'a DiffLine) -> Element<'a, Message> {
    if line.kind == DiffLineKind::HunkHeader {
        return container(
            text(&line.content)
                .font(Font::MONOSPACE)
                .size(11.5)
                .color(theme::palette().color_accent)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        )
        .padding([4, 10])
        .width(Length::Fill)
        .style(theme::diff_line_style(line.kind))
        .into();
    }

    let old_str = line
        .old_line
        .map(|n| format!("{n:>4}"))
        .unwrap_or_else(|| "    ".to_string());
    let new_str = line
        .new_line
        .map(|n| format!("{n:>4}"))
        .unwrap_or_else(|| "    ".to_string());

    let (sign, sign_color, code_color) = match line.kind {
        DiffLineKind::Addition => (
            "+",
            theme::palette().color_open,
            theme::palette().diff_add_text,
        ),
        DiffLineKind::Deletion => (
            "-",
            theme::palette().color_closed,
            theme::palette().diff_del_text,
        ),
        DiffLineKind::Meta => (
            " ",
            theme::palette().text_muted,
            theme::palette().text_muted,
        ),
        DiffLineKind::Context | DiffLineKind::HunkHeader => (
            " ",
            theme::palette().text_disabled,
            theme::palette().text_secondary,
        ),
    };

    let code_text = if line.content.is_empty() {
        " "
    } else {
        line.content.as_str()
    };

    let line_row = row![
        text(old_str)
            .font(Font::MONOSPACE)
            .size(11)
            .color(theme::palette().text_disabled)
            .width(Length::Fixed(36.0)),
        text(new_str)
            .font(Font::MONOSPACE)
            .size(11)
            .color(theme::palette().text_disabled)
            .width(Length::Fixed(36.0)),
        text(sign)
            .font(Font::MONOSPACE)
            .size(12)
            .color(sign_color)
            .width(Length::Fixed(14.0)),
        text(code_text)
            .font(Font::MONOSPACE)
            .size(12)
            .color(code_color)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
    ]
    .spacing(4)
    .align_y(Alignment::Start);

    container(line_row)
        .padding([1, 8])
        .width(Length::Fill)
        .style(theme::diff_line_style(line.kind))
        .into()
}
