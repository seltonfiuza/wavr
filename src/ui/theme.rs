use std::sync::atomic::{AtomicU8, Ordering};

use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{button, container, markdown, pick_list, rule, scrollable, text_input};
use iced::{Background, Border, Color, Font, Padding, Shadow, Theme, Vector, border};

use crate::config::ThemePreset;
use crate::domain::diff::DiffLineKind;

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);

#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub is_light: bool,
    pub bg_app: Color,
    pub bg_surface: Color,
    pub bg_card: Color,
    pub bg_input: Color,
    pub bg_elevated: Color,
    pub bg_selected: Color,
    pub bg_selected_hover: Color,

    pub border_subtle: Color,
    pub border_hover: Color,
    pub border_accent: Color,

    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,

    pub color_open: Color,
    pub color_merged: Color,
    pub color_closed: Color,
    pub color_draft: Color,
    pub color_warn: Color,
    pub color_accent: Color,

    pub diff_add_text: Color,
    pub diff_del_text: Color,
}

const MIDNIGHT: UiPalette = UiPalette {
    is_light: false,
    bg_app: Color::from_rgb(0.055, 0.067, 0.094),
    bg_surface: Color::from_rgb(0.082, 0.098, 0.137),
    bg_card: Color::from_rgb(0.098, 0.118, 0.165),
    bg_input: Color::from_rgb(0.063, 0.078, 0.110),
    bg_elevated: Color::from_rgb(0.129, 0.157, 0.220),
    bg_selected: Color::from_rgb(0.118, 0.173, 0.286),
    bg_selected_hover: Color::from_rgb(0.145, 0.212, 0.345),
    border_subtle: Color::from_rgb(0.165, 0.200, 0.275),
    border_hover: Color::from_rgb(0.245, 0.298, 0.408),
    border_accent: Color::from_rgb(0.353, 0.569, 0.980),
    text_primary: Color::from_rgb(0.918, 0.941, 0.980),
    text_secondary: Color::from_rgb(0.733, 0.776, 0.855),
    text_muted: Color::from_rgb(0.545, 0.596, 0.698),
    text_disabled: Color::from_rgb(0.376, 0.420, 0.510),
    color_open: Color::from_rgb(0.243, 0.788, 0.494),
    color_merged: Color::from_rgb(0.667, 0.498, 0.969),
    color_closed: Color::from_rgb(0.941, 0.400, 0.435),
    color_draft: Color::from_rgb(0.565, 0.616, 0.714),
    color_warn: Color::from_rgb(0.941, 0.725, 0.310),
    color_accent: Color::from_rgb(0.353, 0.569, 0.980),
    diff_add_text: Color::from_rgb(0.686, 0.945, 0.788),
    diff_del_text: Color::from_rgb(0.980, 0.722, 0.741),
};

const TOKYO_NIGHT: UiPalette = UiPalette {
    is_light: false,
    bg_app: Color::from_rgb(0.086, 0.090, 0.133),
    bg_surface: Color::from_rgb(0.102, 0.106, 0.149),
    bg_card: Color::from_rgb(0.122, 0.133, 0.192),
    bg_input: Color::from_rgb(0.075, 0.082, 0.118),
    bg_elevated: Color::from_rgb(0.161, 0.176, 0.255),
    bg_selected: Color::from_rgb(0.169, 0.204, 0.345),
    bg_selected_hover: Color::from_rgb(0.204, 0.247, 0.412),
    border_subtle: Color::from_rgb(0.212, 0.227, 0.329),
    border_hover: Color::from_rgb(0.314, 0.341, 0.486),
    border_accent: Color::from_rgb(0.478, 0.635, 0.969),
    text_primary: Color::from_rgb(0.753, 0.792, 0.961),
    text_secondary: Color::from_rgb(0.663, 0.694, 0.839),
    text_muted: Color::from_rgb(0.451, 0.478, 0.635),
    text_disabled: Color::from_rgb(0.337, 0.373, 0.537),
    color_open: Color::from_rgb(0.620, 0.808, 0.416),
    color_merged: Color::from_rgb(0.733, 0.604, 0.969),
    color_closed: Color::from_rgb(0.969, 0.463, 0.557),
    color_draft: Color::from_rgb(0.451, 0.478, 0.635),
    color_warn: Color::from_rgb(0.878, 0.686, 0.408),
    color_accent: Color::from_rgb(0.478, 0.635, 0.969),
    diff_add_text: Color::from_rgb(0.761, 0.918, 0.616),
    diff_del_text: Color::from_rgb(0.988, 0.706, 0.761),
};

const CATPPUCCIN_MOCHA: UiPalette = UiPalette {
    is_light: false,
    bg_app: Color::from_rgb(0.094, 0.094, 0.145),
    bg_surface: Color::from_rgb(0.118, 0.118, 0.180),
    bg_card: Color::from_rgb(0.145, 0.145, 0.216),
    bg_input: Color::from_rgb(0.082, 0.082, 0.129),
    bg_elevated: Color::from_rgb(0.192, 0.196, 0.267),
    bg_selected: Color::from_rgb(0.220, 0.200, 0.337),
    bg_selected_hover: Color::from_rgb(0.263, 0.239, 0.396),
    border_subtle: Color::from_rgb(0.271, 0.278, 0.353),
    border_hover: Color::from_rgb(0.345, 0.357, 0.439),
    border_accent: Color::from_rgb(0.796, 0.651, 0.969),
    text_primary: Color::from_rgb(0.804, 0.839, 0.957),
    text_secondary: Color::from_rgb(0.729, 0.761, 0.871),
    text_muted: Color::from_rgb(0.576, 0.600, 0.698),
    text_disabled: Color::from_rgb(0.424, 0.439, 0.525),
    color_open: Color::from_rgb(0.651, 0.890, 0.631),
    color_merged: Color::from_rgb(0.796, 0.651, 0.969),
    color_closed: Color::from_rgb(0.953, 0.545, 0.659),
    color_draft: Color::from_rgb(0.576, 0.600, 0.698),
    color_warn: Color::from_rgb(0.976, 0.886, 0.686),
    color_accent: Color::from_rgb(0.537, 0.706, 0.980),
    diff_add_text: Color::from_rgb(0.749, 0.945, 0.733),
    diff_del_text: Color::from_rgb(0.980, 0.722, 0.792),
};

const NORD: UiPalette = UiPalette {
    is_light: false,
    bg_app: Color::from_rgb(0.145, 0.165, 0.204),
    bg_surface: Color::from_rgb(0.180, 0.204, 0.251),
    bg_card: Color::from_rgb(0.208, 0.235, 0.290),
    bg_input: Color::from_rgb(0.157, 0.180, 0.224),
    bg_elevated: Color::from_rgb(0.231, 0.259, 0.322),
    bg_selected: Color::from_rgb(0.247, 0.314, 0.408),
    bg_selected_hover: Color::from_rgb(0.286, 0.365, 0.471),
    border_subtle: Color::from_rgb(0.263, 0.298, 0.369),
    border_hover: Color::from_rgb(0.353, 0.400, 0.490),
    border_accent: Color::from_rgb(0.533, 0.753, 0.816),
    text_primary: Color::from_rgb(0.925, 0.937, 0.957),
    text_secondary: Color::from_rgb(0.847, 0.871, 0.914),
    text_muted: Color::from_rgb(0.604, 0.659, 0.749),
    text_disabled: Color::from_rgb(0.451, 0.502, 0.592),
    color_open: Color::from_rgb(0.639, 0.745, 0.549),
    color_merged: Color::from_rgb(0.706, 0.557, 0.678),
    color_closed: Color::from_rgb(0.749, 0.380, 0.416),
    color_draft: Color::from_rgb(0.604, 0.659, 0.749),
    color_warn: Color::from_rgb(0.922, 0.796, 0.545),
    color_accent: Color::from_rgb(0.533, 0.753, 0.816),
    diff_add_text: Color::from_rgb(0.761, 0.855, 0.686),
    diff_del_text: Color::from_rgb(0.918, 0.643, 0.671),
};

const GRUVBOX_DARK: UiPalette = UiPalette {
    is_light: false,
    bg_app: Color::from_rgb(0.114, 0.125, 0.129),
    bg_surface: Color::from_rgb(0.157, 0.157, 0.157),
    bg_card: Color::from_rgb(0.196, 0.188, 0.184),
    bg_input: Color::from_rgb(0.129, 0.133, 0.133),
    bg_elevated: Color::from_rgb(0.235, 0.220, 0.212),
    bg_selected: Color::from_rgb(0.278, 0.247, 0.204),
    bg_selected_hover: Color::from_rgb(0.329, 0.290, 0.235),
    border_subtle: Color::from_rgb(0.314, 0.286, 0.271),
    border_hover: Color::from_rgb(0.400, 0.361, 0.329),
    border_accent: Color::from_rgb(0.980, 0.741, 0.184),
    text_primary: Color::from_rgb(0.922, 0.859, 0.698),
    text_secondary: Color::from_rgb(0.835, 0.769, 0.631),
    text_muted: Color::from_rgb(0.659, 0.600, 0.518),
    text_disabled: Color::from_rgb(0.486, 0.435, 0.392),
    color_open: Color::from_rgb(0.722, 0.733, 0.149),
    color_merged: Color::from_rgb(0.827, 0.525, 0.608),
    color_closed: Color::from_rgb(0.984, 0.286, 0.204),
    color_draft: Color::from_rgb(0.659, 0.600, 0.518),
    color_warn: Color::from_rgb(0.980, 0.741, 0.184),
    color_accent: Color::from_rgb(0.514, 0.647, 0.596),
    diff_add_text: Color::from_rgb(0.831, 0.847, 0.427),
    diff_del_text: Color::from_rgb(0.992, 0.620, 0.569),
};

const GITHUB_LIGHT: UiPalette = UiPalette {
    is_light: true,
    bg_app: Color::from_rgb(0.965, 0.973, 0.980),
    bg_surface: Color::from_rgb(1.000, 1.000, 1.000),
    bg_card: Color::from_rgb(0.988, 0.992, 0.996),
    bg_input: Color::from_rgb(1.000, 1.000, 1.000),
    bg_elevated: Color::from_rgb(0.941, 0.953, 0.969),
    bg_selected: Color::from_rgb(0.871, 0.929, 0.996),
    bg_selected_hover: Color::from_rgb(0.816, 0.898, 0.992),
    border_subtle: Color::from_rgb(0.824, 0.851, 0.882),
    border_hover: Color::from_rgb(0.678, 0.722, 0.769),
    border_accent: Color::from_rgb(0.035, 0.412, 0.855),
    text_primary: Color::from_rgb(0.122, 0.137, 0.157),
    text_secondary: Color::from_rgb(0.259, 0.290, 0.325),
    text_muted: Color::from_rgb(0.396, 0.427, 0.463),
    text_disabled: Color::from_rgb(0.549, 0.584, 0.624),
    color_open: Color::from_rgb(0.102, 0.498, 0.216),
    color_merged: Color::from_rgb(0.510, 0.314, 0.875),
    color_closed: Color::from_rgb(0.812, 0.133, 0.180),
    color_draft: Color::from_rgb(0.431, 0.467, 0.506),
    color_warn: Color::from_rgb(0.604, 0.404, 0.000),
    color_accent: Color::from_rgb(0.035, 0.412, 0.855),
    diff_add_text: Color::from_rgb(0.067, 0.388, 0.161),
    diff_del_text: Color::from_rgb(0.706, 0.114, 0.157),
};

pub fn set_active_theme(preset: ThemePreset) {
    ACTIVE_THEME.store(preset.to_u8(), Ordering::Relaxed);
}

pub fn active_theme() -> ThemePreset {
    ThemePreset::from_u8(ACTIVE_THEME.load(Ordering::Relaxed))
}

pub fn palette_for(preset: ThemePreset) -> UiPalette {
    match preset {
        ThemePreset::Midnight => MIDNIGHT,
        ThemePreset::TokyoNight => TOKYO_NIGHT,
        ThemePreset::CatppuccinMocha => CATPPUCCIN_MOCHA,
        ThemePreset::Nord => NORD,
        ThemePreset::GruvboxDark => GRUVBOX_DARK,
        ThemePreset::GitHubLight => GITHUB_LIGHT,
    }
}

pub fn palette() -> UiPalette {
    palette_for(active_theme())
}

pub fn app_theme() -> Theme {
    let preset = active_theme();
    let p = palette_for(preset);
    Theme::custom(
        format!("Wavr {}", preset.label()),
        Palette {
            background: p.bg_app,
            text: p.text_primary,
            primary: p.color_accent,
            success: p.color_open,
            warning: p.color_warn,
            danger: p.color_closed,
        },
    )
}

/// Padding inside scrollables (small bottom breathing room; right spacing is handled by embedded scrollbar).
pub fn scroll_padding() -> Padding {
    Padding {
        top: 0.0,
        right: 4.0,
        bottom: 10.0,
        left: 0.0,
    }
}

pub fn thin_scrollbar() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(6.0)
            .scroller_width(6.0)
            .spacing(6.0),
    )
}

pub fn markdown_settings() -> markdown::Settings {
    let p = palette();
    let mut style = markdown::Style::from_palette(app_theme().palette());
    style.inline_code_highlight = markdown::Highlight {
        background: Background::Color(p.bg_elevated),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 4.0.into(),
        },
    };
    style.inline_code_padding = Padding::from([1, 4]);
    style.inline_code_color = p.text_primary;
    style.inline_code_font = Font::MONOSPACE;
    style.code_block_font = Font::MONOSPACE;
    style.link_color = p.color_accent;

    markdown::Settings {
        text_size: 13.5.into(),
        h1_size: 19.0.into(),
        h2_size: 16.5.into(),
        h3_size: 14.5.into(),
        h4_size: 13.5.into(),
        h5_size: 13.0.into(),
        h6_size: 12.5.into(),
        code_size: 12.0.into(),
        spacing: 10.0.into(),
        style,
    }
}

pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some(Color::from_rgb8(r, g, b))
}

/// Ensures label/badge colors maintain readable contrast on either dark or light backgrounds.
pub fn ensure_readable(color: Color, is_light: bool) -> Color {
    let lum = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    if is_light {
        const TARGET_R: f32 = 0.10;
        const TARGET_G: f32 = 0.12;
        const TARGET_B: f32 = 0.16;
        const TARGET_LUM: f32 = 0.2126 * TARGET_R + 0.7152 * TARGET_G + 0.0722 * TARGET_B;
        let max_lum = 0.44;
        if lum <= max_lum {
            return color;
        }
        let blend = ((lum - max_lum) / (lum - TARGET_LUM)).clamp(0.0, 0.85);
        Color::from_rgb(
            color.r + (TARGET_R - color.r) * blend,
            color.g + (TARGET_G - color.g) * blend,
            color.b + (TARGET_B - color.b) * blend,
        )
    } else {
        const TARGET_R: f32 = 0.92;
        const TARGET_G: f32 = 0.94;
        const TARGET_B: f32 = 0.98;
        const TARGET_LUM: f32 = 0.2126 * TARGET_R + 0.7152 * TARGET_G + 0.0722 * TARGET_B;
        let min_lum = 0.46;
        if lum >= min_lum {
            return color;
        }
        let blend = ((min_lum - lum) / (TARGET_LUM - lum)).clamp(0.0, 0.85);
        Color::from_rgb(
            color.r + (TARGET_R - color.r) * blend,
            color.g + (TARGET_G - color.g) * blend,
            color.b + (TARGET_B - color.b) * blend,
        )
    }
}

pub fn top_bar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border::default(),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border::default(),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn workspace_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_app)),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn card_style(is_opened: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let p = palette();
        container::Style {
            background: Some(Background::Color(if is_opened {
                p.bg_selected
            } else {
                p.bg_card
            })),
            border: Border {
                color: if is_opened {
                    p.border_accent
                } else {
                    p.border_subtle
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            text_color: Some(p.text_primary),
            ..Default::default()
        }
    }
}

pub fn pr_card_button_style(
    is_opened: bool,
    is_highlighted: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if is_opened {
            if hovered {
                p.bg_selected_hover
            } else {
                p.bg_selected
            }
        } else if matches!(status, button::Status::Pressed) {
            p.bg_selected
        } else if hovered || is_highlighted {
            p.bg_elevated
        } else {
            p.bg_card
        };

        let border_color = if is_opened {
            p.border_accent
        } else if is_highlighted {
            Color {
                a: 0.75,
                ..p.border_accent
            }
        } else if hovered {
            p.border_hover
        } else {
            p.border_subtle
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: if is_opened { 1.5 } else { 1.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn detail_panel_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn section_card_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_card)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn pill_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let p = palette();
        let readable = ensure_readable(accent, p.is_light);
        let bg_alpha = if p.is_light { 0.12 } else { 0.15 };
        container::Style {
            background: Some(Background::Color(Color {
                a: bg_alpha,
                ..readable
            })),
            border: Border {
                color: Color {
                    a: 0.42,
                    ..readable
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            text_color: Some(readable),
            ..Default::default()
        }
    }
}

pub fn banner_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let p = palette();
        container::Style {
            background: Some(Background::Color(Color {
                a: if p.is_light { 0.10 } else { 0.13 },
                ..accent
            })),
            border: Border {
                color: Color { a: 0.48, ..accent },
                width: 1.0,
                radius: 7.0.into(),
            },
            text_color: Some(p.text_primary),
            ..Default::default()
        }
    }
}

pub fn rule_style(_theme: &Theme) -> rule::Style {
    let p = palette();
    rule::Style {
        color: p.border_subtle,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let p = palette();
    let (bg, border_color) = match status {
        text_input::Status::Active => (p.bg_input, p.border_subtle),
        text_input::Status::Hovered => (p.bg_input, p.border_hover),
        text_input::Status::Focused { .. } => (p.bg_input, p.border_accent),
        text_input::Status::Disabled => (p.bg_surface, p.border_subtle),
    };

    text_input::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_disabled,
        value: p.text_primary,
        selection: Color {
            a: 0.30,
            ..p.color_accent
        },
    }
}

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let p = palette();
    let (bg, border_color) = match status {
        pick_list::Status::Active => (p.bg_input, p.border_subtle),
        pick_list::Status::Hovered => (p.bg_elevated, p.border_hover),
        pick_list::Status::Opened { .. } => (p.bg_elevated, p.border_accent),
    };

    pick_list::Style {
        text_color: p.text_primary,
        placeholder_color: p.text_muted,
        handle_color: p.text_muted,
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
    }
}

pub fn menu_style(_theme: &Theme) -> menu::Style {
    let p = palette();
    menu::Style {
        background: Background::Color(p.bg_card),
        border: Border {
            color: p.border_hover,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: p.text_primary,
        selected_text_color: p.text_primary,
        selected_background: Background::Color(p.bg_selected),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_light { 0.16 } else { 0.45 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let p = palette();
    let scroller_color = match status {
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        }
        | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        } => p.border_hover,
        scrollable::Status::Hovered { .. } => Color {
            a: 0.85,
            ..p.border_subtle
        },
        _ => Color {
            a: 0.55,
            ..p.border_subtle
        },
    };

    let rail = scrollable::Rail {
        background: None,
        border: border::rounded(4),
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: border::rounded(4),
        },
    };

    let auto_scroll = scrollable::AutoScroll {
        background: Background::Color(Color {
            a: 0.9,
            ..p.bg_elevated
        }),
        border: Border {
            color: p.border_hover,
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: Vector::ZERO,
            blur_radius: 4.0,
        },
        icon: p.text_primary,
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll,
    }
}

pub fn repo_tab_button_style(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        let bg = if selected {
            p.bg_selected
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            p.bg_elevated
        } else {
            Color::TRANSPARENT
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if selected {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                color: if selected {
                    p.border_accent
                } else {
                    Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn open_button_style(is_opened: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        let base = if is_opened {
            p.color_open
        } else {
            p.color_accent
        };
        if matches!(status, button::Status::Disabled) {
            return button::Style {
                background: Some(Background::Color(Color { a: 0.08, ..base })),
                text_color: p.text_disabled,
                border: Border {
                    color: p.border_subtle,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            };
        }

        let alpha = match status {
            button::Status::Hovered => 0.30,
            button::Status::Pressed => 0.42,
            _ => 0.18,
        };
        button::Style {
            background: Some(Background::Color(Color { a: alpha, ..base })),
            text_color: if p.is_light {
                ensure_readable(base, true)
            } else {
                p.text_primary
            },
            border: Border {
                color: base,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn tab_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        let bg = if active {
            p.bg_selected
        } else if matches!(status, button::Status::Hovered) {
            p.bg_elevated
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.text_primary } else { p.text_muted },
            border: Border {
                color: if active {
                    p.border_accent
                } else {
                    p.border_subtle
                },
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    if matches!(status, button::Status::Disabled) {
        return button::Style {
            background: Some(Background::Color(p.bg_surface)),
            text_color: p.text_disabled,
            border: Border {
                color: p.border_subtle,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        };
    }

    let (bg, border_color) = match status {
        button::Status::Hovered => (p.bg_elevated, p.border_hover),
        button::Status::Pressed => (p.bg_selected, p.border_accent),
        _ => (p.bg_card, p.border_subtle),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: p.text_primary,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn ghost_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let (bg, text_color) = match status {
        button::Status::Hovered => (p.bg_elevated, p.text_primary),
        button::Status::Pressed => (p.bg_selected, p.text_primary),
        button::Status::Disabled => (Color::TRANSPARENT, p.text_disabled),
        button::Status::Active => (Color::TRANSPARENT, p.text_muted),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn danger_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    accent_button_style(p.color_closed)(theme, status)
}

pub fn accent_button_style(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        if matches!(status, button::Status::Disabled) {
            return button::Style {
                background: Some(Background::Color(Color { a: 0.06, ..accent })),
                text_color: p.text_disabled,
                border: Border {
                    color: p.border_subtle,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            };
        }

        let alpha = match status {
            button::Status::Hovered => 0.28,
            button::Status::Pressed => 0.40,
            _ => 0.14,
        };
        button::Style {
            background: Some(Background::Color(Color { a: alpha, ..accent })),
            text_color: ensure_readable(accent, p.is_light),
            border: Border {
                color: Color { a: 0.58, ..accent },
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn solid_button_style(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        if matches!(status, button::Status::Disabled) {
            return button::Style {
                background: Some(Background::Color(p.bg_elevated)),
                text_color: p.text_disabled,
                border: Border {
                    color: p.border_subtle,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            };
        }

        let factor = match status {
            button::Status::Hovered => 1.12,
            button::Status::Pressed => 0.88,
            _ => 0.90,
        };
        let bg = Color::from_rgb(
            (accent.r * factor).clamp(0.0, 1.0),
            (accent.g * factor).clamp(0.0, 1.0),
            (accent.b * factor).clamp(0.0, 1.0),
        );
        let lum = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
        let text_color = if lum > 0.52 {
            Color::from_rgb(0.05, 0.07, 0.10)
        } else {
            Color::from_rgb(0.98, 0.99, 1.0)
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn action_footer_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_card)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn file_header_button_style(
    is_expanded: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let p = palette();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if is_expanded {
            if hovered {
                p.bg_selected
            } else {
                p.bg_elevated
            }
        } else if hovered {
            p.bg_elevated
        } else {
            p.bg_card
        };
        let border_color = if is_expanded {
            p.border_accent
        } else if hovered {
            p.border_hover
        } else {
            p.border_subtle
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn diff_box_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_input)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 6.0.into(),
        },
        text_color: Some(p.text_secondary),
        ..Default::default()
    }
}

pub fn diff_line_style(kind: DiffLineKind) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let p = palette();
        let bg = match kind {
            DiffLineKind::HunkHeader => Some(Background::Color(Color {
                a: if p.is_light { 0.10 } else { 0.14 },
                ..p.color_accent
            })),
            DiffLineKind::Addition => Some(Background::Color(Color {
                a: if p.is_light { 0.14 } else { 0.13 },
                ..p.color_open
            })),
            DiffLineKind::Deletion => Some(Background::Color(Color {
                a: if p.is_light { 0.12 } else { 0.14 },
                ..p.color_closed
            })),
            DiffLineKind::Meta => Some(Background::Color(Color {
                a: 0.08,
                ..p.text_muted
            })),
            DiffLineKind::Context => None,
        };
        container::Style {
            background: bg,
            ..Default::default()
        }
    }
}

pub fn swatch_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let p = palette();
        container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: p.border_subtle,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_and_light_label_colors_stay_readable() {
        let black = parse_hex_color("000000").unwrap();
        let lifted = ensure_readable(black, false);
        let dark_lum = 0.2126 * lifted.r + 0.7152 * lifted.g + 0.0722 * lifted.b;
        assert!(
            dark_lum >= 0.44,
            "expected readable dark-mode luminance, got {dark_lum}"
        );

        let white = parse_hex_color("ffffff").unwrap();
        let darkened = ensure_readable(white, true);
        let light_lum = 0.2126 * darkened.r + 0.7152 * darkened.g + 0.0722 * darkened.b;
        assert!(
            light_lum <= 0.46,
            "expected readable light-mode luminance, got {light_lum}"
        );
    }
}
