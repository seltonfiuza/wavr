use iced::widget::{button, checkbox, column, container, row, rule, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message, NoticeKind};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let token_input = text_input("ghp_... or github_pat_...", &app.token_input)
        .on_input(Message::TokenInputChanged)
        .on_submit(Message::SubmitToken)
        .secure(true)
        .padding([8, 12])
        .size(13)
        .style(theme::input_style)
        .width(Length::Fill);

    let save_checkbox = checkbox(app.save_token_to_keychain)
        .label("Save token securely in OS Keychain for this server")
        .on_toggle(Message::ToggleSaveToken);

    let detect_label = if app.auth_resolving {
        "Detecting..."
    } else {
        "Detect gh CLI / env"
    };

    let mut action_buttons: Vec<Element<'_, Message>> = vec![
        button(text("Connect").size(13))
            .padding([8, 16])
            .style(theme::open_button_style(false))
            .on_press_maybe((!app.token_input.trim().is_empty()).then_some(Message::SubmitToken))
            .into(),
        button(text(detect_label).size(13))
            .padding([8, 14])
            .style(theme::subtle_button_style)
            .on_press_maybe((!app.auth_resolving).then_some(Message::RetryAutoAuth))
            .into(),
        button(text("Switch Server").size(13))
            .padding([8, 14])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleServerPanel)
            .into(),
    ];

    if app
        .auth
        .as_ref()
        .is_some_and(|a| a.source == crate::github::AuthSource::Keychain)
    {
        action_buttons.push(
            button(text("Forget Keychain Token").size(13))
                .padding([8, 14])
                .style(theme::danger_button_style)
                .on_press(Message::ClearKeychainToken)
                .into(),
        );
    }

    if app.auth.is_some() {
        action_buttons.push(
            button(text("Cancel").size(13))
                .padding([8, 14])
                .style(theme::subtle_button_style)
                .on_press(Message::ToggleAuthPanel)
                .into(),
        );
    }

    let actions = row(action_buttons)
        .spacing(10)
        .align_y(Alignment::Center)
        .wrap();

    let hint = if app.active_server.is_github_com() {
        "Checks GITHUB_TOKEN, GH_TOKEN, `gh auth token --hostname github.com`, and OS Keychain."
            .to_string()
    } else {
        let host = app
            .active_server
            .hostname()
            .unwrap_or_else(|| app.active_server.base_url.clone());
        format!(
            "Checks GH_ENTERPRISE_TOKEN, `gh auth token --hostname {host}`, and OS Keychain scoped to this server."
        )
    };

    let mut card_content = column![
        text(format!("Connect to {}", app.active_server.name))
            .size(18)
            .color(theme::palette().text_primary)
            .wrapping(text::Wrapping::WordOrGlyph),
        text(format!(
            "GraphQL endpoint: {}",
            app.active_server.graphql_endpoint()
        ))
        .size(12)
        .color(theme::palette().color_accent)
        .wrapping(text::Wrapping::WordOrGlyph),
        rule::horizontal(1).style(theme::rule_style),
        text(hint)
            .size(12.5)
            .color(theme::palette().text_muted)
            .wrapping(text::Wrapping::WordOrGlyph),
        token_input,
        save_checkbox,
        actions,
    ]
    .spacing(12)
    .width(Length::Fill);

    if let Some(notice) = &app.notice_banner {
        let accent = match notice.kind {
            NoticeKind::Success => theme::palette().color_open,
            NoticeKind::Info => theme::palette().color_accent,
            NoticeKind::Warning => theme::palette().color_warn,
        };
        card_content = card_content.push(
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
            .padding(10)
            .width(Length::Fill)
            .style(theme::banner_style(accent)),
        );
    }

    if let Some(err) = &app.auth_error {
        card_content = card_content.push(
            container(
                text(err)
                    .size(12)
                    .color(theme::palette().color_closed)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::banner_style(theme::palette().color_closed)),
        );
    }

    container(
        container(card_content)
            .padding(24)
            .width(Length::Fill)
            .max_width(580)
            .style(theme::detail_panel_style),
    )
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(theme::workspace_style)
    .into()
}
