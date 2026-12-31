//! Drawing: the seega, a square of holes in the beaten earth, the kelbs
//! of grey stone and of red brick, the cursor and the holes lit for a
//! choice, a side panel, the menu and the help.

use crate::app::{Game, Phase};
use crate::rules::{Move, Outcome, QUIET, Rules, Side, Stage};
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::look::{Material, Pix, Shape, around, ink, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::player::Player;
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const EARTH: Color = Color::Rgb(150, 118, 78);
const HOLE: Color = Color::Rgb(92, 68, 42);
const STONE: Color = Color::Rgb(205, 200, 188);
const BRICK: Color = Color::Rgb(178, 52, 34);
const MARK: Color = Color::Rgb(255, 214, 90);
const INK: Color = Color::Rgb(20, 14, 10);

/// Where each hole was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub points: Vec<(Rect, usize)>,
    motion: Motion,
}

fn colour(side: Side) -> Color {
    match side {
        Side::Stone => STONE,
        Side::Brick => BRICK,
    }
}

const PANEL: u16 = 36;

/// Columns and rows from one hole to the next, `n` a side: as far apart as
/// fit beside the panel, twice as many columns as rows.
fn spacing(area: Rect, n: u16) -> (u16, u16) {
    let by_height = area.height.saturating_sub(4) / n;
    let by_width = area.width.saturating_sub(PANEL + 8) / n / 2;
    let s = by_height.min(by_width).clamp(2, 8);
    (2 * s, s)
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.points.clear();
    let rules = &game.rules;
    let n = rules.size as u16;
    let (sx, sy) = spacing(area, n);
    // A kelb's reach, and the earth round the outer holes.
    let reach = sy as f32 * 0.72;
    let (hw, hh) = (reach as u16, (reach / 2.0) as u16);
    let bw = (n - 1) * sx + 2 * hw + 7;
    let bh = (n - 1) * sy + 2 * hh + 3;
    let panel_w = PANEL;
    let total = bw + 3 + panel_w;
    let bx = area.x + area.width.saturating_sub(total) / 2 + 2;
    let by = area.y + area.height.saturating_sub(bh + 1) / 2 + 1;
    let earth = Rect::new(bx, by, bw, bh);
    let mut pix = Pix::new(area);
    pix.board(earth, Material::Sand, EARTH);
    let at = |p: usize| {
        let (r, c) = rules.rc(p);
        (bx + 3 + hw + c as u16 * sx, by + 1 + hh + r as u16 * sy)
    };
    // The names of the columns and rows, as the messages use them.
    let label = Style::new().fg(DIM).bg(BG);
    for c in 0..rules.size {
        let (x, _) = at(c);
        put(buf, x, by - 1, &((b'a' + c as u8) as char).to_string(), label);
    }
    for r in 0..rules.size {
        let (_, y) = at(r * rules.size);
        put(buf, bx.saturating_sub(3), y, &format!("{:>2}", r + 1), label);
    }

    let lit = game.lit();
    // The kelbs a step would take, when the cursor is on where it goes.
    let doomed: Vec<usize> = match game.selected {
        Some(s) if lit.contains(&game.cursor) => game.position.takes(rules, s, game.cursor),
        _ => Vec::new(),
    };
    let px = |p: usize| mid(at(p).0, at(p).1);
    let mut kelbs = Vec::new();
    for p in 0..rules.len() {
        let (x, y) = at(p);
        hits.points.push((around(x, y, reach), p));
        pix.hollow(px(p), reach * 0.95, HOLE);
        if p == rules.centre() {
            // The middle hole, left empty at first: a ring round it.
            pix.ring(px(p), reach + 0.5, 0.8, HOLE, 0.9);
        }
        if let Some(side) = game.position.at[p] {
            kelbs.push(Token { place: p as u32, kind: side.index() as u32, at: px(p) });
        }
        if game.selected == Some(p) {
            pix.ring(px(p), reach + 0.7, 1.4, MARK, 1.0);
        } else if doomed.contains(&p) {
            pix.ring(px(p), reach + 0.7, 1.4, BRICK, 1.0);
        } else if lit.contains(&p) && game.position.at[p].is_some() {
            pix.ring(px(p), reach + 0.7, 1.1, MARK, 0.6);
        }
    }
    // Where the last kelb went.
    let last_to = match game.last {
        Some(Move::Step { to, .. }) | Some(Move::Place(to)) => Some(to),
        _ => None,
    };
    if let Some(to) = last_to
        && game.selected.is_none()
    {
        pix.ring(px(to), reach + 0.7, 1.0, MARK, 0.8);
    }
    for m in hits.motion.frame(motion::layout(earth, game.rules.id), &kelbs) {
        pix.piece(Shape::Stone, m.at, reach * 0.92, colour(Side::BOTH[m.kind as usize]), m.lift, m.alpha);
    }
    if game.human_to_move() {
        pix.aim(px(game.cursor), reach);
    }
    pix.blit(buf);
    for p in 0..rules.len() {
        let (x, y) = at(p);
        match game.position.at[p] {
            Some(_) if doomed.contains(&p) => ink(buf, x, y, "✕", INK, true),
            None if lit.contains(&p) => ink(buf, x, y, "◆", MARK, true),
            None if game.emptied.contains(&p) => ink(buf, x, y, "×", MARK, true),
            _ => {}
        }
    }

    draw_panel(buf, Rect::new(bx + bw + 3, by, panel_w, bh.max(17)), game);
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    put(buf, x, y, "SEEGA", Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    y += 1;
    for line in wrap(game.rules.name, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    y += 1;
    let over = matches!(game.phase, Phase::Over { .. });
    let pos = &game.position;
    for side in Side::BOTH {
        let who = match game.player(side) {
            Player::Human => "you".to_string(),
            Player::Computer(s) => format!("computer, {}", s.name()),
        };
        let active = side == pos.to_move && !over;
        let style = if active {
            Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT).bg(BG)
        };
        put(buf, x, y, if active { "▶" } else { " " }, style);
        put(buf, x + 2, y, "●", Style::new().fg(colour(side)).bg(BG));
        put(buf, x + 4, y, &format!("{} ({who}), {}", side.name(), pos.count(side)), style);
        y += 1;
    }
    let stage = match pos.stage {
        Stage::Placing => format!("Placing: {} more", pos.at.iter().filter(|s| s.is_none()).count() - 1),
        Stage::Opening => "Opening a way".to_string(),
        Stage::Moving if pos.chain => "Taking again".to_string(),
        Stage::Moving => format!("Moves without a capture: {} of {QUIET}", pos.quiet),
    };
    put(buf, x, y, &stage, Style::new().fg(DIM).bg(BG));
    y += 2;
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    match &game.phase {
        Phase::Thinking { .. } => put(buf, x, y, "thinking...", Style::new().fg(DIM).bg(BG)),
        Phase::Over { outcome } => {
            let result = match outcome {
                Outcome::Win(Side::Stone) => "STONE WINS",
                Outcome::Win(Side::Brick) => "BRICK WINS",
                Outcome::Draw => "A DRAW",
            };
            put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
        Phase::Turn => {}
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &["Arrows: move the cursor", "Enter: place, pick up, put down", "Esc: let go   Mouse: click", "F1: help   Q: quit"]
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
        title: "SEEGA",
        subtitle: "The Egyptian game of holes in the ground, after Lane.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["Stone, who places first", "Brick, who moves first"],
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
