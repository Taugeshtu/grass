use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};
use crate::core::state::{InvocationStatus, State};

pub struct UiState {
    pub trace_scroll: u16,
    pub auto_scroll: bool,
    pub invocations_scroll: u16,
    pub selected_invocation: usize,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            trace_scroll: 0,
            auto_scroll: true,
            invocations_scroll: 0,
            selected_invocation: 0,
        }
    }
}

impl UiState {
    pub fn scroll_up(&mut self) {
        if self.invocations_scroll > 0 {
            self.invocations_scroll -= 1;
        }
        if self.selected_invocation > 0 {
            self.selected_invocation -= 1;
        }
    }

    pub fn scroll_down(&mut self, max_items: usize) {
        if max_items > 0 && self.selected_invocation + 1 < max_items {
            self.selected_invocation += 1;
            self.invocations_scroll += 1;
        }
    }

    pub fn page_up(&mut self, lines: u16) {
        self.auto_scroll = false;
        self.trace_scroll = self.trace_scroll.saturating_sub(lines);
    }

    pub fn page_down(&mut self, lines: u16) {
        self.trace_scroll = self.trace_scroll.saturating_add(lines);
    }

    pub fn resume_auto_scroll(&mut self) {
        self.auto_scroll = true;
    }
}

pub fn draw(frame: &mut Frame, state: &State, ui_state: &UiState) {
    let area = frame.area();

    // 1. Outer padding: 2 chars left/right, 1 line top/bottom
    let padded_area = Rect {
        x: area.x.saturating_add(2),
        y: area.y.saturating_add(1),
        width: area.width.saturating_sub(4),
        height: area.height.saturating_sub(2),
    };

    if padded_area.width == 0 || padded_area.height == 0 {
        return;
    }

    // 2. Vertical layout: Header (1), LLM Trace (~65%), Invocations (~30%), Helper (1)
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Percentage(60),
            Constraint::Percentage(35),
            Constraint::Length(1),
        ])
        .split(padded_area);

    // 3. Header: @ workspace_path
    let header_text = format!("@ {}", state.workspace.display());
    let header = Paragraph::new(header_text).style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    frame.render_widget(header, chunks[0]);

    // 4. Invocations resolution
    let mut active_invocations: Vec<_> = state
        .invocations
        .values()
        .filter(|inv| inv.status != InvocationStatus::Settled)
        .collect();
    active_invocations.sort_by_key(|inv| inv.id);

    // 5. Trace Panel (selected invocation, fallback to latest LLM)
    let selected_inv = active_invocations
        .get(ui_state.selected_invocation)
        .copied()
        .or_else(|| {
            state
                .invocations
                .values()
                .filter(|inv| inv.shaper.is_some() && inv.target_process != "lookup")
                .max_by_key(|inv| inv.id)
        });

    let selected_trace = selected_inv
        .map(|inv| inv.trace.as_str())
        .unwrap_or("No active process trace.");

    let proc_info = if let Some(inv) = selected_inv {
        let (status_text, _) = match inv.status {
            InvocationStatus::Pending => ("PENDING", Color::Yellow),
            InvocationStatus::Running => ("RUNNING", Color::Green),
            InvocationStatus::Rejected => ("REJECTED", Color::Red),
            InvocationStatus::Failed => ("FAILED", Color::Red),
            InvocationStatus::Settled => ("SETTLED", Color::DarkGray),
            InvocationStatus::Interrupted => ("INTERRUPTED", Color::Red),
        };
        format!(" [#{} {} - {}] ", inv.id, inv.target_process, status_text)
    } else {
        String::new()
    };

    let inner_width = chunks[1].width.saturating_sub(2).max(1) as usize;
    let inner_height = chunks[1].height.saturating_sub(2);
    let mut total_lines: u16 = 0;
    for line in selected_trace.lines() {
        let line_len = line.chars().count().max(1);
        total_lines = total_lines.saturating_add(((line_len + inner_width - 1) / inner_width) as u16);
    }
    if selected_trace.ends_with('\n') {
        total_lines = total_lines.saturating_add(1);
    }
    let max_scroll = total_lines.saturating_sub(inner_height);

    let scroll_pos = if ui_state.auto_scroll {
        max_scroll
    } else {
        ui_state.trace_scroll.min(max_scroll)
    };

    let title = if ui_state.auto_scroll {
        format!(" Thought / Execution Stream{}[FOLLOWING] ", proc_info)
    } else {
        format!(" Thought / Execution Stream{}[PAUSED - End to follow] ", proc_info)
    };

    let trace_panel = Paragraph::new(selected_trace)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(Color::DarkGray)),
        )
        .wrap(Wrap { trim: false })
        .scroll((scroll_pos, 0));
    frame.render_widget(trace_panel, chunks[1]);

    // 6. Bottom Split: Invocations Deck (50%) | Resources Deck (50%)
    let bottom_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(chunks[2]);

    let mut inv_lines = Vec::new();
    if active_invocations.is_empty() {
        inv_lines.push(Line::from(Span::styled(
            "No pending or running invocations.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (i, inv) in active_invocations.iter().enumerate() {
            let is_selected = i == ui_state.selected_invocation;
            let marker = if is_selected { "> " } else { "  " };

            let (status_text, status_color) = match inv.status {
                InvocationStatus::Pending => ("PENDING", Color::Yellow),
                InvocationStatus::Running => ("RUNNING", Color::Green),
                InvocationStatus::Rejected => ("REJECTED", Color::Red),
                InvocationStatus::Failed => ("FAILED", Color::Red),
                InvocationStatus::Settled => ("SETTLED", Color::DarkGray),
                InvocationStatus::Interrupted => ("INTERRUPTED", Color::Red),
            };

            let detail = if let Some(ref d) = inv.directive {
                d.clone()
            } else if let Some(ref args) = inv.input_args {
                args.to_string()
            } else {
                String::new()
            };

            inv_lines.push(Line::from(vec![
                Span::raw(marker),
                Span::styled(format!("#{:<2} ", inv.id), Style::default().fg(Color::Cyan)),
                Span::styled(format!("[{}] ", status_text), Style::default().fg(status_color)),
                Span::styled(
                    format!("{}: ", inv.target_process),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(detail),
            ]));
        }
    }

    let invocations_panel = Paragraph::new(inv_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Invocations Deck ")
                .border_style(Style::default().fg(Color::DarkGray)),
        )
        .scroll((ui_state.invocations_scroll, 0));
    frame.render_widget(invocations_panel, bottom_chunks[0]);

    // 6. Resources Panel
    let mut res_lines = Vec::new();
    if state.referenced_resources.is_empty() {
        res_lines.push(Line::from(Span::styled(
            "No referenced resources in context.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for res in &state.referenced_resources {
            res_lines.push(Line::from(vec![
                Span::styled(format!("[{}] ", res.provenance), Style::default().fg(Color::Blue)),
                Span::styled(res.title.clone(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            ]));
        }
    }

    let resources_panel = Paragraph::new(res_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Resources ({}) ", state.referenced_resources.len()))
                .border_style(Style::default().fg(Color::DarkGray)),
        );
    frame.render_widget(resources_panel, bottom_chunks[1]);

    // 6. Helper bar
    let helper = Paragraph::new(
        "[Enter] Run   [Ctrl+C] Interrupt   [Up/Down] Deck   [PgUp/PgDn] Stream   [End] Follow   [q] Quit",
    )
    .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(helper, chunks[3]);
}
