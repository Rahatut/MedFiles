use chrono::{Days, Local};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Bar, BarChart, BarGroup, Padding, Paragraph};

use crate::error::Result;
use crate::model::{AmbulanceStatus, Appointment, Role};
use crate::ui::page::{Context, Page};
use crate::ui::theme::Theme;

/// Headline numbers, the coming week and today's appointments.
#[derive(Default)]
pub struct Dashboard {
    greeting: String,
    cards: Vec<(&'static str, String)>,
    week: Vec<(String, u64)>,
    /// Today's appointments as ("time  patient", doctor).
    today: Vec<(String, String)>,
}

impl Page for Dashboard {
    fn name(&self) -> &'static str {
        "Dashboard"
    }

    fn refresh(&mut self, context: &Context) -> Result<()> {
        let services = context.services;
        let session = context.session;
        let today = Local::now().date_naive();

        let doctors = services.staff.list(Role::Medical)?;
        let mut appointments: Vec<(String, Appointment)> = Vec::new();
        for doctor in &doctors {
            if session.role == Role::Medical && doctor.user_id != session.username {
                continue;
            }
            for a in services.appointments.list(&doctor.user_id)? {
                appointments.push((doctor.display_name(), a));
            }
        }
        appointments.sort_by_key(|(_, a)| (a.day(), a.clock()));

        self.week = (0..7)
            .filter_map(|offset| today.checked_add_days(Days::new(offset)))
            .map(|day| {
                let count = appointments
                    .iter()
                    .filter(|(_, a)| a.day() == Some(day))
                    .count();
                (day.format("%a %d").to_string(), count as u64)
            })
            .collect();
        self.today = appointments
            .iter()
            .filter(|(_, a)| a.day() == Some(today))
            .map(|(doctor, a)| (format!("{}  {}", a.time, a.patient), doctor.clone()))
            .collect();

        let ambulances = services.ambulances.list()?;
        let free = ambulances
            .iter()
            .filter(|a| a.status == AmbulanceStatus::Unbooked)
            .count();
        let fleet = format!("{free} / {}", ambulances.len());
        let today_count = self.today.len().to_string();

        self.cards = match session.role {
            Role::Admin => vec![
                ("Doctors", doctors.len().to_string()),
                (
                    "Support",
                    services.staff.list(Role::Support)?.len().to_string(),
                ),
                ("Free ambul.", fleet),
                ("Today", today_count),
            ],
            Role::Medical => {
                let patients = services.patients.list(&session.username)?;
                let upcoming = appointments
                    .iter()
                    .filter(|(_, a)| a.day().is_some_and(|d| d >= today))
                    .count();
                vec![
                    ("My patients", patients.len().to_string()),
                    ("Today", today_count),
                    ("Upcoming", upcoming.to_string()),
                ]
            }
            Role::Support => {
                let date = today.format("%Y/%m/%d").to_string();
                let bills = services.billing.history()?;
                let todays: Vec<_> = bills.iter().filter(|b| b.date == date).collect();
                vec![
                    ("Today", today_count),
                    ("Free ambul.", fleet),
                    ("Bills today", todays.len().to_string()),
                    (
                        "Billed (tk)",
                        todays.iter().map(|b| b.total).sum::<u64>().to_string(),
                    ),
                ]
            }
        };
        self.greeting = format!(
            "Welcome, {}  ·  {}",
            session.username,
            today.format("%A, %d %B %Y")
        );
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, focused: bool) {
        let [top, _, cards, _, lower] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(theme.pad_y),
            Constraint::Length(4 + 2 * theme.pad_y),
            Constraint::Length(theme.pad_y),
            Constraint::Min(5),
        ])
        .areas(area);
        frame.render_widget(
            Paragraph::new(self.greeting.as_str()).style(theme.accent()),
            top,
        );

        let slots = Layout::horizontal(vec![Constraint::Fill(1); self.cards.len()])
            .spacing(theme.gap)
            .split(cards);
        for ((label, value), slot) in self.cards.iter().zip(slots.iter()) {
            let text = vec![
                Line::styled(value.as_str(), theme.accent()),
                Line::styled(*label, theme.muted()),
            ];
            frame.render_widget(
                Paragraph::new(text).alignment(Alignment::Center).block(
                    theme
                        .block("", focused)
                        .padding(Padding::vertical(theme.pad_y)),
                ),
                *slot,
            );
        }

        let [chart, list] =
            Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)])
                .spacing(theme.gap)
                .areas(lower);
        let block = theme.block("Appointments, next 7 days", false);
        let inner = block.inner(chart);
        let bars: Vec<Bar> = self
            .week
            .iter()
            .map(|(label, count)| {
                Bar::default()
                    .value(*count)
                    .label(Line::from(label.clone()))
                    .style(Style::new().fg(theme.accent))
                    .value_style(Style::new().fg(theme.on_accent).bg(theme.accent))
            })
            .collect();
        let width = (inner.width.saturating_sub(6) / 7).clamp(2, 9);
        let highest = self.week.iter().map(|w| w.1).max().unwrap_or(0).max(4);
        frame.render_widget(
            BarChart::default()
                .block(block)
                .data(BarGroup::default().bars(&bars))
                .bar_width(width)
                .bar_gap(1)
                .max(highest),
            chart,
        );

        let block = theme.block("Today", false);
        let inner = block.inner(list);
        // Put the doctor on a second line rather than cutting the name off.
        let stacked = self.today.iter().any(|(entry, doctor)| {
            Line::from(format!("{entry}  ·  {doctor}")).width() > usize::from(inner.width)
        });
        let rows = if stacked { 2 } else { 1 };
        let spaced = theme.pad_y > 0 && self.today.len() * (rows + 1) <= usize::from(inner.height);
        let mut lines: Vec<Line> = Vec::new();
        for (entry, doctor) in &self.today {
            if stacked {
                lines.push(Line::from(entry.as_str()));
                lines.push(Line::styled(format!("       {doctor}"), theme.muted()));
            } else {
                lines.push(Line::from(format!("{entry}  ·  {doctor}")));
            }
            if spaced {
                lines.push(Line::default());
            }
        }
        if lines.is_empty() {
            lines.push(Line::styled("Nothing booked today.", theme.muted()));
        }
        frame.render_widget(Paragraph::new(lines).block(block), list);
    }

    fn hints(&self) -> &'static str {
        "↑↓ choose a page · Enter open it"
    }
}
