use iced::widget::{button, container};
use iced::{Border, Color, Theme};

/// Adaptive Modern NeXTSTEP palette supporting both OS Light and Dark appearances.
pub struct NextPalette {
    pub surface: Color,
    pub surface_light: Color,
    pub surface_hover: Color,
    pub well: Color,
    pub panel: Color,
    pub border: Color,
    pub ink: Color,
    pub ink_muted: Color,
    pub selection_bg: Color,
    pub selection_fg: Color,
    pub accent_slate: Color,
}

impl NextPalette {
    pub fn light() -> Self {
        Self {
            surface: Color::from_rgb(0.69, 0.69, 0.69),       // #B0B0B0
            surface_light: Color::from_rgb(0.80, 0.80, 0.80), // #CCCCCC
            surface_hover: Color::WHITE,
            well: Color::from_rgb(0.95, 0.95, 0.95),          // #F2F2F2
            panel: Color::WHITE,
            border: Color::from_rgb(0.33, 0.33, 0.33),        // #555555
            ink: Color::from_rgb(0.08, 0.08, 0.08),
            ink_muted: Color::from_rgb(0.35, 0.35, 0.35),
            selection_bg: Color::from_rgb(0.08, 0.08, 0.08),
            selection_fg: Color::WHITE,
            accent_slate: Color::from_rgb(0.22, 0.31, 0.45),
        }
    }

    pub fn dark() -> Self {
        Self {
            surface: Color::from_rgb(0.15, 0.15, 0.16),       // #262629
            surface_light: Color::from_rgb(0.21, 0.21, 0.22), // #363638
            surface_hover: Color::from_rgb(0.28, 0.28, 0.30),
            well: Color::from_rgb(0.12, 0.12, 0.13),          // #1E1E21
            panel: Color::from_rgb(0.10, 0.10, 0.11),         // #1A1A1C
            border: Color::from_rgb(0.34, 0.34, 0.36),        // #57575C
            ink: Color::from_rgb(0.92, 0.92, 0.92),
            ink_muted: Color::from_rgb(0.62, 0.62, 0.65),
            selection_bg: Color::from_rgb(0.86, 0.86, 0.88),
            selection_fg: Color::from_rgb(0.08, 0.08, 0.08),
            accent_slate: Color::from_rgb(0.36, 0.50, 0.70),
        }
    }

    pub fn for_theme(theme: &Theme) -> Self {
        if theme.extended_palette().is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn window_surface(theme: &Theme) -> container::Style {
    let p = NextPalette::for_theme(theme);
    container::Style {
        background: Some(p.surface.into()),
        text_color: Some(p.ink),
        ..Default::default()
    }
}

pub fn chiseled_bar(theme: &Theme) -> container::Style {
    let p = NextPalette::for_theme(theme);
    container::Style {
        background: Some(p.surface_light.into()),
        text_color: Some(p.ink),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn recessed_well(theme: &Theme) -> container::Style {
    let p = NextPalette::for_theme(theme);
    container::Style {
        background: Some(p.well.into()),
        text_color: Some(p.ink),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn column_panel(theme: &Theme) -> container::Style {
    let p = NextPalette::for_theme(theme);
    container::Style {
        background: Some(p.panel.into()),
        text_color: Some(p.ink),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn next_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = NextPalette::for_theme(theme);
    let background = match status {
        button::Status::Active => p.surface_light,
        button::Status::Hovered => p.surface_hover,
        button::Status::Pressed => p.surface,
        button::Status::Disabled => p.surface,
    };
    button::Style {
        background: Some(background.into()),
        text_color: p.ink,
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn active_tab_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = NextPalette::for_theme(theme);
    let background = match status {
        button::Status::Hovered => p.accent_slate,
        _ => p.selection_bg,
    };
    let text_color = match status {
        button::Status::Hovered => Color::WHITE,
        _ => p.selection_fg,
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: Border {
            color: p.selection_bg,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn list_row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = NextPalette::for_theme(theme);
        let (bg, fg) = if selected {
            (p.selection_bg, p.selection_fg)
        } else {
            match status {
                button::Status::Hovered => (p.surface_light, p.ink),
                _ => (Color::TRANSPARENT, p.ink),
            }
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border::default(),
            ..Default::default()
        }
    }
}
