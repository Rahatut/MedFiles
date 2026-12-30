use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Padding};

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub background: Color,
    pub panel: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub error: Color,
    pub success: Color,
    /// Space inside borders and between panels. Set from the window size.
    pub pad_x: u16,
    pub pad_y: u16,
    pub gap: u16,
}

impl Theme {
    pub fn dark() -> Self {
        Theme {
            dark: true,
            background: Color::Rgb(15, 23, 32),
            panel: Color::Rgb(30, 42, 56),
            text: Color::Rgb(226, 232, 240),
            muted: Color::Rgb(128, 144, 164),
            accent: Color::Rgb(45, 212, 191),
            on_accent: Color::Rgb(8, 24, 28),
            error: Color::Rgb(248, 113, 113),
            success: Color::Rgb(134, 239, 172),
            pad_x: 1,
            pad_y: 0,
            gap: 0,
        }
    }

    pub fn light() -> Self {
        Theme {
            dark: false,
            background: Color::Rgb(248, 250, 252),
            panel: Color::Rgb(226, 232, 240),
            text: Color::Rgb(15, 23, 42),
            muted: Color::Rgb(90, 105, 125),
            accent: Color::Rgb(13, 116, 110),
            on_accent: Color::Rgb(255, 255, 255),
            error: Color::Rgb(185, 28, 28),
            success: Color::Rgb(21, 128, 61),
            pad_x: 1,
            pad_y: 0,
            gap: 0,
        }
    }

    /// Larger windows get more breathing room; small ones keep every row.
    pub fn fit_to(mut self, width: u16, height: u16) -> Self {
        self.pad_x = if width >= 100 { 2 } else { 1 };
        self.pad_y = u16::from(height >= 24);
        self.gap = u16::from(width >= 90);
        self
    }

    /// Columns and rows that a [`Theme::block`] takes up around its content.
    pub fn frame_size(&self) -> (u16, u16) {
        (2 + 2 * self.pad_x, 2 + 2 * self.pad_y)
    }

    pub fn base(&self) -> Style {
        Style::new().fg(self.text).bg(self.background)
    }

    pub fn muted(&self) -> Style {
        Style::new().fg(self.muted)
    }

    pub fn accent(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }

    pub fn highlight(&self) -> Style {
        Style::new()
            .fg(self.on_accent)
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn block<'a>(&self, title: impl Into<String>, focused: bool) -> Block<'a> {
        let border = if focused { self.accent } else { self.muted };
        let title = title.into();
        let title = if title.is_empty() {
            title
        } else {
            format!(" {title} ")
        };
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(border))
            .title(title)
            .title_style(self.accent())
            .style(self.base())
            .padding(Padding::new(self.pad_x, self.pad_x, self.pad_y, self.pad_y))
    }
}
