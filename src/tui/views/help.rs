use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget, Clear};

/// Full-screen help overlay listing all keybindings.
pub struct HelpView;

impl HelpView {
    pub fn new() -> Self {
        Self
    }
}

impl Widget for HelpView {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Clear background
        Clear.render(area, buf);

        let block = Block::default()
            .title(" Help — press ? or Esc to close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(area);
        block.render(area, buf);

        let header = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
        let key_style = Style::default().fg(Color::Yellow);
        let desc_style = Style::default().fg(Color::White);

        let lines = vec![
            Line::from(Span::styled("Global", header)),
            key_line("q / Ctrl+Q", "Quit", key_style, desc_style),
            key_line("1 / 2 / 3 / 4", "Timeline / PianoRoll / Mixer / Instrument", key_style, desc_style),
            key_line("?", "Toggle help overlay", key_style, desc_style),
            key_line("Space", "Play / Pause", key_style, desc_style),
            key_line("Ctrl+S", "Stop (transport)", key_style, desc_style),
            Line::from(""),
            Line::from(Span::styled("Timeline [1]", header)),
            key_line("j / k", "Next / prev track", key_style, desc_style),
            key_line("h / l", "Move cursor left / right", key_style, desc_style),
            key_line("Home", "Jump to start", key_style, desc_style),
            Line::from(""),
            Line::from(Span::styled("Piano Roll [2]", header)),
            key_line("j / k", "Note down / up", key_style, desc_style),
            key_line("h / l", "Move cursor left / right", key_style, desc_style),
            key_line("n / Enter", "Add note at cursor", key_style, desc_style),
            key_line("x / Del", "Delete selected note", key_style, desc_style),
            Line::from(""),
            Line::from(Span::styled("Mixer [3]", header)),
            key_line("h / l", "Prev / next track", key_style, desc_style),
            key_line("j / k", "Volume down / up", key_style, desc_style),
            Line::from(""),
            Line::from(Span::styled("Instrument Panel [4]", header)),
            key_line("j / k", "Select param down / up", key_style, desc_style),
            key_line("h / l", "Decrease / increase value", key_style, desc_style),
            key_line("H / L", "Large decrease / increase (10x)", key_style, desc_style),
            key_line("r", "Reset param to default", key_style, desc_style),
            key_line("p", "Preview sound (play test note)", key_style, desc_style),
            key_line("Tab / Shift+Tab", "Next / prev track", key_style, desc_style),
            key_line("Ctrl+S", "Save preset to file", key_style, desc_style),
        ];

        let paragraph = Paragraph::new(lines);
        paragraph.render(inner, buf);
    }
}

fn key_line<'a>(key: &'a str, desc: &'a str, key_style: Style, desc_style: Style) -> Line<'a> {
    Line::from(vec![
        Span::raw("  "),
        Span::styled(format!("{:<22}", key), key_style),
        Span::styled(desc, desc_style),
    ])
}
