//! A page that is a form with a live preview beside it.

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::widgets::{Paragraph, Wrap};

use crate::error::Result;

use super::form::{Form, FormEvent};
use super::page::{Context, Notice, Outcome, Page};
use super::theme::Theme;

pub trait FormSource {
    fn name(&self) -> &'static str;
    fn blank_form(&self) -> Form;
    /// Lines for the preview panel, given what has been typed so far.
    fn summary(&self, form: &Form) -> Vec<String>;
    fn submit(&mut self, form: &Form, context: &Context) -> Result<Notice>;
}

pub struct FormPage<S: FormSource> {
    source: S,
    form: Form,
}

impl<S: FormSource> FormPage<S> {
    pub fn new(source: S) -> Self {
        let form = source.blank_form();
        FormPage { source, form }
    }

    fn handle(&mut self, event: FormEvent, context: &Context) -> Outcome {
        match event {
            FormEvent::None => Outcome::Handled,
            FormEvent::Cancel => {
                self.form = self.source.blank_form();
                Outcome::Ignored // lets the app move back to the menu
            }
            FormEvent::Submit => match self.source.submit(&self.form, context) {
                Ok(notice) => {
                    self.form = self.source.blank_form();
                    Outcome::Notify(notice)
                }
                Err(error) => {
                    self.form.error = Some(error.to_string());
                    Outcome::Handled
                }
            },
        }
    }
}

impl<S: FormSource> Page for FormPage<S> {
    fn name(&self) -> &'static str {
        self.source.name()
    }

    fn refresh(&mut self, _context: &Context) -> Result<()> {
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, focused: bool) {
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)])
                .spacing(theme.gap)
                .areas(area);
        let block = theme.block(self.form.title.clone(), focused);
        let inner = block.inner(left);
        frame.render_widget(block, left);
        self.form.render(frame, inner, theme, focused);

        let lines = self.source.summary(&self.form).join("\n");
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(theme.block("Preview", false)),
            right,
        );
    }

    fn key(&mut self, key: KeyEvent, context: &Context) -> Result<Outcome> {
        let event = self.form.key(key);
        Ok(self.handle(event, context))
    }

    fn click(&mut self, position: Position, context: &Context) -> Result<Outcome> {
        let event = self.form.click(position);
        Ok(self.handle(event, context))
    }

    fn captures_text(&self) -> bool {
        true
    }

    fn is_form(&self) -> bool {
        true
    }

    fn hints(&self) -> &'static str {
        "Tab next · Space tick · Enter confirm · Esc menu"
    }
}
