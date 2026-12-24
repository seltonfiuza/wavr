use iced::widget::{
    Space, button, checkbox, column, container, pick_list, row, rule, scrollable, text, text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::app::{App, Message, NoticeKind};
use crate::config::{
    AgentConfig, AutoRefreshInterval, PollInterval, ThemePreset, config_file_path,
};
use crate::domain::filter::{PrScope, StateFilter};
use crate::domain::pr::MergeMethod;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = theme::palette();

    let header = row![
        column![
            text("Themes & Config").size(18).color(p.text_primary),
            text("Customize appearance, PR defaults, and Need Review monitoring")
                .size(12)
                .color(p.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        row![
            button(text("Sessions").size(12))
                .padding([6, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::ToggleSessionPanel),
            button(text("Servers").size(12))
                .padding([6, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::ToggleServerPanel),
            button(text("Auth").size(12))
                .padding([6, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::ToggleAuthPanel),
            button(text("Back").size(12.5))
                .padding([6, 13])
                .style(theme::open_button_style(false))
                .on_press(Message::ToggleSettingsPanel),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // === Section 1: Theme Picker (2-column grid of visual swatch cards) ===
    let mut theme_rows = column![].spacing(8).width(Length::Fill);
    for pair in ThemePreset::ALL.chunks(2) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for &preset in pair {
            r = r.push(theme_card(preset, app.theme_preset == preset));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        theme_rows = theme_rows.push(r);
    }

    let theme_section = column![
        text("APPEARANCE & THEME").size(11.5).color(p.text_muted),
        theme_rows,
    ]
    .spacing(8)
    .width(Length::Fill);

    // === Section 2: Agents ===
    let mut agents_card_col = column![
        text("Registered CLI agents run directly inside Wavr's Agent tab and stream review output live.")
            .size(12)
            .color(p.text_muted)
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .spacing(10)
    .width(Length::Fill);

    // Quick-add agent presets not yet registered
    let available_presets: Vec<_> = AgentConfig::PRESETS
        .iter()
        .filter(|(name, _)| {
            let id = AgentConfig::make_id(name);
            !app.agents.iter().any(|a| a.id == id)
        })
        .collect();

    if !available_presets.is_empty() {
        let mut preset_items: Vec<Element<'_, Message>> =
            vec![text("Quick add:").size(11.5).color(p.text_muted).into()];
        for (name, cmd) in available_presets {
            preset_items.push(
                button(text(format!("+ {name}")).size(11.5))
                    .padding([3, 9])
                    .style(theme::subtle_button_style)
                    .on_press(Message::AddPresetAgent {
                        name: (*name).to_string(),
                        command: (*cmd).to_string(),
                    })
                    .into(),
            );
        }
        agents_card_col = agents_card_col.push(
            row(preset_items)
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap(),
        );
    }

    // Registered agents list
    if app.agents.is_empty() {
        agents_card_col = agents_card_col.push(
            text("No agents registered yet. Add a preset above or register any CLI agent below (claude, omp, agy, cursor, pi, codex, etc.).")
                .size(12)
                .color(p.text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    } else {
        let mut list = column![].spacing(6).width(Length::Fill);
        for agent_cfg in &app.agents {
            let is_default = app.default_agent_id.as_deref() == Some(agent_cfg.id.as_str());
            let mut info_col = column![
                row![
                    text(&agent_cfg.name).size(13).color(p.text_primary),
                    if is_default {
                        container(text("Default").size(10))
                            .padding([1, 7])
                            .style(theme::pill_style(p.color_open))
                    } else {
                        container(text("").size(1))
                    },
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(&agent_cfg.command)
                    .font(Font::MONOSPACE)
                    .size(11.5)
                    .color(p.text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            ]
            .spacing(2)
            .width(Length::Fill);

            if let Some(model) = &agent_cfg.model {
                info_col = info_col.push(
                    text(format!("default model: {model}"))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .color(p.color_accent),
                );
            }

            if let Some(dir) = &agent_cfg.working_dir {
                info_col = info_col.push(
                    text(format!("cwd: {dir}"))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .color(p.text_disabled),
                );
            }

            let mut actions = row![].spacing(6).align_y(Alignment::Center);
            if !is_default {
                actions = actions.push(
                    button(text("Set Default").size(11))
                        .padding([4, 8])
                        .style(theme::subtle_button_style)
                        .on_press(Message::SetDefaultAgent(agent_cfg.id.clone())),
                );
            }
            actions = actions.push(
                button(text("Remove").size(11))
                    .padding([4, 8])
                    .style(theme::danger_button_style)
                    .on_press(Message::RemoveAgent(agent_cfg.id.clone())),
            );

            list = list.push(
                container(
                    row![info_col, actions]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::card_style(is_default)),
            );
        }
        agents_card_col = agents_card_col.push(list);
    }

    // Add custom agent form
    let can_add_agent =
        !app.agent_name_input.trim().is_empty() && !app.agent_command_input.trim().is_empty();

    let add_agent_row = row![
        text_input("Name (e.g. Claude, omp, pi)", &app.agent_name_input)
            .on_input(Message::AgentNameInputChanged)
            .on_submit(Message::AddAgent)
            .padding([6, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(145.0)),
        text_input(
            "Command (e.g. claude -p {prompt} or omp)",
            &app.agent_command_input
        )
        .on_input(Message::AgentCommandInputChanged)
        .on_submit(Message::AddAgent)
        .padding([6, 9])
        .size(12)
        .style(theme::input_style)
        .width(Length::Fill),
        text_input("Model (optional)", &app.agent_model_input)
            .on_input(Message::AgentModelInputChanged)
            .on_submit(Message::AddAgent)
            .padding([6, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(130.0)),
        text_input("Working dir (optional)", &app.agent_workdir_input)
            .on_input(Message::AgentWorkdirInputChanged)
            .on_submit(Message::AddAgent)
            .padding([6, 9])
            .size(12)
            .style(theme::input_style)
            .width(Length::Fixed(135.0)),
        button(text("Add").size(12))
            .padding([6, 12])
            .style(theme::open_button_style(false))
            .on_press_maybe(can_add_agent.then_some(Message::AddAgent)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    agents_card_col = agents_card_col.push(add_agent_row);

    if let Some(err) = &app.agent_error {
        agents_card_col = agents_card_col.push(
            text(err)
                .size(11.5)
                .color(p.color_closed)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    }

    agents_card_col = agents_card_col
        .push(rule::horizontal(1).style(theme::rule_style))
        .push(
            column![
                text("Review prompt template").size(12.5).color(p.text_primary),
                text("Placeholders: {repo}, {number}, {title}, {url}, {branch}, {base}, {author}. Command supports {prompt} & {model} (or auto-injects --model on override).")
                    .size(11)
                    .color(p.text_muted),
                text_input("Review prompt template...", &app.agent_prompt_template)
                    .on_input(Message::AgentPromptTemplateChanged)
                    .padding([6, 9])
                    .size(12)
                    .style(theme::input_style)
                    .width(Length::Fill),
            ]
            .spacing(4)
            .width(Length::Fill),
        );

    let agents_section = column![
        text("AGENTS").size(11.5).color(p.text_muted),
        container(agents_card_col)
            .padding(14)
            .width(Length::Fill)
            .style(theme::section_card_style),
    ]
    .spacing(8)
    .width(Length::Fill);

    // === Section 3: PR Defaults ===
    let auto_refresh_picker = pick_list(
        AutoRefreshInterval::ALL,
        Some(app.auto_refresh_interval),
        Message::AutoRefreshIntervalChanged,
    )
    .padding([6, 10])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(160.0));

    let merge_picker = pick_list(
        MergeMethod::ALL,
        Some(app.default_merge_method),
        Message::DefaultMergeMethodChanged,
    )
    .padding([6, 10])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(160.0));

    let scope_picker = pick_list(PrScope::ALL, Some(app.scope), Message::ScopeChanged)
        .padding([6, 10])
        .text_size(12.5)
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style)
        .width(Length::Fixed(160.0));

    let state_picker = pick_list(
        StateFilter::ALL,
        Some(app.state_filter),
        Message::StateFilterChanged,
    )
    .padding([6, 10])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(160.0));

    let pr_defaults_card = container(
        column![
            setting_row(
                "Auto-refresh PR list",
                "Automatically refresh your pull requests in the background",
                auto_refresh_picker.into(),
            ),
            rule::horizontal(1).style(theme::rule_style),
            setting_row(
                "Default merge method",
                "Pre-selected strategy when confirming a PR merge",
                merge_picker.into(),
            ),
            rule::horizontal(1).style(theme::rule_style),
            setting_row(
                "Default PR scope",
                "Which PRs to query for the active username",
                scope_picker.into(),
            ),
            rule::horizontal(1).style(theme::rule_style),
            setting_row(
                "Default PR state",
                "Initial state filter for pull request lists",
                state_picker.into(),
            ),
            rule::horizontal(1).style(theme::rule_style),
            checkbox(app.sidebar_visible)
                .label("Show repository sidebar")
                .text_size(12.5)
                .size(16)
                .on_toggle(Message::SetSidebarVisible),
        ]
        .spacing(10)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::section_card_style);

    let pr_defaults_section = column![
        text("PULL REQUEST DEFAULTS").size(11.5).color(p.text_muted),
        pr_defaults_card,
    ]
    .spacing(8)
    .width(Length::Fill);

    // === Section 3: Need Review & Notifications ===
    let poll_picker = pick_list(
        PollInterval::ALL,
        Some(app.watch_poll_interval),
        Message::WatchPollIntervalChanged,
    )
    .padding([6, 10])
    .text_size(12.5)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(175.0));

    let watch_card = container(
        column![
            setting_row(
                "Watch check interval",
                "How often Wavr checks watched repos for new PRs",
                poll_picker.into(),
            ),
            rule::horizontal(1).style(theme::rule_style),
            row![
                column![
                    checkbox(app.notify_on_new_pr)
                        .label("Send Mac notifications when teammates open a PR")
                        .text_size(12.5)
                        .size(16)
                        .on_toggle(Message::ToggleNotifyOnNewPr),
                    checkbox(app.watch_exclude_drafts)
                        .label("Hide draft PRs in Need Review")
                        .text_size(12.5)
                        .size(16)
                        .on_toggle(Message::ToggleWatchExcludeDrafts),
                ]
                .spacing(8)
                .width(Length::Fill),
                button(text("Test Alert").size(12))
                    .padding([6, 12])
                    .style(theme::subtle_button_style)
                    .on_press(Message::SendTestNotification),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::section_card_style);

    let watch_section = column![
        text("NEED REVIEW & ALERTS").size(11.5).color(p.text_muted),
        watch_card,
    ]
    .spacing(8)
    .width(Length::Fill);

    // === Section 4: Config File & Reset ===
    let config_path_str = config_file_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "Unavailable".to_string());

    let mut config_actions = row![].spacing(6).align_y(Alignment::Center);
    if let Some(path) = config_file_path() {
        let path_str = path.display().to_string();
        let path_copied = app.is_copied("config-path");
        config_actions = config_actions
            .push(
                button(
                    text(if path_copied { "Copied" } else { "Copy Path" })
                        .size(11.5)
                        .color(if path_copied {
                            p.color_open
                        } else {
                            p.text_primary
                        }),
                )
                .padding([5, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::CopyText {
                    key: "config-path".to_string(),
                    value: path_str,
                }),
            )
            .push(
                button(text("Open Folder").size(11.5))
                    .padding([5, 10])
                    .style(theme::subtle_button_style)
                    .on_press(Message::OpenConfigFolder),
            );
    }
    config_actions = config_actions.push(
        button(text("Reset Preferences").size(11.5))
            .padding([5, 10])
            .style(theme::danger_button_style)
            .on_press(Message::ResetPreferences),
    );

    let config_card = container(
        column![
            row![
                column![
                    text("Config file").size(12.5).color(p.text_primary),
                    text(config_path_str)
                        .font(Font::MONOSPACE)
                        .size(11.5)
                        .color(p.text_muted)
                        .wrapping(text::Wrapping::WordOrGlyph),
                ]
                .spacing(3)
                .width(Length::Fill),
                config_actions,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
            text(format!(
                "Stored in config: {} servers · {} sessions · {} watched repos on {}",
                app.servers.len(),
                app.sessions.len(),
                app.watched_repos.len(),
                app.active_server.name
            ))
            .size(11.5)
            .color(p.text_muted),
        ]
        .spacing(8)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::section_card_style);

    let config_section = column![
        text("CONFIGURATION").size(11.5).color(p.text_muted),
        config_card,
    ]
    .spacing(8)
    .width(Length::Fill);

    let mod_key = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };

    let shortcuts_card = container(
        text(format!(
            "{mod_key}+F / `/` Filter  ·  {mod_key}+L Username  ·  {mod_key}+R Refresh  ·  {mod_key}+B Sidebar  ·  {mod_key}+[/] Cycle Session  ·  {mod_key}+, Settings  ·  j/k Navigate  ·  1/2/3 Tabs  ·  e Expand  ·  Esc Close"
        ))
        .size(11.5)
        .color(p.text_muted)
        .wrapping(text::Wrapping::WordOrGlyph),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::section_card_style);

    let shortcuts_section = column![
        text("KEYBOARD SHORTCUTS").size(11.5).color(p.text_muted),
        shortcuts_card,
    ]
    .spacing(8)
    .width(Length::Fill);

    let mut body = column![]
        .spacing(16)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    if let Some(notice) = &app.notice_banner {
        let accent = match notice.kind {
            NoticeKind::Success => p.color_open,
            NoticeKind::Info => p.color_accent,
            NoticeKind::Warning => p.color_warn,
        };
        body = body.push(
            container(
                row![
                    text(&notice.message)
                        .size(12)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                    button(text("Dismiss").size(11))
                        .padding([2, 8])
                        .style(theme::subtle_button_style)
                        .on_press(Message::DismissNotice),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(theme::banner_style(accent)),
        );
    }

    body = body
        .push(theme_section)
        .push(agents_section)
        .push(pr_defaults_section)
        .push(watch_section)
        .push(config_section)
        .push(shortcuts_section);

    let card = column![
        header,
        rule::horizontal(1).style(theme::rule_style),
        scrollable(body)
            .direction(theme::thin_scrollbar())
            .style(theme::scrollable_style)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(12)
    .width(Length::Fill)
    .height(Length::Fill);

    container(
        container(card)
            .padding(22)
            .width(Length::Fill)
            .height(Length::Fill)
            .max_width(780)
            .style(theme::detail_panel_style),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(theme::workspace_style)
    .into()
}

fn theme_card<'a>(preset: ThemePreset, is_active: bool) -> Element<'a, Message> {
    let active_p = theme::palette();
    let preview = theme::palette_for(preset);

    let swatches = row![
        swatch(preview.bg_app),
        swatch(preview.bg_surface),
        swatch(preview.color_accent),
        swatch(preview.color_open),
        swatch(preview.color_merged),
        swatch(preview.color_closed),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let mut title_row = row![
        text(preset.label())
            .size(13.5)
            .color(active_p.text_primary)
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if is_active {
        title_row = title_row.push(
            container(text("Active").size(10.5))
                .padding([1, 7])
                .style(theme::pill_style(active_p.color_open)),
        );
    }

    let content = column![
        title_row,
        text(preset.description())
            .size(11.5)
            .color(active_p.text_muted)
            .wrapping(text::Wrapping::WordOrGlyph),
        swatches,
    ]
    .spacing(7)
    .width(Length::Fill);

    button(content)
        .padding([10, 12])
        .width(Length::Fill)
        .style(theme::pr_card_button_style(is_active, false))
        .on_press(Message::ThemeChanged(preset))
        .into()
}

fn swatch<'a>(color: iced::Color) -> Element<'a, Message> {
    container(
        Space::new()
            .width(Length::Fixed(18.0))
            .height(Length::Fixed(12.0)),
    )
    .style(theme::swatch_style(color))
    .into()
}

fn setting_row<'a>(
    title: &'a str,
    subtitle: &'a str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let p = theme::palette();
    row![
        column![
            text(title).size(13).color(p.text_primary),
            text(subtitle)
                .size(11.5)
                .color(p.text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill),
        control,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}
