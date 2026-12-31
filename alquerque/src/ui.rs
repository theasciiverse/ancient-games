//! Drawing: the board's points and lines cut in stone, the white and
//! black men, the cursor and the points lit for a choice, a side panel,
//! the menu and the help.

use crate::app::{Game, Phase};
use crate::rules::{Outcome, Rules, Side};
use ancient_core::look::{Material, Pix, Shape, around, ink, margins, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::ornament;
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::player::Player;
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const STONE: Color = Color::Rgb(176, 164, 140);
const LINE: Color = Color::Rgb(70, 60, 48);
const WHITE: Color = Color::Rgb(250, 248, 240);
const BLACK: Color = Color::Rgb(24, 20, 18);
const MARK: Color = Color::Rgb(160, 26, 16);
const PICKED: Color = Color::Rgb(255, 206, 96);

/// Where each point was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub points: Vec<(Rect, usize)>,
    motion: Motion,
}

/// Columns and rows between neighbouring points: twice as many columns as
/// rows, so the diagonals run at 45 degrees on the screen.
fn spacing(rules: &Rules, area: Rect) -> (u16, u16) {
    let (gx, gy) = (rules.cols as u16 - 1, rules.rows as u16 - 1);
    let sy = (area.height.saturating_sub(7) / gy).clamp(2, 16);
    let sy = sy.min(area.width.saturating_sub(47) / (2 * gx)).max(2);
    (2 * sy, sy)
}

fn colour(side: Side) -> Color {
    match side {
        Side::White => WHITE,
        Side::Black => BLACK,
    }
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.points.clear();
    let rules = &game.rules;
    let (sx, sy) = spacing(rules, area);
    let panel_w = 36u16;
    let (across, down) = ((rules.cols as u16 - 1) * sx, (rules.rows as u16 - 1) * sy);
    // Room for the names of the rows and columns beside and below.
    let room = Rect { height: area.height.saturating_sub(1), ..area };
    // The castles in the margins keep the room they need (15 columns a side,
    // and two for the names of the rows).
    let castles = if ornament::roomy(area) && area.width >= across + 7 + panel_w + 3 + 34 { 34 } else { 0 };
    let (mx, my, reach) = margins(room, across, down, panel_w + 5 + castles, sy as f32 * 0.66);
    let bw = across + 1 + 2 * mx;
    let bh = down + 1 + 2 * my;
    let total = bw + 3 + panel_w;
    let bx = area.x + area.width.saturating_sub(total) / 2 + 1;
    let by = area.y + area.height.saturating_sub(bh) / 2;
    let slab = Rect::new(bx, by, bw, bh);
    let mut pix = Pix::new(area);
    pix.board(slab, Material::Stone, STONE);
    let at = |p: usize| {
        let (r, c) = rules.rc(p);
        (bx + mx + c as u16 * sx, by + my + r as u16 * sy)
    };
    // The names of the columns and rows, as the messages use them.
    let label = Style::new().fg(DIM).bg(BG);
    for c in 0..rules.cols {
        let (x, _) = at(c);
        put(buf, x, by + bh, &((b'a' + c as u8) as char).to_string(), label);
    }
    for r in 0..rules.rows {
        let (_, y) = at(r * rules.cols);
        put(buf, bx.saturating_sub(2), y, &format!("{}", rules.rows - r), label);
    }

    let px = |p: usize| mid(at(p).0, at(p).1);
    // The lines, from each point to its neighbours right and below.
    for p in 0..rules.len() {
        for d in [(0, 1), (1, 0), (1, 1), (1, -1)] {
            if let Some(q) = rules.step(p, d) {
                pix.groove(px(p), px(q), 1.0, LINE);
            }
        }
    }
    for p in 0..rules.len() {
        pix.dot(px(p), 0.9 + sy as f32 * 0.06, LINE, 0.95);
    }

    let shown = game.shown();
    let lit = game.lit();
    let doomed = game.doomed();
    let choosing = !game.choosing.is_empty();
    // Where the last move went, shown while nobody is choosing.
    let last = game
        .last
        .as_ref()
        .filter(|_| game.selected.is_none() && matches!(game.phase, Phase::Turn | Phase::Thinking { .. } | Phase::Over { .. }));
    if let Some(mv) = last {
        pix.ring(px(mv.to()), reach + 0.9, 1.0, PICKED, 0.9);
    }
    let mut men = Vec::new();
    for p in 0..rules.len() {
        let (x, y) = at(p);
        hits.points.push((around(x, y, reach), p));
        if let Some(side) = shown.at[p] {
            men.push(Token { place: p as u32, kind: side.index() as u32, at: px(p) });
        }
        if game.selected == Some(p) || (lit.contains(&p) && shown.at[p].is_some() && !choosing) {
            pix.ring(px(p), reach + 0.7, 1.4, PICKED, 1.0);
        } else if lit.contains(&p) && shown.at[p].is_none() {
            pix.ring(px(p), reach * 0.75, 1.2, PICKED, 1.0);
        }
    }
    for m in hits.motion.frame(motion::layout(slab, game.rules.id), &men) {
        pix.piece(Shape::Stone, m.at, reach, colour(Side::BOTH[m.kind as usize]), m.lift, m.alpha);
    }
    if game.human_to_move() {
        pix.aim(px(game.cursor), reach);
    }
    pix.blit(buf);

    for p in 0..rules.len() {
        let (x, y) = at(p);
        match shown.at[p] {
            Some(_) if doomed.contains(&p) || (choosing && lit.contains(&p)) => ink(buf, x, y, "✕", MARK, true),
            None if lit.contains(&p) => ink(buf, x, y, "◆", MARK, true),
            _ => {}
        }
    }
    // The men the last move took.
    if let Some(mv) = last {
        for q in mv.taken().filter(|&q| shown.at[q].is_none()) {
            let (x, y) = at(q);
            ink(buf, x, y, "×", MARK, true);
        }
    }

    draw_panel(buf, Rect::new(bx + bw + 3, by, panel_w, bh.max(18)), game);
    // Fanorona, a living game of Madagascar, is left plain.
    if game.rules.id.starts_with("alquerque") {
        draw_ornament(buf, area, Rect::new(bx, by, bw, bh), bx + bw + 3 + panel_w);
    }
}

/// Ornament after the alquerque pictures of Alfonso X's Libro de los
/// juegos (1283, Escorial T.I.6, fols. 91v to 93v). Round the edge of the
/// stone, the board's own edge, inlaid in dark and light wood. On a
/// terminal larger than the game is made for, in the margins, the castle
/// of Castile in a gold quatrefoil, as at the corners of the pictures.
fn draw_ornament(buf: &mut Buffer, area: Rect, board: Rect, panel_end: u16) {
    let inlay = ornament::dim(LINE, STONE, 0.4);
    let dashes = |x: i32, y: i32| (1..=2).contains(&y) && x < 2;
    ornament::rim(buf, board, inlay, 4, dashes, |x, y| x == 0 && y % 4 < 2);
    if !ornament::roomy(area) {
        return;
    }
    let gold = ornament::dim(Color::Rgb(212, 170, 60), BG, 0.45);
    let left = Rect::new(area.x, board.y, board.x.saturating_sub(area.x + 2), board.height);
    let right = Rect::new(panel_end, board.y, area.right().saturating_sub(panel_end), board.height);
    for column in [left, right] {
        ornament::stack(buf, column, 25, 25, |_, x, y| (quatrefoil(x, y) || castle(x, y)).then_some(gold));
    }
}

/// A quatrefoil 25 dots across in outline: four round lobes.
fn quatrefoil(x: i32, y: i32) -> bool {
    let lobe = |x: i32, y: i32| {
        [(0, -6), (6, 0), (0, 6), (-6, 0)].iter().any(|&(cx, cy)| (x - cx).pow(2) + (y - cy).pow(2) <= 42)
    };
    lobe(x, y) && !(lobe(x + 1, y) && lobe(x - 1, y) && lobe(x, y + 1) && lobe(x, y - 1))
}

/// The castle of Castile, 11 dots wide: a wall with a gate, three towers,
/// the middle one higher, all crenellated.
fn castle(x: i32, y: i32) -> bool {
    let wall = (1..=5).contains(&y) && x.abs() <= 5 && !(x.abs() <= 1 && y >= 3);
    let middle = (-5..=0).contains(&y) && x.abs() <= 2 && !(y == -5 && x.abs() == 1);
    let sides = (-3..=0).contains(&y) && (3..=5).contains(&x.abs()) && !(y == -3 && x.abs() == 4);
    wall || middle || sides
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    let title = if game.rules.capture == crate::rules::Capture::Line { "FANORONA" } else { "ALQUERQUE" };
    put(buf, x, y, title, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    y += 1;
    for line in wrap(game.rules.name, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    y += 1;
    let over = matches!(game.phase, Phase::Over { .. });
    let shown = game.shown();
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
        let colour = match side {
            Side::White => WHITE,
            Side::Black => Color::Rgb(110, 100, 92),
        };
        put(buf, x + 2, y, "●", Style::new().fg(colour).bg(BG));
        let n = shown.count(side);
        let men = if n == 1 { "man" } else { "men" };
        put(buf, x + 4, y, &format!("{} ({who}), {n} {men}", side.name()), style);
        y += 1;
    }
    let quiet = game.position.quiet;
    if game.position.vela_on(&game.rules) {
        let given = 22 - game.position.count(Side::Black);
        put(buf, x, y, &format!("Vela: Black has given {given} of 17"), Style::new().fg(DIM).bg(BG));
    } else if quiet > 0 && !over {
        put(buf, x, y, &format!("Turns with nothing taken: {quiet} of {}", game.rules.quiet), Style::new().fg(DIM).bg(BG));
    }
    y += 2;
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    match &game.phase {
        Phase::Thinking { .. } => put(buf, x, y, "thinking...", Style::new().fg(DIM).bg(BG)),
        Phase::Over { outcome } => {
            let result = match outcome {
                Outcome::Win(Side::White) => "WHITE WINS",
                Outcome::Win(Side::Black) => "BLACK WINS",
                Outcome::Draw => "A DRAW",
            };
            put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
        _ => {}
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &["Arrows: move the cursor", "Enter: pick up, put down", "Esc: let go, or stop taking", "Mouse: click   F1: help   Q: quit"]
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
        title: "ALQUERQUE AND FANORONA",
        subtitle: "The leaping game of medieval Spain, and the line-taking game of Madagascar.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["White, who begins", "Black"],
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

    #[test]
    fn both_boards_fit_the_screen() {
        use crate::app::{Game, Player, Rng};
        for rules in Rules::all() {
            let game = Game::new(rules.clone(), [Player::Human, Player::Human], Rng::new(1));
            let area = Rect::new(0, 0, 100, 30);
            let mut buf = Buffer::empty(area);
            let mut hits = Hits::default();
            draw_game(&mut buf, area, &game, &mut hits);
            assert_eq!(hits.points.len(), rules.len());
            assert!(hits.points.iter().all(|(r, _)| r.right() <= 64 && r.bottom() <= 30), "{}", rules.id);
        }
    }
}
