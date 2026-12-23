use iced::widget::{button, column, container, row, rule, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::github::server::GitHubServer;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let header = row![
        text("GitHub Servers")
            .size(18)
            .color(theme::palette().text_primary)
            .width(Length::Fill),
        button(text("Back").size(13))
            .padding([6, 12])
            .style(theme::subtle_button_style)
            .on_press(Message::ToggleServerPanel),
    ]
    .align_y(Alignment::Center);

    let mut server_list = column![]
        .spacing(8)
        .width(Length::Fill)
        .padding(theme::scroll_padding());

    for server in &app.servers {
        let is_active = server.base_url == app.active_server.base_url;

        let info = column![
            row![
                text(&server.name)
                    .size(14)
                    .color(theme::palette().text_primary)
                    .wrapping(text::Wrapping::WordOrGlyph),
                if is_active {
                    container(text("Active").size(11))
                        .padding([1, 8])
                        .style(theme::pill_style(theme::palette().color_open))
                } else {
                    container(
                        text(if server.is_github_com() {
                            "Public"
                        } else {
                            "Private / Local"
                        })
                        .size(11),
                    )
                    .padding([1, 8])
                    .style(theme::pill_style(theme::palette().text_muted))
                }
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            text(format!("GraphQL: {}", server.graphql_endpoint()))
                .size(12)
                .color(theme::palette().text_muted)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(4)
        .width(Length::Fill);

        let mut actions = row![].spacing(6).align_y(Alignment::Center);

        if !is_active {
            actions = actions.push(
                button(text("Select").size(12))
                    .padding([5, 12])
                    .style(theme::open_button_style(false))
                    .on_press(Message::ServerSelected(server.clone())),
            );
        }

        if !server.is_github_com() {
            actions = actions.push(
                button(text("Remove").size(12))
                    .padding([5, 10])
                    .style(theme::danger_button_style)
                    .on_press(Message::RemoveServer(server.base_url.clone())),
            );
        }

        server_list = server_list.push(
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

    let name_input = text_input(
        "Label (optional, e.g. Work GHES or Local)",
        &app.server_name_input,
    )
    .on_input(Message::ServerNameInputChanged)
    .on_submit(Message::AddServer)
    .padding([8, 12])
    .size(13)
    .style(theme::input_style)
    .width(Length::Fill);

    let url_input = text_input(
        "https://github.company.com or http://localhost:8080/graphql",
        &app.server_url_input,
    )
    .on_input(Message::ServerUrlInputChanged)
    .on_submit(Message::AddServer)
    .padding([8, 12])
    .size(13)
    .style(theme::input_style)
    .width(Length::Fill);

    let parsed_preview = if app.server_url_input.trim().is_empty() {
        None
    } else {
        Some(GitHubServer::from_input(
            &app.server_name_input,
            &app.server_url_input,
        ))
    };

    let can_add = parsed_preview.as_ref().is_some_and(Result::is_ok);

    let preview_line: Element<'_, Message> = match parsed_preview {
        None => text("Enter a GitHub Enterprise hostname or local server URL. Endpoints default to /api/graphql unless ending with /graphql.")
            .size(12)
            .color(theme::palette().text_muted)
            .wrapping(text::Wrapping::WordOrGlyph)
            .into(),
        Some(Ok(preview)) => text(format!(
            "Resolved GraphQL endpoint: {}",
            preview.graphql_endpoint()
        ))
        .size(12)
        .color(theme::palette().color_accent)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into(),
        Some(Err(err)) => text(err)
            .size(12)
            .color(theme::palette().color_closed)
            .wrapping(text::Wrapping::WordOrGlyph)
            .into(),
    };

    let add_btn = button(text("Add & Switch").size(13))
        .padding([8, 16])
        .style(theme::open_button_style(false))
        .on_press_maybe(can_add.then_some(Message::AddServer));

    let mut form = column![
        text("Add Private or Local Server")
            .size(15)
            .color(theme::palette().text_primary),
        name_input,
        url_input,
        preview_line,
        row![add_btn].spacing(10),
    ]
    .spacing(10)
    .width(Length::Fill);

    if let Some(err) = &app.server_error {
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
        container(
            scrollable(server_list)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollable_style)
                .width(Length::Fill)
        )
        .width(Length::Fill)
        .max_height(260),
        rule::horizontal(1).style(theme::rule_style),
        form,
    ]
    .spacing(14)
    .width(Length::Fill);

    container(
        container(card)
            .padding(24)
            .width(Length::Fill)
            .max_width(640)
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
