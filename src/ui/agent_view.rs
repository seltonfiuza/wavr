use chrono::Utc;
use iced::widget::{
    button, column, container, markdown, pick_list, row, rule, scrollable, text, text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::agent;
use crate::app::{AgentRunStatus, AgentThread, AgentTurn, App, Message, agent_thread_scroll_id};
use crate::config::AgentConfig;
use crate::domain::pr::format_relative_time;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = theme::palette();
    let now = Utc::now();
    let running_count = app.running_agent_count();
    let has_finished_threads = app.agent_threads.iter().any(|t| !t.is_running());

    let subtitle = if running_count > 0 {
        format!(
            "{running_count} {} running inside Wavr",
            if running_count == 1 {
                "agent"
            } else {
                "agents"
            }
        )
    } else if app.agents.is_empty() {
        "Register CLI agents (claude, agy, omp, cursor, pi, codex...) to review PRs inside Wavr"
            .to_string()
    } else {
        format!(
            "{} registered {} · review & discuss PRs inside Wavr",
            app.agents.len(),
            if app.agents.len() == 1 {
                "agent"
            } else {
                "agents"
            }
        )
    };

    let mut header_actions: Vec<Element<'_, Message>> = Vec::new();
    if !app.agents.is_empty() && !app.agent_threads.is_empty() {
        header_actions.push(
            button(
                text(if app.show_new_agent_composer {
                    "Hide Composer"
                } else {
                    "+ New Prompt"
                })
                .size(11.5),
            )
            .padding([5, 10])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleNewAgentComposer)
            .into(),
        );
    }
    if has_finished_threads {
        header_actions.push(
            button(text("Clear Finished").size(11.5))
                .padding([5, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::ClearAgentThreads)
                .into(),
        );
    }
    header_actions.push(
        button(text("Manage Agents").size(11.5))
            .padding([5, 10])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleSettingsPanel)
            .into(),
    );

    let header = row![
        column![
            text("Agent").size(16).color(p.text_primary),
            text(subtitle)
                .size(11.5)
                .color(p.text_muted)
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

    let mut page = column![header]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill);

    if app.agents.is_empty() {
        page = page.push(register_agent_card(app));
    } else if app.agent_threads.is_empty() || app.show_new_agent_composer {
        page = page.push(new_prompt_composer_card(app));
    }

    let workspace_body: Element<'_, Message> = if app.agent_threads.is_empty() {
        container(
            column![
                text("No agent reviews yet")
                    .size(14.5)
                    .color(p.text_primary),
                text("Click \"Send to Agent\" on any opened PR—or enter a prompt above—to review and discuss changes right inside Wavr.")
                    .size(12.5)
                    .color(p.text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            ]
            .spacing(6),
        )
        .padding(24)
        .width(Length::Fill)
        .style(theme::section_card_style)
        .into()
    } else {
        let active_thread = app.active_agent_thread();
        let active_id = active_thread.map(|t| t.id);

        let threads_pane = threads_sidebar(app, active_id, now);
        let conversation_pane: Element<'_, Message> = match active_thread {
            Some(thread) => thread_panel(
                thread,
                app.agent_render_markdown,
                app.copied_key.as_deref(),
                now,
            ),
            None => container(text("Select a review thread.").size(13).color(p.text_muted))
                .padding(20)
                .into(),
        };

        row![threads_pane, conversation_pane]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    page = page.push(workspace_body);
    page.into()
}

fn register_agent_card(app: &App) -> Element<'_, Message> {
    let p = theme::palette();

    let mut preset_row = row![text("Quick add:").size(11.5).color(p.text_muted)]
        .spacing(6)
        .align_y(Alignment::Center);
    for (name, cmd) in AgentConfig::PRESETS {
        preset_row = preset_row.push(
            button(text(format!("+ {name}")).size(11.5))
                .padding([4, 9])
                .style(theme::subtle_button_style)
                .on_press(Message::AddPresetAgent {
                    name: (*name).to_string(),
                    command: (*cmd).to_string(),
                }),
        );
    }

    let can_add =
        !app.agent_name_input.trim().is_empty() && !app.agent_command_input.trim().is_empty();

    let custom_form = row![
        text_input("Name (e.g. Claude, omp, agy)", &app.agent_name_input)
            .on_input(Message::AgentNameInputChanged)
            .on_submit(Message::AddAgent)
            .padding([6, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(185.0)),
        text_input(
            "Command (e.g. claude -p {prompt} or omp)",
            &app.agent_command_input,
        )
        .on_input(Message::AgentCommandInputChanged)
        .on_submit(Message::AddAgent)
        .padding([6, 9])
        .size(12)
        .style(theme::input_style)
        .width(Length::Fill),
        button(text("Register Agent").size(12))
            .padding([6, 12])
            .style(theme::open_button_style(false))
            .on_press_maybe(can_add.then_some(Message::AddAgent)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut col = column![
        text("Register your first agent")
            .size(13.5)
            .color(p.text_primary),
        preset_row.wrap(),
        custom_form,
    ]
    .spacing(8)
    .width(Length::Fill);

    if let Some(err) = &app.agent_error {
        col = col.push(
            text(err)
                .size(11.5)
                .color(p.color_closed)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    }

    container(col)
        .padding([11, 13])
        .width(Length::Fill)
        .style(theme::section_card_style)
        .into()
}

fn new_prompt_composer_card(app: &App) -> Element<'_, Message> {
    let p = theme::palette();

    let active_agent = app.composer_agent();
    let agent_picker = pick_list(
        &app.agents[..],
        active_agent,
        Message::AgentComposerAgentSelected,
    )
    .padding([5, 10])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(155.0));

    let model_choices = agent::model_choices_for_agent(active_agent);
    let model_picker = pick_list(
        model_choices,
        Some(app.agent_composer_model.choice.clone()),
        Message::AgentComposerModelChoiceChanged,
    )
    .padding([5, 10])
    .text_size(12)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(155.0));

    let mut top_row = row![
        agent_picker,
        text("Model:").size(11.5).color(p.text_muted),
        model_picker,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if app.agent_composer_model.is_custom() {
        top_row = top_row.push(
            text_input(
                agent::custom_model_placeholder(active_agent),
                &app.agent_composer_model.custom_input,
            )
            .on_input(Message::AgentComposerCustomModelChanged)
            .on_submit(Message::RunAgentComposer)
            .padding([5, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(225.0)),
        );
    }

    let can_run = !app.agent_composer_prompt.trim().is_empty();
    let prompt_row = row![
        text_input(
            "Start a standalone agent prompt (or click Send to Agent on any PR)...",
            &app.agent_composer_prompt,
        )
        .on_input(Message::AgentComposerPromptChanged)
        .on_submit(Message::RunAgentComposer)
        .padding([6, 10])
        .size(12.5)
        .style(theme::input_style)
        .width(Length::Fill),
        button(text("Run Agent").size(12.5))
            .padding([6, 14])
            .style(theme::solid_button_style(p.color_accent))
            .on_press_maybe(can_run.then_some(Message::RunAgentComposer)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![top_row.wrap(), prompt_row]
            .spacing(8)
            .width(Length::Fill),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(theme::section_card_style)
    .into()
}

fn threads_sidebar<'a>(
    app: &'a App,
    active_id: Option<u64>,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let mut threads_col = column![]
        .spacing(6)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    for thread in &app.agent_threads {
        let is_selected = active_id == Some(thread.id);
        let (status_label, status_color) = run_status_badge(thread.status());
        let title_text = thread
            .pr_key()
            .map(|k| format!("{k}"))
            .unwrap_or_else(|| "Custom prompt".to_string());

        let subtitle_text = if let Some(pr_title) = thread.pr_title() {
            truncate_chars(pr_title, 48)
        } else if let Some(first) = thread.turns.first() {
            truncate_chars(&first.user_prompt, 48)
        } else {
            String::new()
        };

        let turns_meta = if thread.turns.len() > 1 {
            format!(
                "{} turns · {}",
                thread.turns.len(),
                format_relative_time(thread.updated_at, now)
            )
        } else {
            format_relative_time(thread.updated_at, now)
        };

        let mut top_card_row = row![
            text(&thread.agent.name)
                .size(12.5)
                .color(p.text_primary)
                .width(Length::Fill),
            container(text(status_label).size(10))
                .padding([1, 6])
                .style(theme::pill_style(status_color)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if !thread.is_running() {
            top_card_row = top_card_row.push(
                button(text("×").size(11.5))
                    .padding([0, 4])
                    .style(theme::ghost_button_style)
                    .on_press(Message::RemoveAgentThread(thread.id)),
            );
        }

        let mut selectable_body = column![
            text(title_text)
                .size(11.5)
                .color(p.color_accent)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(3)
        .width(Length::Fill);

        if !subtitle_text.is_empty() {
            selectable_body = selectable_body.push(
                text(subtitle_text)
                    .size(11)
                    .color(p.text_secondary)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
        }

        selectable_body = selectable_body.push(text(turns_meta).size(10.5).color(p.text_muted));

        let card = container(
            column![
                top_card_row,
                button(selectable_body)
                    .padding([2, 0])
                    .width(Length::Fill)
                    .style(theme::ghost_button_style)
                    .on_press(Message::SelectAgentThread(thread.id)),
            ]
            .spacing(4)
            .width(Length::Fill),
        )
        .padding([8, 10])
        .width(Length::Fill)
        .style(theme::card_style(is_selected));

        threads_col = threads_col.push(card);
    }

    container(
        column![
            text(format!("THREADS ({})", app.agent_threads.len()))
                .size(11)
                .color(p.text_muted),
            scrollable(threads_col)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollable_style)
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fixed(245.0))
    .height(Length::Fill)
    .clip(true)
    .into()
}

fn thread_panel<'a>(
    thread: &'a AgentThread,
    render_markdown: bool,
    copied_key: Option<&'a str>,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let is_running = thread.is_running();
    let (status_label, status_color) = run_status_badge(thread.status());

    let title_str = match (thread.pr_key(), thread.pr_title()) {
        (Some(key), Some(title)) => format!("{} · {key} — {title}", thread.agent.name),
        (Some(key), None) => format!("{} · {key}", thread.agent.name),
        (None, _) => format!("{} · Custom Thread", thread.agent.name),
    };

    let mut actions: Vec<Element<'a, Message>> = Vec::new();

    if is_running {
        actions.push(
            button(text("Stop").size(11.5))
                .padding([4, 10])
                .style(theme::danger_button_style)
                .on_press(Message::StopAgentThread(thread.id))
                .into(),
        );
    }

    if let Some(key) = thread.pr_key() {
        actions.push(
            button(text("Open PR").size(11.5))
                .padding([4, 9])
                .style(theme::subtle_button_style)
                .on_press(Message::OpenAgentPr(key.clone()))
                .into(),
        );
    }

    let copyable = thread.copyable_output();
    if !copyable.is_empty() {
        let copy_key = format!("agent-output-{}", thread.id);
        let is_copied = copied_key == Some(copy_key.as_str());
        actions.push(
            button(
                text(if is_copied { "Copied" } else { "Copy Output" })
                    .size(11.5)
                    .color(if is_copied {
                        p.color_open
                    } else {
                        p.text_primary
                    }),
            )
            .padding([4, 9])
            .style(theme::subtle_button_style)
            .on_press(Message::CopyText {
                key: copy_key,
                value: copyable,
            })
            .into(),
        );

        if !is_running {
            actions.push(
                button(text(if render_markdown { "Raw" } else { "Markdown" }).size(11.5))
                    .padding([4, 9])
                    .style(theme::subtle_button_style)
                    .on_press(Message::ToggleAgentRenderMarkdown(!render_markdown))
                    .into(),
            );
        }
    }

    if thread.has_stderr() {
        let logs_open = thread.any_stderr_visible();
        actions.push(
            button(
                text(if logs_open { "Hide Logs" } else { "Logs" })
                    .size(11.5)
                    .color(if logs_open {
                        p.color_warn
                    } else {
                        p.text_muted
                    }),
            )
            .padding([4, 9])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleAgentStderr(thread.id))
            .into(),
        );
    }

    let top_row = row![
        text(title_str)
            .size(14)
            .color(p.text_primary)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill),
        container(text(status_label).size(10.5))
            .padding([2, 8])
            .style(theme::pill_style(status_color)),
        row(actions).spacing(6).align_y(Alignment::Center).wrap(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let cmd_summary = compact_command_summary(
        &thread.agent.command,
        thread.turns.last().and_then(|t| t.model_used.as_deref()),
    );
    let cmd_line = text(format!("$ {cmd_summary}"))
        .font(Font::MONOSPACE)
        .size(11)
        .color(p.text_disabled)
        .wrapping(text::Wrapping::None)
        .width(Length::Fill);

    let meta_str = format!(
        "{} {} · updated {}",
        thread.turns.len(),
        if thread.turns.len() == 1 {
            "turn"
        } else {
            "turns"
        },
        format_relative_time(thread.updated_at, now)
    );

    // Conversation timeline
    let mut timeline = column![].spacing(12).width(Length::Fill).padding([12, 14]);

    for (idx, turn) in thread.turns.iter().enumerate() {
        timeline = timeline.push(turn_view(
            thread.id,
            &thread.agent.name,
            idx,
            turn,
            is_running,
            render_markdown,
            now,
        ));
    }

    let scroll_pane = container(
        scrollable(timeline)
            .id(agent_thread_scroll_id(thread.id))
            .direction(theme::thin_scrollbar())
            .style(theme::scrollable_style)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::diff_box_style);

    // Bottom discussion reply bar
    let placeholder = if is_running {
        format!("Waiting for {} to finish...", thread.agent.name)
    } else if let Some(key) = thread.pr_key() {
        format!(
            "Discuss {key} with {} (Enter to send)...",
            thread.agent.name
        )
    } else {
        format!("Reply to {} (Enter to send)...", thread.agent.name)
    };

    let thread_id = thread.id;
    let can_send = !is_running && !thread.followup_input.trim().is_empty();

    let model_choices = agent::model_choices_for_agent(Some(&thread.agent));
    let model_picker = pick_list(
        model_choices,
        Some(thread.model_override.choice.clone()),
        move |choice| Message::ThreadModelChoiceChanged { thread_id, choice },
    )
    .padding([7, 9])
    .text_size(12)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(132.0));

    let mut reply_input = text_input(&placeholder, &thread.followup_input)
        .on_input(move |value| Message::AgentFollowupInputChanged { thread_id, value })
        .padding([7, 11])
        .size(12.5)
        .style(theme::input_style)
        .width(Length::Fill);

    if can_send {
        reply_input = reply_input.on_submit(Message::SendAgentFollowup(thread_id));
    }

    let reply_action: Element<'a, Message> = if is_running {
        button(text("Stop").size(12.5))
            .padding([7, 14])
            .style(theme::danger_button_style)
            .on_press(Message::StopAgentThread(thread_id))
            .into()
    } else {
        button(text("Send").size(12.5))
            .padding([7, 16])
            .style(theme::solid_button_style(p.color_accent))
            .on_press_maybe(can_send.then_some(Message::SendAgentFollowup(thread_id)))
            .into()
    };

    let mut reply_row = row![model_picker].spacing(8).align_y(Alignment::Center);

    if thread.model_override.is_custom() {
        reply_row = reply_row.push(
            text_input(
                agent::custom_model_placeholder(Some(&thread.agent)),
                &thread.model_override.custom_input,
            )
            .on_input(move |value| Message::ThreadCustomModelChanged { thread_id, value })
            .padding([7, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(195.0)),
        );
    }

    let reply_bar = reply_row.push(reply_input).push(reply_action);

    let mut panel_col = column![
        top_row,
        row![
            container(cmd_line).width(Length::Fill).clip(true),
            text(meta_str).size(11).color(p.text_muted),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        rule::horizontal(1).style(theme::rule_style),
        scroll_pane,
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill);

    if let AgentRunStatus::Failed(err) = thread.status() {
        let last_idx = thread.turns.len().saturating_sub(1);
        panel_col = panel_col.push(
            container(
                row![
                    text(err)
                        .size(12)
                        .color(p.color_closed)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                    button(text("Retry").size(11.5).wrapping(text::Wrapping::None))
                        .padding([4, 10])
                        .style(theme::subtle_button_style)
                        .on_press(Message::RetryAgentTurn {
                            thread_id,
                            turn_idx: last_idx,
                        }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([7, 10])
            .width(Length::Fill)
            .style(theme::banner_style(p.color_closed)),
        );
    }

    panel_col = panel_col.push(reply_bar);

    container(panel_col)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .style(theme::detail_panel_style)
        .into()
}

fn turn_view<'a>(
    thread_id: u64,
    agent_name: &'a str,
    idx: usize,
    turn: &'a AgentTurn,
    thread_is_running: bool,
    render_markdown: bool,
    now: chrono::DateTime<Utc>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let is_running = matches!(turn.status, AgentRunStatus::Running);

    let prompt_label = if idx == 0 { "Initial prompt" } else { "You" };

    let user_card = container(
        column![
            row![
                text(prompt_label)
                    .size(11)
                    .color(if idx == 0 {
                        p.text_muted
                    } else {
                        p.color_accent
                    })
                    .width(Length::Fill),
                text(format_relative_time(turn.started_at, now))
                    .size(10.5)
                    .color(p.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(&turn.user_prompt)
                .size(if idx == 0 { 11.5 } else { 12.5 })
                .color(if idx == 0 {
                    p.text_secondary
                } else {
                    p.text_primary
                })
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        ]
        .spacing(4)
        .width(Length::Fill),
    )
    .padding([8, 11])
    .width(Length::Fill)
    .style(theme::card_style(false));

    let duration_str = match turn.finished_at {
        Some(end) => {
            let secs = end
                .signed_duration_since(turn.started_at)
                .num_seconds()
                .max(0);
            format!("{secs}s")
        }
        None => "streaming...".to_string(),
    };

    let assistant_body: Element<'a, Message> = if turn.stdout.trim().is_empty() {
        text(if is_running {
            format!("Running {agent_name}... streaming response will appear here.")
        } else if !turn.stderr.trim().is_empty() {
            "No stdout response (see stderr logs below).".to_string()
        } else {
            format!("{agent_name} finished with no output.")
        })
        .size(12.5)
        .color(p.text_muted)
        .wrapping(text::Wrapping::WordOrGlyph)
        .width(Length::Fill)
        .into()
    } else if !is_running && render_markdown && !turn.stdout_md.is_empty() {
        markdown::view(&turn.stdout_md, theme::markdown_settings())
            .map(Message::MarkdownLinkClicked)
    } else {
        text(&turn.stdout)
            .font(Font::MONOSPACE)
            .size(12)
            .color(p.text_secondary)
            .wrapping(text::Wrapping::WordOrGlyph)
            .width(Length::Fill)
            .into()
    };

    let mut assistant_header = row![text(agent_name).size(11.5).color(p.color_open)]
        .spacing(6)
        .align_y(Alignment::Center);

    if let Some(model) = &turn.model_used {
        assistant_header = assistant_header.push(
            container(text(model).size(10))
                .padding([1, 6])
                .style(theme::pill_style(p.color_accent)),
        );
    }

    assistant_header = assistant_header.push(
        text(duration_str)
            .size(10.5)
            .color(p.text_muted)
            .align_x(iced::alignment::Horizontal::Right)
            .width(Length::Fill),
    );

    if !thread_is_running
        && matches!(
            turn.status,
            AgentRunStatus::Failed(_) | AgentRunStatus::Stopped
        )
    {
        assistant_header = assistant_header.push(
            button(text("Retry").size(10.5).wrapping(text::Wrapping::None))
                .padding([2, 7])
                .style(theme::subtle_button_style)
                .on_press(Message::RetryAgentTurn {
                    thread_id,
                    turn_idx: idx,
                }),
        );
    }

    let mut assistant_col = column![assistant_header, assistant_body]
        .spacing(6)
        .width(Length::Fill);

    if !turn.stderr.trim().is_empty() {
        let stderr_lines = turn.stderr.lines().count();
        let expanded = turn.show_stderr;

        if expanded {
            assistant_col = assistant_col.push(
                container(
                    column![
                        row![
                            text(format!("CLI stderr ({stderr_lines} lines)"))
                                .size(10.5)
                                .color(p.color_warn)
                                .width(Length::Fill),
                            button(text("Hide").size(10.5))
                                .padding([1, 6])
                                .style(theme::ghost_button_style)
                                .on_press(Message::ToggleAgentTurnStderr {
                                    thread_id,
                                    turn_idx: idx,
                                }),
                        ]
                        .align_y(Alignment::Center),
                        text(turn.stderr.trim())
                            .font(Font::MONOSPACE)
                            .size(11)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .width(Length::Fill),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                )
                .padding([6, 9])
                .width(Length::Fill)
                .style(theme::banner_style(p.color_warn)),
            );
        } else {
            assistant_col = assistant_col.push(
                button(
                    text(format!(
                        "CLI logs ({stderr_lines} {}) · Show",
                        if stderr_lines == 1 { "line" } else { "lines" }
                    ))
                    .size(11)
                    .color(p.text_muted),
                )
                .padding([2, 6])
                .style(theme::ghost_button_style)
                .on_press(Message::ToggleAgentTurnStderr {
                    thread_id,
                    turn_idx: idx,
                }),
            );
        }
    }

    let assistant_card = container(assistant_col)
        .padding([10, 12])
        .width(Length::Fill)
        .style(theme::section_card_style);

    column![user_card, assistant_card]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

fn compact_command_summary(raw_cmd: &str, model: Option<&str>) -> String {
    let normalized = agent::normalize_non_interactive_command(raw_cmd);
    let with_model = agent::apply_model_override(&normalized, model);
    let single_line = with_model
        .replace('\n', " ")
        .replace("{prompt}", "<prompt>");
    truncate_chars(&single_line, 96)
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    let clean = value.trim().replace('\n', " ");
    let mut chars = clean.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn run_status_badge(status: &AgentRunStatus) -> (&'static str, iced::Color) {
    let p = theme::palette();
    match status {
        AgentRunStatus::Running => ("Running", p.color_accent),
        AgentRunStatus::Completed => ("Done", p.color_open),
        AgentRunStatus::Failed(_) => ("Failed", p.color_closed),
        AgentRunStatus::Stopped => ("Stopped", p.color_warn),
    }
}
