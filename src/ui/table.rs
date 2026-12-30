//! A searchable list with a row of action buttons.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Row, Table, TableState};

use crate::error::Result;

use super::form::Form;
use super::page::{Context, Notice, Outcome, Page};
use super::theme::Theme;

/// Supplies a [`TablePage`] with its data and actions.
pub trait TableSource {
    fn name(&self) -> &'static str;
    /// Column titles with their relative widths.
    fn columns(&self) -> &'static [(&'static str, u16)];
    /// Keys and labels of the buttons above the table.
    fn actions(&self) -> &'static [(char, &'static str)];
    fn empty_message(&self) -> &'static str;
    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>>;
    /// `key` is an action key, or `'\n'` when a row is opened with Enter.
    /// `selected` indexes the rows last returned by [`TableSource::rows`].
    fn act(&mut self, key: char, selected: Option<usize>, context: &Context) -> Result<Outcome>;

    fn submit(&mut self, _id: &str, _form: Option<&Form>, _context: &Context) -> Result<Notice> {
        Ok(Notice::success("Done."))
    }
}

/// Fits columns into `available` cells. Spare room is shared by weight. When
/// room is short the widest column gives way first, so that short values such
/// as times and phone numbers stay whole.
fn column_widths(content: &[u16], weights: &[u16], available: u16) -> Vec<u16> {
    let mut widths = content.to_vec();
    let mut total: u32 = widths.iter().map(|&w| u32::from(w)).sum();
    while total > u32::from(available) {
        let Some(widest) = widths.iter_mut().max_by_key(|w| **w).filter(|w| **w > 0) else {
            break;
        };
        *widest -= 1;
        total -= 1;
    }
    let spare = u32::from(available).saturating_sub(total);
    let weight_sum: u32 = weights.iter().map(|&w| u32::from(w)).sum::<u32>().max(1);
    for (width, &weight) in widths.iter_mut().zip(weights) {
        *width += (spare * u32::from(weight) / weight_sum) as u16;
    }
    widths
}

pub struct TablePage<S: TableSource> {
    source: S,
    rows: Vec<Vec<String>>,
    state: TableState,
    search: String,
    searching: bool,
    buttons: Vec<(Rect, char)>,
    body: Rect,
    /// Screen rows taken by the header and by each record, for mouse clicks.
    header_height: u16,
    row_height: u16,
}

impl<S: TableSource> TablePage<S> {
    pub fn new(source: S) -> Self {
        TablePage {
            source,
            rows: Vec::new(),
            state: TableState::default(),
            search: String::new(),
            searching: false,
            buttons: Vec::new(),
            body: Rect::default(),
            header_height: 1,
            row_height: 1,
        }
    }

    /// Indices of the rows that match the search.
    fn visible(&self) -> Vec<usize> {
        let needle = self.search.to_lowercase();
        (0..self.rows.len())
            .filter(|&i| {
                needle.is_empty()
                    || self.rows[i]
                        .iter()
                        .any(|cell| cell.to_lowercase().contains(&needle))
            })
            .collect()
    }

    fn selected(&self) -> Option<usize> {
        let visible = self.visible();
        self.state.selected().and_then(|i| visible.get(i).copied())
    }

    fn keep_selection_valid(&mut self) {
        let count = self.visible().len();
        let selected = self.state.selected().unwrap_or(0);
        self.state
            .select((count > 0).then(|| selected.min(count - 1)));
    }

    /// Runs an action. Actions such as sorting change the rows without a dialog.
    fn run(&mut self, key: char, context: &Context) -> Result<Outcome> {
        let outcome = self.source.act(key, self.selected(), context)?;
        if let Outcome::Notify(_) = outcome {
            self.refresh(context)?;
        }
        Ok(outcome)
    }

    fn move_by(&mut self, delta: isize) {
        let count = self.visible().len();
        if count > 0 {
            let now = self.state.selected().unwrap_or(0) as isize;
            let next = now.saturating_add(delta).clamp(0, count as isize - 1);
            self.state.select(Some(next as usize));
        }
    }
}

impl<S: TableSource> Page for TablePage<S> {
    fn name(&self) -> &'static str {
        self.source.name()
    }

    fn refresh(&mut self, context: &Context) -> Result<()> {
        self.rows = self.source.rows(context)?;
        self.keep_selection_valid();
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, focused: bool) {
        let block = theme.block(self.source.name(), focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        // Place the buttons first: a narrow window needs a second row of them.
        self.buttons.clear();
        let (mut x, mut row) = (inner.x, 0);
        let mut labels = Vec::new();
        for &(key, label) in self.source.actions() {
            let text = format!(" {key} {label} ");
            let width = text.chars().count() as u16;
            if x > inner.x && x + width > inner.right() {
                (x, row) = (inner.x, row + 1 + theme.pad_y);
            }
            self.buttons.push((
                Rect {
                    x,
                    y: inner.y + row,
                    width,
                    height: 1,
                },
                key,
            ));
            labels.push(text);
            x += width + theme.pad_x;
        }
        let rows_of_buttons = if labels.is_empty() { 0 } else { row + 1 };
        let below_buttons = if rows_of_buttons == 0 { 0 } else { theme.pad_y };
        let [_, _, search, _, body] = Layout::vertical([
            Constraint::Length(rows_of_buttons),
            Constraint::Length(below_buttons),
            Constraint::Length(1),
            Constraint::Length(theme.pad_y),
            Constraint::Min(1),
        ])
        .areas(inner);
        for ((button, _), text) in self.buttons.iter().zip(labels) {
            frame.render_widget(
                Paragraph::new(text).style(Style::new().fg(theme.text).bg(theme.panel)),
                button.intersection(inner),
            );
        }

        let search_text = if self.searching || !self.search.is_empty() {
            format!("Search: {}", self.search)
        } else {
            format!("{} record(s)  ·  press / to search", self.rows.len())
        };
        let style = if self.searching {
            theme.accent()
        } else {
            theme.muted()
        };
        frame.render_widget(Paragraph::new(search_text.as_str()).style(style), search);
        if self.searching && focused {
            let column = search.x + search_text.chars().count() as u16;
            frame.set_cursor_position((column.min(search.right().saturating_sub(1)), search.y));
        }

        let visible = self.visible();
        self.body = body;
        if visible.is_empty() {
            let message = if self.rows.is_empty() {
                self.source.empty_message()
            } else {
                "Nothing matches the search."
            };
            frame.render_widget(Paragraph::new(message).style(theme.muted()), body);
            return;
        }

        let columns = self.source.columns();
        // Space the records out when they all fit; long lists stay dense.
        let records = visible.len() as u16;
        let spaced = theme.pad_y > 0 && records.saturating_mul(2) < body.height;
        self.header_height = 1 + theme.pad_y;
        self.row_height = 1 + u16::from(spaced);
        // Measured over all rows so that columns do not jump while searching.
        let content: Vec<u16> = columns
            .iter()
            .enumerate()
            .map(|(column, (title, _))| {
                let cells = self.rows.iter().filter_map(|row| row.get(column));
                cells
                    .map(|cell| Line::from(cell.as_str()).width())
                    .fold(title.len(), usize::max)
                    .try_into()
                    .unwrap_or(u16::MAX)
            })
            .collect();
        let gaps = columns.len().saturating_sub(1) as u16;
        let natural = content
            .iter()
            .fold(2 * gaps, |sum, &w| sum.saturating_add(w));
        let column_spacing = if natural <= body.width { 2 } else { 1 };
        let weights: Vec<u16> = columns.iter().map(|c| c.1).collect();
        let available = body.width.saturating_sub(column_spacing * gaps);
        let header = Row::new(columns.iter().map(|c| c.0))
            .style(theme.accent().add_modifier(Modifier::UNDERLINED))
            .bottom_margin(theme.pad_y);
        let rows = visible.iter().map(|&i| {
            Row::new(self.rows[i].iter().map(String::as_str)).bottom_margin(u16::from(spaced))
        });
        let widths = column_widths(&content, &weights, available)
            .into_iter()
            .map(Constraint::Length);
        let table = Table::new(rows, widths)
            .header(header)
            .column_spacing(column_spacing)
            .row_highlight_style(if focused {
                theme.highlight()
            } else {
                Style::new().bg(theme.panel)
            });
        frame.render_stateful_widget(table, body, &mut self.state);
    }

    fn key(&mut self, key: KeyEvent, context: &Context) -> Result<Outcome> {
        if self.searching {
            match key.code {
                KeyCode::Esc => {
                    self.searching = false;
                    self.search.clear();
                }
                KeyCode::Enter => self.searching = false,
                KeyCode::Backspace => {
                    self.search.pop();
                }
                KeyCode::Char(c) => self.search.push(c),
                KeyCode::Up => self.move_by(-1),
                KeyCode::Down => self.move_by(1),
                _ => {}
            }
            self.keep_selection_valid();
            return Ok(Outcome::Handled);
        }

        match key.code {
            KeyCode::Char('/') => self.searching = true,
            KeyCode::Up => self.move_by(-1),
            KeyCode::Down => self.move_by(1),
            KeyCode::PageUp => self.move_by(-10),
            KeyCode::PageDown => self.move_by(10),
            KeyCode::Home => self.move_by(isize::MIN / 2),
            KeyCode::End => self.move_by(isize::MAX / 2),
            KeyCode::Esc if !self.search.is_empty() => {
                self.search.clear();
                self.keep_selection_valid();
            }
            KeyCode::Enter => return self.source.act('\n', self.selected(), context),
            KeyCode::Char(c) if self.source.actions().iter().any(|a| a.0 == c) => {
                return self.run(c, context);
            }
            _ => return Ok(Outcome::Ignored),
        }
        Ok(Outcome::Handled)
    }

    fn click(&mut self, position: Position, context: &Context) -> Result<Outcome> {
        if let Some(&(_, key)) = self.buttons.iter().find(|(r, _)| r.contains(position)) {
            return self.run(key, context);
        }
        // The top of the body is the column header.
        let first = self.body.y + self.header_height;
        if self.body.contains(position) && position.y >= first {
            let index = self.state.offset() + usize::from((position.y - first) / self.row_height);
            if index < self.visible().len() {
                if self.state.selected() == Some(index) {
                    return self.source.act('\n', self.selected(), context);
                }
                self.state.select(Some(index));
                return Ok(Outcome::Handled);
            }
        }
        Ok(Outcome::Ignored)
    }

    fn scroll(&mut self, down: bool) {
        self.move_by(if down { 1 } else { -1 });
    }

    fn submit(&mut self, id: &str, form: Option<&Form>, context: &Context) -> Result<Notice> {
        self.source.submit(id, form, context)
    }

    fn captures_text(&self) -> bool {
        self.searching
    }

    fn hints(&self) -> &'static str {
        "↑↓ select · Enter open · / search · Esc menu"
    }
}

#[cfg(test)]
mod tests {
    use super::column_widths;

    #[test]
    fn narrow_tables_shrink_the_widest_column_first() {
        let content = [10, 5, 11, 30];
        assert_eq!(column_widths(&content, &[1; 4], 40), [10, 5, 11, 14]);
        assert_eq!(column_widths(&content, &[1; 4], 60), [11, 6, 12, 31]);
        assert_eq!(column_widths(&content, &[1; 4], 0), [0; 4]);
    }
}
