//! A reusable keyboard and mouse driven form.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme::Theme;

const AREA_ROWS: u16 = 2;

enum Kind {
    Text,
    Digits,
    Password,
    /// A longer text shown over two rows.
    Area,
    Choice(Vec<String>),
    Toggle,
}

pub struct Field {
    label: String,
    kind: Kind,
    value: String,
    cursor: usize,
    /// Selected option for a choice, 1 for a ticked toggle.
    selected: usize,
    max: usize,
}

impl Field {
    fn new(label: impl Into<String>, kind: Kind) -> Self {
        Field {
            label: label.into(),
            kind,
            value: String::new(),
            cursor: 0,
            selected: 0,
            max: 64,
        }
    }

    pub fn text(label: impl Into<String>) -> Self {
        Self::new(label, Kind::Text)
    }

    pub fn digits(label: impl Into<String>) -> Self {
        Self {
            max: 4,
            ..Self::new(label, Kind::Digits)
        }
    }

    pub fn password(label: impl Into<String>) -> Self {
        Self::new(label, Kind::Password)
    }

    pub fn area(label: impl Into<String>) -> Self {
        Self {
            max: 1000,
            ..Self::new(label, Kind::Area)
        }
    }

    pub fn choice(label: impl Into<String>, options: Vec<String>) -> Self {
        Self::new(label, Kind::Choice(options))
    }

    pub fn toggle(label: impl Into<String>) -> Self {
        Self::new(label, Kind::Toggle)
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    pub fn with(mut self, value: &str) -> Self {
        match &self.kind {
            Kind::Choice(options) => {
                self.selected = options
                    .iter()
                    .position(|o| o.eq_ignore_ascii_case(value))
                    .unwrap_or(0);
            }
            _ => {
                self.value = value.to_string();
                self.cursor = self.value.chars().count();
            }
        }
        self
    }

    fn height(&self) -> u16 {
        match self.kind {
            Kind::Area => AREA_ROWS,
            _ => 1,
        }
    }

    fn is_typed(&self) -> bool {
        matches!(
            self.kind,
            Kind::Text | Kind::Digits | Kind::Password | Kind::Area
        )
    }

    fn byte_at(&self, chars: usize) -> usize {
        self.value
            .char_indices()
            .nth(chars)
            .map_or(self.value.len(), |(i, _)| i)
    }

    fn edit(&mut self, key: KeyEvent) {
        let length = self.value.chars().count();
        match key.code {
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.value.clear();
                self.cursor = 0;
            }
            KeyCode::Char(c) => {
                let digits_only = matches!(self.kind, Kind::Digits);
                if length < self.max && !c.is_control() && (!digits_only || c.is_ascii_digit()) {
                    self.value.insert(self.byte_at(self.cursor), c);
                    self.cursor += 1;
                }
            }
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.value.remove(self.byte_at(self.cursor));
            }
            KeyCode::Delete if self.cursor < length => {
                self.value.remove(self.byte_at(self.cursor));
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(length),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = length,
            _ => {}
        }
    }
}

pub enum FormEvent {
    None,
    Submit,
    Cancel,
}

pub struct Form {
    pub title: String,
    fields: Vec<Field>,
    /// `fields.len()` is the submit button and one past that is cancel.
    focus: usize,
    submit_label: String,
    pub error: Option<String>,
    hits: Vec<(Rect, usize)>,
    scroll: usize,
}

impl Form {
    pub fn new(title: impl Into<String>, submit: impl Into<String>, fields: Vec<Field>) -> Self {
        Form {
            title: title.into(),
            fields,
            focus: 0,
            submit_label: submit.into(),
            error: None,
            hits: Vec::new(),
            scroll: 0,
        }
    }

    pub fn value(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", |f| f.value.as_str())
    }

    pub fn number(&self, index: usize) -> u32 {
        self.value(index).parse().unwrap_or(0)
    }

    pub fn checked(&self, index: usize) -> bool {
        self.fields.get(index).is_some_and(|f| f.selected == 1)
    }

    pub fn selected(&self, index: usize) -> usize {
        self.fields.get(index).map_or(0, |f| f.selected)
    }

    pub fn choice(&self, index: usize) -> &str {
        match self.fields.get(index) {
            Some(Field {
                kind: Kind::Choice(options),
                selected,
                ..
            }) => options.get(*selected).map_or("", String::as_str),
            _ => "",
        }
    }

    pub fn focus_on(&mut self, index: usize) {
        self.focus = index.min(self.fields.len() + 1);
    }

    /// Blank rows after a field when there is room. Tick boxes stay together.
    fn gap_after(&self, index: usize) -> u16 {
        let toggle = |i: usize| {
            self.fields
                .get(i)
                .is_some_and(|f| matches!(f.kind, Kind::Toggle))
        };
        let last = index + 1 >= self.fields.len();
        u16::from(!last && !(toggle(index) && toggle(index + 1)))
    }

    /// Rows for the fields, the error line and the buttons.
    fn compact_height(&self) -> u16 {
        self.fields.iter().map(Field::height).sum::<u16>() + 3
    }

    fn spaced_height(&self) -> u16 {
        let gaps: u16 = (0..self.fields.len()).map(|i| self.gap_after(i)).sum();
        self.compact_height() + gaps + 1
    }

    /// Rows the form will use if `available` rows are free.
    pub fn height_within(&self, available: u16) -> u16 {
        if self.spaced_height() <= available {
            self.spaced_height()
        } else {
            self.compact_height()
        }
    }

    fn step(&mut self, forward: bool) {
        let count = self.fields.len() + 2;
        self.focus = (self.focus + if forward { 1 } else { count - 1 }) % count;
    }

    /// Acts on the focused item as a space bar or click would.
    fn flip(&mut self, forward: bool) {
        if let Some(field) = self.fields.get_mut(self.focus) {
            match &field.kind {
                Kind::Toggle => field.selected ^= 1,
                Kind::Choice(options) if !options.is_empty() => {
                    let n = options.len();
                    field.selected = (field.selected + if forward { 1 } else { n - 1 }) % n;
                }
                _ => {}
            }
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> FormEvent {
        let buttons = self.fields.len();
        let typed = self.fields.get(self.focus).is_some_and(Field::is_typed);
        match key.code {
            KeyCode::Esc => return FormEvent::Cancel,
            KeyCode::Tab | KeyCode::Down => self.step(true),
            KeyCode::BackTab | KeyCode::Up => self.step(false),
            KeyCode::Enter => {
                if self.focus == buttons + 1 {
                    return FormEvent::Cancel;
                }
                if self.focus + 1 >= buttons {
                    return FormEvent::Submit;
                }
                self.step(true);
            }
            KeyCode::Left | KeyCode::Right if self.focus >= buttons => {
                self.focus = buttons + usize::from(key.code == KeyCode::Right);
            }
            KeyCode::Left if !typed => self.flip(false),
            KeyCode::Right | KeyCode::Char(' ') if !typed => self.flip(true),
            _ => {
                if let Some(field) = self.fields.get_mut(self.focus)
                    && typed
                {
                    field.edit(key);
                    self.error = None;
                }
            }
        }
        FormEvent::None
    }

    pub fn click(&mut self, position: Position) -> FormEvent {
        let hit = self.hits.iter().find(|(area, _)| area.contains(position));
        let Some(&(_, index)) = hit else {
            return FormEvent::None;
        };
        self.focus = index;
        if index == self.fields.len() {
            return FormEvent::Submit;
        }
        if index == self.fields.len() + 1 {
            return FormEvent::Cancel;
        }
        self.flip(true);
        FormEvent::None
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, active: bool) {
        self.hits.clear();
        if area.height < 3 || area.width < 20 {
            return;
        }
        let label_width = self
            .fields
            .iter()
            .filter(|f| !matches!(f.kind, Kind::Toggle))
            .map(|f| f.label.chars().count())
            .max()
            .unwrap_or(0) as u16
            + 2;

        // Scroll so that the focused field stays in view.
        let spaced = self.spaced_height() <= area.height;
        let room = area.height - 2;
        let focus = self.focus.min(self.fields.len().saturating_sub(1));
        self.scroll = self.scroll.min(focus);
        while self.fields[self.scroll..=focus]
            .iter()
            .map(Field::height)
            .sum::<u16>()
            > room
            && self.scroll < focus
        {
            self.scroll += 1;
        }

        let mut y = area.y;
        for (index, field) in self.fields.iter().enumerate().skip(self.scroll) {
            let height = field.height();
            if y + height > area.y + area.height - 2 {
                break;
            }
            let focused = active && index == self.focus;
            let row = Rect {
                x: area.x,
                y,
                width: area.width,
                height,
            };
            self.hits.push((row, index));
            y += height + if spaced { self.gap_after(index) } else { 0 };

            if let Kind::Toggle = field.kind {
                let mark = if field.selected == 1 { "[x]" } else { "[ ]" };
                let style = if focused {
                    theme.highlight()
                } else {
                    theme.base()
                };
                frame.render_widget(
                    Paragraph::new(format!(" {mark} {} ", field.label)).style(style),
                    row,
                );
                continue;
            }

            let label_style = if focused {
                theme.accent()
            } else {
                theme.muted()
            };
            frame.render_widget(
                Paragraph::new(field.label.as_str()).style(label_style),
                Rect {
                    width: label_width.min(row.width),
                    height: 1,
                    ..row
                },
            );
            let input = Rect {
                x: row.x + label_width,
                width: row.width.saturating_sub(label_width),
                ..row
            };
            if input.width < 6 {
                continue;
            }
            let style = Style::new().fg(theme.text).bg(theme.panel);
            // No underline colour: some terminals misread that escape code.
            let underline = Style::new().add_modifier(Modifier::UNDERLINED);

            if let Kind::Choice(options) = &field.kind {
                let current = options.get(field.selected).map_or("(none)", String::as_str);
                let line = Line::from(vec![
                    Span::styled(" ◀ ", theme.accent()),
                    Span::raw(current),
                    Span::styled(" ▶ ", theme.accent()),
                ]);
                frame.render_widget(Paragraph::new(line).style(style), input);
                continue;
            }

            let shown: Vec<char> = match field.kind {
                Kind::Password => vec!['•'; field.value.chars().count()],
                _ => field.value.chars().collect(),
            };
            let text_area = Rect {
                x: input.x + 1,
                width: input.width - 2,
                ..input
            };
            let width = usize::from(text_area.width) - 1;
            let capacity = width * usize::from(height);
            // Only the field being edited scrolls to its cursor.
            let start = if focused {
                (field.cursor + 1).saturating_sub(capacity)
            } else {
                0
            };
            let lines: Vec<Line> = (0..usize::from(height))
                .map(|row| {
                    Line::from(
                        shown
                            .iter()
                            .skip(start + row * width)
                            .take(width)
                            .collect::<String>(),
                    )
                })
                .collect();
            frame.buffer_mut().set_style(input, style);
            frame.render_widget(Paragraph::new(lines).style(style), text_area);
            // A rule under each box keeps neighbouring fields apart.
            let last = Rect {
                y: input.y + height - 1,
                height: 1,
                ..input
            };
            frame.buffer_mut().set_style(last, underline);
            if focused {
                let offset = field.cursor - start;
                let column = (offset % width) as u16;
                let line = ((offset / width) as u16).min(height - 1);
                frame.set_cursor_position((text_area.x + column, input.y + line));
            }
        }

        let buttons_y = (y + 1 + u16::from(spaced)).min(area.y + area.height - 1);
        let mut x = area.x;
        for (offset, label) in [self.submit_label.as_str(), "Cancel"].iter().enumerate() {
            let index = self.fields.len() + offset;
            let text = format!("  {label}  ");
            let width = (text.chars().count() as u16).min((area.x + area.width).saturating_sub(x));
            let button = Rect {
                x,
                y: buttons_y,
                width,
                height: 1,
            };
            let style = if active && index == self.focus {
                theme.highlight()
            } else {
                Style::new().fg(theme.text).bg(theme.panel)
            };
            frame.render_widget(Paragraph::new(text).style(style), button);
            self.hits.push((button, index));
            x += width + 2;
        }
        if let Some(error) = &self.error {
            let line = Rect {
                x: area.x,
                y: buttons_y - 1,
                width: area.width,
                height: 1,
            };
            frame.render_widget(
                Paragraph::new(error.as_str()).style(Style::new().fg(theme.error)),
                line,
            );
        }
    }
}
