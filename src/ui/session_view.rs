use iced::widget::{button, column, container, pick_list, row, rule, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::config::Session;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let header = row![
        text("Sessions (User + Server)")
            .size(18)
            .color(theme::palette().text_primary)
            .width(Length::Fill),
        button(text("Back").size(13))
            .padding([6, 12])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleSessionPanel),
    ]
    .align_y(Alignment::Center);

    let current_user = app.username_input.trim().trim_start_matches('@');
    let current_is_saved = app.active_session().is_some();

    let mut current_bar = row![
        column![
            text("Current Workspace").size(11.5).color(theme::palette().text_muted),
            text(if current_user.is_empty() {
                format!("No username · {}", app.active_server.name)
            } else {
                format!("@{current_user} · {}", app.active_server.name)
            })
            .size(13.5)
            .color(theme::palette().text_primary),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if !current_user.is_empty() && !current_is_saved {
        current_bar = current_bar.push(
            button(text("Save Current Session").size(12))
                .padding([6, 12])
                .style(theme::open_button_style(false))
                .on_press(Message::SaveCurrentSession),
        );
    } else if current_is_saved {
        current_bar = current_bar.push(
            container(text("Saved").size(11))
                .padding([2, 8])
                .style(theme::pill_style(theme::palette().color_open)),
        );
    }

    let mut session_list = column![]
        .spacing(8)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    if app.sessions.is_empty() {
        session_list = session_list.push(
            container(
                text("No saved sessions yet. Save your current workspace or add one below to switch between users and GitHub servers with one click (or Cmd+[ / Cmd+]).")
                    .size(12.5)
                    .color(theme::palette().text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::section_card_style),
        );
    } else {
        for session in &app.sessions {
            let is_active = app.active_session_id.as_deref() == Some(session.id.as_str());
            let server_name = app
                .servers
                .iter()
                .find(|s| s.base_url == session.server_base_url)
                .map(|s| s.name.as_str())
                .unwrap_or(session.server_base_url.as_str());

            let mut meta_parts = vec![format!("@{}", session.username), server_name.to_string()];
            if let Some(scope) = session.scope {
                meta_parts.push(scope.to_string());
            }
            if let Some(state) = session.state {
                meta_parts.push(state.to_string());
            }

            let info = column![
                row![
                    text(&session.label)
                        .size(14)
                        .color(theme::palette().text_primary)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    if is_active {
                        container(text("Active").size(10.5))
                            .padding([1, 8])
                            .style(theme::pill_style(theme::palette().color_open))
                    } else {
                        container(text(server_name).size(10.5))
                            .padding([1, 8])
                            .style(theme::pill_style(theme::palette().text_muted))
                    },
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap(),
                text(meta_parts.join(" · "))
                    .size(12)
                    .color(theme::palette().text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            ]
            .spacing(3)
            .width(Length::Fill);

            let mut actions = row![].spacing(6).align_y(Alignment::Center);

            if !is_active {
                actions = actions.push(
                    button(text("Switch").size(12))
                        .padding([5, 12])
                        .style(theme::open_button_style(false))
                        .on_press(Message::SessionSelected(session.clone())),
                );
            }

            actions = actions.push(
                button(text("Remove").size(12))
                    .padding([5, 10])
                    .style(theme::danger_button_style)
                    .on_press(Message::RemoveSession(session.id.clone())),
            );

            session_list = session_list.push(
                container(
                    row![info, actions]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
                .padding([10, 12])
                .width(Length::Fill)
                .clip(true)
                .style(theme::card_style(is_active)),
            );
        }
    }

    let server_picker = pick_list(
        &app.servers[..],
        Some(&app.session_server),
        Message::SessionServerSelected,
    )
    .padding([8, 10])
    .text_size(13)
    .style(theme::pick_list_style)
    .menu_style(theme::menu_style)
    .width(Length::Fixed(200.0));

    let username_input = text_input("GitHub username (e.g. octocat)", &app.session_username_input)
        .on_input(Message::SessionUsernameChanged)
        .on_submit(Message::AddSession)
        .padding([8, 12])
        .size(13)
        .style(theme::input_style)
        .width(Length::Fill);

    let label_input = text_input(
        "Session label (optional, e.g. Work or Open Source)",
        &app.session_label_input,
    )
    .on_input(Message::SessionLabelChanged)
    .on_submit(Message::AddSession)
    .padding([8, 12])
    .size(13)
    .style(theme::input_style)
    .width(Length::Fill);

    let can_add = Session::new(
        &app.session_label_input,
        &app.session_server,
        &app.session_username_input,
        None,
        None,
    )
    .is_ok();

    let add_btn = button(text("Add & Switch").size(13))
        .padding([8, 16])
        .style(theme::open_button_style(false))
        .on_press_maybe(can_add.then_some(Message::AddSession));

    let mut form = column![
        text("Create Session").size(15).color(theme::palette().text_primary),
        row![server_picker, username_input]
            .spacing(8)
            .align_y(Alignment::Center),
        label_input,
        row![add_btn].spacing(10),
    ]
    .spacing(10)
    .width(Length::Fill);

    if let Some(err) = &app.session_error {
        form = form.push(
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

    let card = column![
        header,
        rule::horizontal(1).style(theme::rule_style),
        container(current_bar)
            .padding([10, 12])
            .width(Length::Fill)
            .style(theme::section_card_style),
        container(
            scrollable(session_list)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollable_style)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .max_height(250),
        rule::horizontal(1).style(theme::rule_style),
        form,
    ]
    .spacing(12)
    .width(Length::Fill);

    container(
        container(card)
            .padding(24)
            .width(Length::Fill)
            .max_width(660)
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
