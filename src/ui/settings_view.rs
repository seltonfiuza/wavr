use iced::widget::{
    Space, button, checkbox, column, container, pick_list, row, rule, scrollable, text,
};
use iced::{Alignment, Element, Font, Length};

use crate::app::{App, Message};
use crate::config::{PollInterval, ThemePreset, config_file_path};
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

    // === Section 2: PR Defaults ===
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
        config_actions = config_actions
            .push(
                button(text("Copy Path").size(11.5))
                    .padding([5, 10])
                    .style(theme::subtle_button_style)
                    .on_press(Message::CopyText {
                        label: "config path".to_string(),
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

    let body = column![
        theme_section,
        pr_defaults_section,
        watch_section,
        config_section,
        shortcuts_section,
    ]
    .spacing(16)
    .width(Length::Fill)
    .padding(theme::scroll_padding());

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
