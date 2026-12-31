//! Drawing: the papamū, a grid of hollows in grey lava, the black lava
//! and white coral stones, the cursor and the hollows lit for a choice, a
//! side panel, the menu and the help.

use crate::app::{Game, Phase};
use crate::rules::{Move, Rules, Side};
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::look::{Material, Pix, Shape, around, ink, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::player::Player;
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const LAVA: Color = Color::Rgb(98, 94, 90);
const HOLLOW: Color = Color::Rgb(62, 60, 58);
const BLACK: Color = Color::Rgb(12, 10, 11);
const CORAL: Color = Color::Rgb(244, 236, 220);
const MARK: Color = Color::Rgb(220, 70, 50);

/// Where each hollow was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub points: Vec<(Rect, usize)>,
    motion: Motion,
}

/// Columns and rows from one hollow to the next: as far apart as fit
/// beside the panel, twice as many columns as rows.
fn spacing(rules: &Rules, area: Rect) -> (u16, u16) {
    let by_height = area.height.saturating_sub(4) / rules.rows as u16;
    let by_width = area.width.saturating_sub(44) / rules.cols as u16 / 2;
    match by_height.min(by_width) {
        0 | 1 => (3, 1),
        s => (2 * s.min(8), s.min(8)),
    }
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.points.clear();
    let rules = &game.rules;
    let (cols, rows) = (rules.cols as u16, rules.rows as u16);
    let (sx, sy) = spacing(rules, area);
    // A stone's reach, and the rock round the outer hollows.
    let reach = (sy as f32 * 0.74).max(1.0);
    let (hw, hh) = (reach as u16, (reach / 2.0) as u16);
    let bw = (cols - 1) * sx + 2 * hw + 5;
    let bh = (rows - 1) * sy + 2 * hh + 3;
    let panel_w = 34u16;
    let total = bw + 3 + panel_w;
    let bx = area.x + area.width.saturating_sub(total) / 2 + 2;
    let by = area.y + area.height.saturating_sub(bh + 1) / 2 + 1;
    let rock = Rect::new(bx, by, bw, bh);
    let mut pix = Pix::new(area);
    pix.board(rock, Material::Lava, LAVA);
    let at = |p: usize| {
        let (r, c) = rules.rc(p);
        (bx + 2 + hw + c as u16 * sx, by + 1 + hh + r as u16 * sy)
    };
    // The names of the columns and rows, as the messages use them.
    let label = Style::new().fg(DIM).bg(BG);
    for c in 0..rules.cols {
        let (x, _) = at(c);
        put(buf, x, by - 1, &((b'a' + c as u8) as char).to_string(), label);
    }
    for r in 0..rules.rows {
        let (_, y) = at(r * rules.cols);
        put(buf, bx.saturating_sub(3), y, &format!("{:>2}", r + 1), label);
    }

    let lit = game.lit();
    // The stones a jump would take, when the cursor is on its landing.
    let doomed: Vec<usize> = match game.selected {
        Some(s) => game
            .position
            .moves(rules)
            .into_iter()
            .find(|m| matches!(m, Move::Jump { from, path } if *from == s && path.last() == Some(&game.cursor)))
            .map(|m| m.taken(rules))
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let px = |p: usize| mid(at(p).0, at(p).1);
    let mut stones = Vec::new();
    for p in 0..rules.len() {
        let (x, y) = at(p);
        hits.points.push((around(x, y, reach), p));
        pix.hollow(px(p), reach * 0.55, HOLLOW);
        if let Some(side) = game.position.at[p] {
            stones.push(Token { place: p as u32, kind: side.index() as u32, at: px(p) });
        }
        if game.selected == Some(p) {
            pix.ring(px(p), reach + 0.6, 1.3, AMBER, 1.0);
        } else if doomed.contains(&p) {
            pix.ring(px(p), reach + 0.6, 1.3, MARK, 1.0);
        } else if lit.contains(&p) && game.position.at[p].is_some() {
            pix.ring(px(p), reach + 0.6, 1.1, AMBER, 0.55);
        }
    }
    if let Some(Move::Jump { path, .. }) = &game.last
        && game.selected.is_none()
    {
        pix.ring(px(*path.last().unwrap()), reach + 0.7, 1.0, AMBER, 0.5);
    }
    for m in hits.motion.frame(motion::layout(rock, game.rules.id), &stones) {
        let colour = if Side::BOTH[m.kind as usize] == Side::Black { BLACK } else { CORAL };
        pix.piece(Shape::Stone, m.at, reach, colour, m.lift, m.alpha);
    }
    if game.human_to_move() {
        pix.aim(px(game.cursor), reach);
    }
    pix.blit(buf);
    for p in 0..rules.len() {
        let (x, y) = at(p);
        if doomed.contains(&p) {
            ink(buf, x, y, "✕", MARK, true);
        } else if lit.contains(&p) && game.position.at[p].is_none() {
            ink(buf, x, y, "◆", MARK, true);
        }
    }

    draw_panel(buf, Rect::new(bx + bw + 3, by, panel_w, bh.max(16)), game);
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    put(buf, x, y, "KŌNANE", Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    y += 1;
    for line in wrap(game.rules.name, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    y += 1;
    let over = matches!(game.phase, Phase::Over { .. });
    for side in Side::BOTH {
        let who = match game.player(side) {
            Player::Human => "you".to_string(),
            Player::Computer(s) => format!("computer, {}", s.name()),
        };
        let active = side == game.position.to_move && !over;
        let style = if active {
            Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT).bg(BG)
        };
        put(buf, x, y, if active { "▶" } else { " " }, style);
        let colour = if side == Side::Black { Color::Rgb(110, 100, 92) } else { CORAL };
        put(buf, x + 2, y, "●", Style::new().fg(colour).bg(BG));
        let stones = game.position.at.iter().filter(|s| **s == Some(side)).count();
        put(buf, x + 4, y, &format!("{} ({who}), {stones}", side.name()), style);
        y += 1;
    }
    y += 1;
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    match &game.phase {
        Phase::Thinking { .. } => put(buf, x, y, "thinking...", Style::new().fg(DIM).bg(BG)),
        Phase::Over { winner } => {
            let result = if *winner == Side::Black { "BLACK WINS" } else { "WHITE WINS" };
            put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
        Phase::Turn => {}
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &["Arrows: move the cursor", "Enter: lift, pick up, land", "Esc: let go   Mouse: click", "F1: help   Q: quit"]
    } else {
        &["F1: help   Q: quit"]
    };
    let mut ky = panel.bottom().saturating_sub(keys.len() as u16);
    for k in keys {
        put(buf, x, ky, k, Style::new().fg(DIM).bg(BG));
        ky += 1;
    }
}

/// The menu's text.
pub fn menu(rules: &[Rules], chosen: usize) -> Menu<'_> {
    Menu {
        title: "KŌNANE",
        subtitle: "The Hawaiian game of jumping stones.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["Black, who begins", "White"],
    }
}

/// The short form of the game's rulebook chapter (its "brief" blocks), as
/// plain text: the F1 help. The full chapter is RULES.txt in the release
/// archives. Both are written by `rulebook/build.sh`.
pub const HELP: &str = include_str!("../HELP.txt");

/// How to play: the rules in short, and the line where the rule set
/// `rules` begins.
pub fn help(rules: &Rules) -> (Vec<Help>, usize) {
    let lines = shell::rules_help(HELP);
    let at = shell::help_find(&lines, rules.section).unwrap_or(0);
    (lines, at)
}

#[cfg(test)]
mod help_tests {
    use super::*;

    #[test]
    fn the_help_opens_at_every_rule_set() {
        let lines = shell::rules_help(HELP);
        for rules in Rules::all() {
            assert!(shell::help_find(&lines, rules.section).is_some(), "{}", rules.section);
        }
    }

    #[test]
    fn the_rulebook_text_fits_the_help() {
        for line in HELP.lines() {
            let word = !line.trim().contains(' ');
            assert!(line.chars().count() <= 78 || word, "too wide: {line}");
        }
    }
}
