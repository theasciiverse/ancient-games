//! Drawing: the board of pits on wood, the seeds in them, the stores at the
//! ends, the hand going round, and a panel below with the players, what
//! happened and the keys; the menu and the help.
//!
//! South's row runs along the bottom in the order of sowing and North's
//! along the top the other way, so pits facing each other stand one above
//! the other; South's store is at the right, North's at the left. A game
//! that sows clockwise is drawn mirrored.

use crate::app::{Game, Phase};
use crate::rules::{Position, Rules, Setup, Side, Slot};
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::player::Player;
use ancient_core::look::{Material, Pix, Shape, ink, middle, shade};
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const WOOD: Color = Color::Rgb(112, 72, 40);
const PIT: Color = Color::Rgb(66, 40, 22);
const NAME: Color = Color::Rgb(232, 200, 150);
const SEED: Color = Color::Rgb(222, 204, 160);
const BLOOD: Color = Color::Rgb(210, 70, 50);
const CLOSED: Color = Color::Rgb(96, 64, 38);

/// Where each pit was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub pits: Vec<(Rect, u8)>,
}

/// The sizes of the board for `pits` a side in `area`: pit width, pit
/// height, store width.
fn sizes(area: Rect, pits: usize) -> (u16, u16, u16) {
    let store = 8;
    // Pits as tall as leaves room for the panel below, and about twice as
    // wide as tall (as on the screen the game is made for, 12 by 5 or 6).
    let tall = if area.height >= 34 { (area.height - 22) / 2 } else { 5 };
    let h = tall.clamp(5, 12);
    let w = ((area.width.saturating_sub(2 * store + 6)) / pits as u16).clamp(6, 12.max(2 * h));
    let h = h.min(w / 2).max(if area.height >= 34 { 6 } else { 5 });
    // Wider stores to match larger pits, where they fit.
    let wide = (w * 2 / 3).max(store);
    let store = if pits as u16 * w + 2 * wide + 4 <= area.width { wide } else { store };
    (w, h, store)
}

/// The column (0 at the left) where pit `p` is drawn.
fn column(pos: &Position, p: u8, mirror: bool) -> usize {
    let n = pos.len() / 2;
    let p = p as usize;
    let c = if p < n { p } else { 2 * n - 1 - p };
    if mirror { n - 1 - c } else { c }
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.pits.clear();
    let pos = &game.shown;
    let n = pos.len() / 2;
    let mirror = game.rules.clockwise;
    let (pw, ph, sw) = sizes(area, n);
    let bw = n as u16 * pw + 2 * sw + 4;
    let bh = 2 * ph + 4;
    let bx = area.x + area.width.saturating_sub(bw) / 2;
    let by = area.y + 2;
    let title = Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD);
    put(buf, bx, area.y, "MANCALA", title);
    put(buf, bx + 9, area.y, game.rules.name, Style::new().fg(DIM).bg(BG));
    let mut pix = Pix::new(area);
    pix.board(Rect::new(bx, by, bw, bh), Material::Wood, WOOD);
    let mut words: Vec<(u16, u16, String, Color)> = Vec::new();

    let legal = game.legal();
    let arranging = matches!(game.phase, Phase::Arrange { .. });
    let cursor_on = game.human_to_move()
        || (arranging && matches!(game.phase, Phase::Arrange { by } if game.player(by) == Player::Human));
    let wise = matches!(game.rules.setup, Setup::Lane { wise: true });
    let x0 = bx + 2 + sw;
    for p in 0..pos.len() as u8 {
        let col = column(pos, p, mirror) as u16;
        let north = pos.owner(p) == Side::North;
        let x = x0 + col * pw;
        let y = if north { by + 1 } else { by + 3 + ph };
        let cell = Rect::new(x, y, pw - 1, ph);
        hits.pits.push((cell, p));
        let flash = game.flash.iter().any(|&(f, _)| f == p);
        let under_cursor = cursor_on
            && (game.cursor == p || (arranging && wise && game.cursor as usize % n == p as usize % n));
        let rim = if flash {
            Some((BLOOD, 1.3, 1.0))
        } else if under_cursor {
            Some((AMBER, 1.3, 1.0))
        } else if legal.contains(&p) {
            Some((AMBER, 0.9, 0.45))
        } else {
            None
        };
        draw_pit(&mut pix, &mut words, cell, pos, p, rim);
        // The name under South's pits and over North's, or the hand.
        let label_y = if north { by } else { by + 3 + 2 * ph };
        let cx = x + (pw - 1) / 2;
        if game.hand > 0 && game.hand_at == Some(Slot::Pit(p)) {
            words.push((cx - 1, label_y, format!("✋{}", game.hand), AMBER));
        } else {
            words.push((cx, label_y, pos.name(p).to_string(), NAME));
        }
    }
    // The stores: South's after its last pit, North's after its last.
    for side in Side::BOTH {
        let right = (side == Side::South) != mirror;
        let x = if right { x0 + n as u16 * pw } else { bx + 1 };
        let cell = Rect::new(x, by + 1, sw, 2 * ph + 2);
        draw_store(&mut pix, &mut words, cell, pos.stores[side.index()], side);
        if game.hand > 0 && game.hand_at == Some(Slot::Store(side)) {
            words.push((x + 1, by, format!("✋{}", game.hand), AMBER));
        }
    }
    pix.blit(buf);
    for (x, y, text, colour) in &words {
        ink(buf, *x, *y, text, *colour, true);
    }

    draw_panel(buf, Rect::new(bx, by + bh + 1, bw.max(60).min(area.width), area.bottom().saturating_sub(by + bh + 1)), game);
}

/// The middle and the reach, across and down in pixels, of the bowl cut
/// into the cells of `cell`.
fn bowl(cell: Rect) -> ((f32, f32), (f32, f32)) {
    (middle(cell), (cell.width as f32 / 2.0 - 0.6, cell.height as f32 - 0.6))
}

/// A heap of `n` seeds in the pixels about (`x`, `y`), `rx` by `ry`: in
/// rows from the middle out, apart while they are few, close together when
/// they are many, and a second layer on top when the bowl is full.
fn heap(pix: &mut Pix, (x, y): (f32, f32), (rx, ry): (f32, f32), n: u16, r: f32) {
    // On whole pixels, so that each seed is sharp.
    let (x, y) = (x.round(), y.round());
    let places = |pitch: f32| {
        let (kx, ky) = (((rx - r) / pitch) as i32, ((ry - r) / pitch) as i32);
        let mut at: Vec<(f32, f32)> = (-ky..=ky)
            .flat_map(|j| (-kx..=kx).map(move |i| (i as f32 * pitch, j as f32 * pitch)))
            .collect();
        at.sort_by(|a, b| (a.0.hypot(a.1 * 1.3)).total_cmp(&b.0.hypot(b.1 * 1.3)));
        at
    };
    let wide = places((r * 3.0).round());
    let at = if wide.len() >= n as usize { wide } else { places((r * 2.0).round()) };
    for i in 0..n as usize {
        let ((dx, dy), layer) = (at[i % at.len()], i / at.len());
        // Light beside dark, so that seeds lying close stay apart.
        let odd = ((dx + dy) / (r * 2.0)).round() as i32 + layer as i32;
        let tint = if odd % 2 == 0 { 0.12 } else { -0.3 };
        // The next layer lies in the gaps of the one below.
        let off = if layer % 2 == 1 { 1.0 } else { 0.0 };
        pix.piece(Shape::Stone, (x + dx + off, y + dy + off), r, shade(SEED, tint), 0.0, 1.0);
    }
}

type Words = Vec<(u16, u16, String, Color)>;

/// A pit: a bowl cut into the wood, the count, and the seeds in a heap.
/// `rim` is the colour, width and strength of a line round it.
fn draw_pit(pix: &mut Pix, words: &mut Words, cell: Rect, pos: &Position, p: u8, rim: Option<(Color, f32, f32)>) {
    let closed = pos.closed[p as usize];
    let (at, reach) = bowl(cell);
    pix.bowl(at, reach, if closed { CLOSED } else { PIT });
    if let Some((colour, width, alpha)) = rim {
        pix.lip(at, (reach.0 - 0.5, reach.1 - 0.5), width, colour, alpha);
    }
    let mut word = |text: &str, y: u16, colour| {
        words.push((cell.x + cell.width.saturating_sub(text.chars().count() as u16) / 2, y, text.to_string(), colour));
    };
    if closed {
        return word("╳", cell.y + cell.height / 2, WOOD);
    }
    if let Some(owner) = pos.tuz_owner(p) {
        return word(if owner == Side::South { "tuz S" } else { "tuz N" }, cell.y + cell.height / 2, AMBER);
    }
    // The count at the top of the pit, the seeds in the rest.
    let seeds = pos.pits[p as usize];
    word(&seeds.to_string(), cell.y, if seeds > 0 { TEXT } else { DIM });
    let r = match cell.height {
        0..=6 => 1.0,
        7..=9 => 1.5,
        _ => 2.0,
    };
    heap(pix, (at.0, at.1 + 1.0), (reach.0 - 0.4, reach.1 - 0.9), seeds.into(), r);
}

/// A store: its owner, the count, and the seeds in it.
fn draw_store(pix: &mut Pix, words: &mut Words, cell: Rect, seeds: u16, side: Side) {
    let (at, reach) = bowl(cell);
    pix.bowl(at, reach, PIT);
    let count = seeds.to_string();
    let mid = |text: &str| cell.x + cell.width.saturating_sub(text.chars().count() as u16) / 2;
    words.push((mid(side.name()), cell.y + 1, side.name().to_string(), NAME));
    words.push((mid(&count), cell.y + 2, count.clone(), TEXT));
    let r = if cell.width >= 11 { 1.5 } else { 1.0 };
    heap(pix, (at.0, at.1 + 2.5), (reach.0 - 0.8, reach.1 - 4.0), seeds, r);
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let x = panel.x;
    let mut y = panel.y;
    let to_move = game.position.to_move;
    let playing = matches!(game.phase, Phase::Turn | Phase::Thinking { .. } | Phase::Sowing { .. });
    for side in [Side::South, Side::North] {
        let who = match game.player(side) {
            Player::Human => "you".to_string(),
            Player::Computer(s) => format!("computer, {}", s.name()),
        };
        let active = side == to_move && playing;
        let style = if active {
            Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT).bg(BG)
        };
        put(buf, x, y, if active { "▶" } else { " " }, style);
        let mut line = format!("{} ({who}): {} in store", side.name(), game.shown.stores[side.index()]);
        match game.rules.rounds {
            crate::rules::Match::Points { .. } => line.push_str(&format!(", {} points", game.totals[side.index()])),
            crate::rules::Match::Refill { .. } => line.push_str(&format!(", {} rounds won", game.totals[side.index()])),
            _ => {}
        }
        put(buf, x + 2, y, &line, style);
        y += 1;
    }
    y += 1;
    if game.to_place > 0 && matches!(game.phase, Phase::Arrange { .. }) {
        put(buf, x, y, &format!("Pebbles in the hand: {}", game.to_place), Style::new().fg(AMBER).bg(BG));
        y += 1;
    }
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    if matches!(game.phase, Phase::Thinking { .. }) {
        put(buf, x, y, "thinking...", Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    if let Phase::Over { winner } = game.phase {
        let result = match winner {
            Some(Side::South) => "SOUTH WINS",
            Some(Side::North) => "NORTH WINS",
            None => "A DRAW",
        };
        put(buf, x, y, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        y += 1;
    }
    // The moves before, quieter, while there is room above the keys.
    for earlier in &game.earlier {
        for line in wrap(earlier, panel.width as usize) {
            if y + 3 >= panel.bottom() {
                break;
            }
            put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
            y += 1;
        }
    }
    let human = |s: Side| game.player(s) == Player::Human;
    let keys: Vec<&str> = match &game.phase {
        Phase::Over { .. } => vec!["Enter: play again   M: menu   F1: help   Q: quit"],
        Phase::RoundOver { .. } => vec!["Enter: next round   M: menu   F1: help   Q: quit"],
        Phase::Arrange { by } if human(*by) => vec![
            "Left, Right: choose a pit   Up, Down: one pebble more or less   R: the rest at random",
            "Enter: done   F1: help   Q: quit",
        ],
        Phase::TurnBoard { by } if human(*by) => {
            vec!["T: turn the board round (the other side begins)   Enter: keep it and begin", "F1: help   Q: quit"]
        }
        Phase::Sowing { .. } => vec!["Any key: finish the move   F1: help   Q: quit"],
        _ if game.human_to_move() => {
            vec!["Left, Right: choose a pit   Enter: sow it   Mouse: click a pit", "M: menu   F1: help   Q: quit"]
        }
        _ => vec!["M: menu   F1: help   Q: quit"],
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
        title: "MANCALA",
        subtitle: "The sowing games of Africa, Asia and Europe, each with its own rules.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["South", "North"],
    }
}

/// Whether Left on the screen means towards lower pit numbers for the side
/// to move (South's pits run left to right, North's right to left, and a
/// clockwise game is mirrored).
pub fn left_is_lower(game: &Game, side: Side) -> bool {
    (side == Side::South) != game.rules.clockwise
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
        // The help is 84 columns wide with 3 on each side. Only a single
        // word, a web address, may be wider (the help runs it on).
        for line in HELP.lines() {
            let word = !line.trim().contains(' ');
            assert!(line.chars().count() <= 78 || word, "too wide: {line}");
        }
    }
}
