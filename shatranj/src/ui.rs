//! Drawing: the board, a cloth of one colour ruled into squares as the
//! old boards were, unchequered; the men as discs in red and black, the
//! colours of the manuscripts, each with its letter; the cursor and the squares a man picked up
//! can go to; a side panel with the moves; the menu and the help.

use crate::app::{Game, Phase};
use crate::rules::{Outcome, Rules, Side, fr};
use ancient_core::ornament;
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::player::Player;
use ancient_core::look::{Material, Pix, Shape, ink, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const CLOTH: Color = Color::Rgb(214, 196, 158);
const RULE: Color = Color::Rgb(150, 126, 88);
const PICKED: Color = Color::Rgb(240, 196, 100);
const RED: Color = Color::Rgb(176, 30, 22);
const INK: Color = Color::Rgb(22, 18, 16);
const MARK: Color = Color::Rgb(30, 110, 60);
const CURSOR: Color = Color::Rgb(24, 64, 170);
const PALE: Color = Color::Rgb(250, 238, 214);

#[derive(Default, Clone)]
pub struct Hits {
    pub squares: Vec<(Rect, usize)>,
    motion: Motion,
}

const PANEL: u16 = 36;

/// A square: seven columns by three rows on the screen the game is made
/// for, less on a smaller one, more on a larger one (about twice as wide
/// as tall, so it looks square).
fn cell_size(area: Rect) -> (u16, u16) {
    let h = (area.height.saturating_sub(3) / 8).clamp(1, 8);
    let w = (area.width.saturating_sub(PANEL + 6) / 8).clamp(3, 2 * h + 1);
    (w, h)
}

fn colour(side: Side) -> Color {
    match side {
        Side::Red => RED,
        Side::Black => INK,
    }
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.squares.clear();
    let (cw, ch) = cell_size(area);
    let bw = 8 * cw + 1;
    let bh = 8 * ch + 1;
    let total = bw + 3 + PANEL;
    let bx = area.x + area.width.saturating_sub(total) / 2 + 2;
    let by = area.y + area.height.saturating_sub(bh + 1) / 2;
    let targets = game.targets();
    let p = &game.position;
    // Rank 8 at the top: Red plays up the screen.
    let cell = |sq: usize| {
        let (f, r) = fr(sq);
        Rect::new(bx + f as u16 * cw, by + (7 - r) as u16 * ch, cw, ch)
    };
    // The cell a man stands on: the middle of its square.
    let stand = |sq: usize| (cell(sq).x + cw / 2, cell(sq).y + ch / 2);
    let px = |sq: usize| {
        let (x, y) = mid(stand(sq).0, stand(sq).1);
        // Half a pixel down, between the ruled lines.
        (x, if ch.is_multiple_of(2) { y - 0.5 } else { y + 0.5 })
    };
    // On a larger terminal the cloth has a hem, which carries the
    // ornament; the coordinates go outside it.
    let hem = ornament::roomy(area) && by > area.y && by + bh + 1 < area.bottom() && bx >= area.x + 4;
    let (lx, ly) = if hem { (bx - 4, by + bh + 1) } else { (bx.saturating_sub(2), by + bh) };
    let mut pix = Pix::new(area);
    let cloth = Rect::new(bx, by, bw, bh);
    if hem {
        pix.board(Rect::new(bx - 2, by - 1, bw + 4, bh + 2), Material::Cloth, CLOTH);
    }
    pix.surface(cloth, Material::Cloth, CLOTH);
    let reach = ((cw - 1) as f32 / 2.0).min(ch as f32 - 0.5).max(1.0) * 0.94;
    let mut men = Vec::new();
    for sq in 0..64 {
        let rect = cell(sq);
        hits.squares.push((rect, sq));
        if game.selected == Some(sq) {
            pix.wash(rect, PICKED, 0.95);
        } else if targets.contains(&sq) {
            pix.wash(rect, MARK, 0.35);
        }
        if let Some(m) = p.board[sq] {
            let kind = m.kind.letter() as u32 * 2 + (m.side == Side::Black) as u32;
            men.push(Token { place: sq as u32, kind, at: px(sq) });
        }
    }
    // Where the last move came from and went.
    if let Some(mv) = game.last
        && game.selected.is_none()
    {
        pix.wash(cell(mv.from as usize), PICKED, 0.4);
        pix.wash(cell(mv.to as usize), PICKED, 0.85);
    }
    // The rules of the cloth.
    let (l, t) = (bx as f32 + 0.5, by as f32 * 2.0 + 1.0);
    let (r, b) = (l + 8.0 * cw as f32, t + 16.0 * ch as f32);
    for i in 0..=8u16 {
        let (x, y) = (l + (i * cw) as f32, t + (i * ch) as f32 * 2.0);
        if ch > 1 || i % 8 == 0 {
            pix.rule((l, y), (r, y), RULE, 0.9);
            pix.stroke((x, t - 0.5), (x, b - 0.5), 1.0, RULE, 0.9);
        }
    }
    if game.human_to_move() {
        let c = cell(game.cursor);
        pix.frame(Rect { width: c.width + 1, ..c }, CURSOR, 1.0);
    }
    let drawn = hits.motion.frame(motion::layout(cloth, game.rules.id), &men);
    for m in &drawn {
        let side = if m.kind.is_multiple_of(2) { Side::Red } else { Side::Black };
        // The shah a little larger than the rest, the baidaq smaller.
        let k = match char::from_u32(m.kind / 2) {
            Some('P') => 0.86,
            Some('K') => 1.06,
            _ => 1.0,
        };
        pix.piece(Shape::Disc, m.at, reach * k, colour(side), m.lift, m.alpha);
    }
    pix.blit(buf);
    // The letters go with the men.
    for m in &drawn {
        if m.alpha > 0.5 && m.at.0 >= 0.0 && m.at.1 >= 0.0 {
            let letter = char::from_u32(m.kind / 2).unwrap_or('?').to_string();
            ink(buf, m.at.0 as u16, (m.at.1 / 2.0) as u16, &letter, PALE, true);
        }
    }
    for &sq in &targets {
        if p.board[sq].is_none() {
            ink(buf, stand(sq).0, stand(sq).1, "◆", MARK, false);
        }
    }
    let label = Style::new().fg(DIM).bg(BG);
    for i in 0..8u16 {
        put(buf, bx + i * cw + cw / 2, ly, &((b'a' + i as u8) as char).to_string(), label);
        put(buf, lx, by + (7 - i) * ch + ch / 2, &format!("{}", i + 1), label);
    }
    draw_panel(buf, Rect::new(bx + bw + 3, by, PANEL, bh.max(20)), game);
    if hem {
        draw_hem(buf, Rect::new(bx - 2, by - 1, bw + 4, bh + 2));
    }
}

/// The hem's band, after the incised base of a terracotta shah from Iran,
/// probably Nishapur, 11th to 12th century (Metropolitan Museum of Art
/// 1975.317): a zigzag between two lines, triangles point up and point
/// down in turn.
fn draw_hem(buf: &mut Buffer, hem: Rect) {
    let terracotta = ornament::dim(Color::Rgb(139, 88, 71), CLOTH, 0.25);
    let zigzag = |x: i32, y: i32| {
        let t = x % 8;
        y % 4 == if t < 4 { t } else { 7 - t }
    };
    let down = |x: i32, y: i32| x % 2 == (y % 4) / 2;
    ornament::rim(buf, hem, terracotta, 8, zigzag, down);
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    put(buf, x, y, "SHATRANJ", Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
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
        let shown = if side == Side::Black { Color::Rgb(150, 140, 130) } else { colour(side) };
        put(buf, x + 2, y, "K", Style::new().fg(shown).bg(BG).add_modifier(Modifier::BOLD));
        put(buf, x + 4, y, &format!("{} ({who})", side.name()), style);
        y += 1;
    }
    put(buf, x, y, "K shah  F firzan  E fil  N faras", Style::new().fg(DIM).bg(BG));
    put(buf, x, y + 1, "R rukh  P baidaq", Style::new().fg(DIM).bg(BG));
    y += 3;
    // The last few moves, numbered in pairs.
    let rec = &game.record;
    let pairs: Vec<String> = rec
        .chunks(2)
        .enumerate()
        .map(|(i, c)| format!("{:>3}. {:<10} {}", i + 1, c[0], c.get(1).map_or("", |s| s.as_str())))
        .collect();
    for line in pairs.iter().skip(pairs.len().saturating_sub(4)) {
        put(buf, x, y, line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    y += 1;
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    match &game.phase {
        Phase::Thinking { .. } => put(buf, x, y, "thinking...", Style::new().fg(DIM).bg(BG)),
        Phase::Over { outcome } => {
            let result = match outcome {
                Outcome::Win(Side::Red, _) => "RED WINS",
                Outcome::Win(Side::Black, _) => "BLACK WINS",
                Outcome::Draw(_) => "A DRAW",
            };
            put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
        Phase::Turn => {}
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &["Arrows: move the cursor", "Enter: pick up, put down", "Esc: let go   Mouse: click", "F1: help   Q: quit"]
    } else {
        &["F1: help   Q: quit"]
    };
    let mut ky = panel.bottom().saturating_sub(keys.len() as u16);
    for k in keys {
        put(buf, x, ky, k, Style::new().fg(DIM).bg(BG));
        ky += 1;
    }
}

pub fn menu(rules: &[Rules], chosen: usize) -> Menu<'_> {
    Menu {
        title: "SHATRANJ",
        subtitle: "The chess of Persia and the caliphate, before the queen and the bishop.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["Red, who begins", "Black"],
    }
}

/// The short form of the game's rulebook chapter (its "brief" blocks), as
/// plain text: the F1 help. The full chapter is RULES.txt in the release
/// archives. Both are written by `rulebook/build.sh`.
pub const HELP: &str = include_str!("../HELP.txt");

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
