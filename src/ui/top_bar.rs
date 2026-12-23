use iced::widget::{button, column, container, pick_list, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, LoadStatus, Message, NoticeKind, SidebarSection, search_input_id};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = theme::palette();
    let is_loading = match app.active_section {
        SidebarSection::Repositories | SidebarSection::Agent => {
            matches!(app.status, LoadStatus::Loading)
        }
        SidebarSection::NeedReview => matches!(app.watch_status, LoadStatus::Loading),
    };

    let sidebar_btn = button(
        text(if app.sidebar_visible { "◧" } else { "☰" })
            .size(14)
            .color(p.text_secondary),
    )
    .padding([4, 8])
    .style(theme::ghost_button_style)
    .on_press(Message::ToggleSidebar);

    let mut bar = row![sidebar_btn, text("wavr").size(16).color(p.color_accent),]
        .spacing(8)
        .align_y(Alignment::Center);

    // Primary context switcher: Session (user + server)
    if !app.sessions.is_empty() {
        let session_picker = pick_list(
            &app.sessions[..],
            app.active_session(),
            Message::SessionSelected,
        )
        .placeholder("Select session...")
        .padding([5, 10])
        .text_size(12.5)
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style)
        .width(Length::Fixed(215.0));

        bar = bar.push(session_picker);
    } else {
        let label = if app.username_input.trim().is_empty() {
            app.active_server.name.clone()
        } else {
            format!(
                "@{} · {}",
                app.username_input.trim().trim_start_matches('@'),
                app.active_server.name
            )
        };
        bar = bar.push(
            button(text(label).size(12.5).color(p.text_primary))
                .padding([5, 10])
                .style(theme::subtle_button_style)
                .on_press(Message::ToggleSessionPanel),
        );
    }

    if app.active_session().is_none() && !app.username_input.trim().is_empty() {
        bar = bar.push(
            button(text("+ Save").size(11.5))
                .padding([5, 9])
                .style(theme::open_button_style(false))
                .on_press(Message::SaveCurrentSession),
        );
    }

    // Spacious central search input
    let search_input = text_input(
        "Filter PRs (title, #num, @author, branch, label)...",
        &app.search_query,
    )
    .id(search_input_id())
    .on_input(Message::SearchChanged)
    .padding([6, 10])
    .size(13)
    .style(theme::input_style)
    .width(Length::Fill);

    bar = bar.push(search_input);

    if !app.search_query.is_empty() {
        bar = bar.push(
            button(text("×").size(13))
                .padding([4, 8])
                .style(theme::ghost_button_style)
                .on_press(Message::SearchChanged(String::new())),
        );
    }

    let refresh_msg = match app.active_section {
        SidebarSection::Repositories => {
            (!is_loading && !app.username_input.trim().is_empty()).then_some(Message::FetchPrs)
        }
        SidebarSection::NeedReview => {
            (!is_loading && !app.watched_repos.is_empty()).then_some(Message::PollWatchedRepos)
        }
        SidebarSection::Agent => {
            (!app.username_input.trim().is_empty()).then_some(Message::FetchPrs)
        }
    };

    let refresh_btn = button(text(if is_loading { "Loading..." } else { "Refresh" }).size(12.5))
        .padding([6, 12])
        .style(theme::open_button_style(false))
        .on_press_maybe(refresh_msg);

    let settings_btn = button(text("Settings").size(12.5))
        .padding([6, 11])
        .style(theme::subtle_button_style)
        .on_press(Message::ToggleSettingsPanel);

    bar = bar.push(refresh_btn).push(settings_btn);

    let mut content = column![bar].spacing(8);

    if let Some(notice) = &app.notice_banner {
        let accent = match notice.kind {
            NoticeKind::Success => p.color_open,
            NoticeKind::Info => p.color_accent,
            NoticeKind::Warning => p.color_warn,
        };
        content = content.push(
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

    container(content)
        .padding([9, 14])
        .width(Length::Fill)
        .clip(true)
        .style(theme::top_bar_style)
        .into()
}
