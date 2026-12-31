//! Drawing: the board's points and lines on light wood, the white and
//! black men, the men still in hand, the cursor and the points lit for a
//! choice, a side panel, the menu and the help.

use crate::app::{Game, Phase};
use crate::rules::{Board, Outcome, Rules, Side};
use ancient_core::look::{Material, Pix, Shape, around, ink, margins, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::ornament;
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::player::Player;
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const WOOD: Color = Color::Rgb(184, 142, 88);
const LINE: Color = Color::Rgb(74, 48, 24);
const WHITE: Color = Color::Rgb(250, 248, 240);
const BLACK: Color = Color::Rgb(24, 20, 18);
const MARK: Color = Color::Rgb(160, 26, 16);
const PICKED: Color = Color::Rgb(255, 214, 120);

/// Where each point was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub points: Vec<(Rect, usize)>,
    motion: Motion,
}

/// Columns and rows between neighbouring grid lines: twice as many
/// columns as rows, so the diagonals run at 45 degrees on the screen.
fn spacing(board: &Board, area: Rect) -> (u16, u16) {
    let gaps = board.size as u16 - 1;
    let sy = (area.height.saturating_sub(5) / gaps).clamp(2, 10);
    let sy = sy.min(area.width.saturating_sub(42) / (2 * gaps)).max(2);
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
    let board = &game.board;
    let gaps = board.size as u16 - 1;
    let (sx, sy) = spacing(board, area);
    let panel_w = 34u16;
    // A man's size: a little over two thirds of the room between points.
    // The knots in the margins keep the room they need (12 columns a side).
    let knots = if ornament::roomy(area) && area.width >= gaps * sx + 7 + panel_w + 3 + 24 { 24 } else { 0 };
    let (mx, my, reach) = margins(area, gaps * sx, gaps * sy, panel_w + 3 + knots, sy as f32 * 0.72);
    let bw = gaps * sx + 1 + 2 * mx;
    let bh = gaps * sy + 1 + 2 * my;
    let total = bw + 3 + panel_w;
    let bx = area.x + area.width.saturating_sub(total) / 2;
    let by = area.y + area.height.saturating_sub(bh) / 2;
    let wood = Rect::new(bx, by, bw, bh);
    let mut pix = Pix::new(area);
    pix.board(wood, Material::Wood, WOOD);
    let at = |p: usize| {
        let (r, c) = board.points[p];
        (bx + mx + c as u16 * sx, by + my + r as u16 * sy)
    };
    let px = |p: usize| mid(at(p).0, at(p).1);

    // The lines, cut into the wood, and a dot on each point.
    for l in &board.lines {
        for w in l.windows(2) {
            pix.groove(px(w[0]), px(w[1]), 1.0, LINE);
        }
    }
    for p in 0..board.len() {
        pix.dot(px(p), 1.0 + sy as f32 * 0.06, LINE, 0.95);
    }

    let lit = game.targets();
    let taking = game.pending.is_some();
    // Where the last move went, and where it came from.
    if let Some(mv) = &game.last
        && game.selected.is_none()
        && !taking
    {
        pix.ring(px(mv.to as usize), reach + 0.9, 1.0, PICKED, 0.8);
        if let Some(from) = mv.from {
            pix.ring(px(from as usize), reach * 0.7, 0.9, PICKED, 0.5);
        }
    }
    // A man entered or moved whose mill has still to choose what it takes:
    // shown where it went, gone from where it was.
    let (from, to) = match &game.pending {
        Some((from, to, _)) => (from.map(usize::from), Some(*to as usize)),
        None => (None, None),
    };
    let mut men = Vec::new();
    for p in 0..board.len() {
        let (x, y) = at(p);
        hits.points.push((around(x, y, reach), p));
        let side = if to == Some(p) { Some(game.position.to_move) } else { game.position.side_at(p) };
        if let Some(side) = side.filter(|_| from != Some(p)) {
            men.push(Token { place: p as u32, kind: side.index() as u32, at: px(p) });
        }
        if game.selected == Some(p) || to == Some(p) {
            pix.ring(px(p), reach + 0.7, 1.4, PICKED, 1.0);
        } else if lit.contains(&p) {
            let mark = if taking { MARK } else { PICKED };
            pix.ring(px(p), if taking { reach + 0.7 } else { reach * 0.75 }, 1.2, mark, 0.9);
        }
    }
    for m in hits.motion.frame(motion::layout(wood, game.rules.id), &men) {
        pix.piece(Shape::Disc, m.at, reach, colour(Side::BOTH[m.kind as usize]), m.lift, m.alpha);
    }
    if game.human_to_move() {
        pix.aim(px(game.cursor), reach);
    }
    pix.blit(buf);

    for p in 0..board.len() {
        let (x, y) = at(p);
        if lit.contains(&p) {
            ink(buf, x, y, if taking { "✕" } else { "◆" }, MARK, true);
        }
    }
    // The men the last move took.
    if let Some(mv) = &game.last
        && game.selected.is_none()
        && !taking
    {
        for q in mv.taken().filter(|&q| game.position.side_at(q).is_none()) {
            let (x, y) = at(q);
            ink(buf, x, y, "×", MARK, true);
        }
    }

    draw_panel(buf, Rect::new(bx + bw + 3, by, panel_w, bh.max(16)), game);
    // Morabaraba, a living game of southern Africa, is left plain.
    if game.rules.id != "morabaraba" {
        draw_ornament(buf, area, Rect::new(bx, by, bw, bh), bx + bw + 3 + panel_w);
    }
}

/// Ornament after two decorated boards. Round the edge of the wood, the
/// ring of ivory and ebony bars round the merelles board of a games box
/// probably from Granada, 1525 to 1575 (Victoria and Albert Museum
/// 154-1900), straightened. On a terminal larger than the game is made
/// for, in the margins, the four-lobed knot carved at a point of the
/// morris face of the Gokstad board, as Nicolaysen drew it in 1882.
fn draw_ornament(buf: &mut Buffer, area: Rect, board: Rect, panel_end: u16) {
    // The ring's ebony bars: the ivory between them is the wood.
    let ebony = ornament::dim(BLACK, WOOD, 0.55);
    ornament::rim(buf, board, ebony, 2, |x, _| x == 0, |_, y| y % 2 == 0);
    if !ornament::roomy(area) {
        return;
    }
    let carved = ornament::dim(WOOD, BG, 0.5);
    let left = Rect::new(area.x, board.y, board.x - area.x, board.height);
    let right = Rect::new(panel_end, board.y, area.right().saturating_sub(panel_end), board.height);
    for column in [left, right] {
        ornament::stack(buf, column, 19, 19, |_, x, y| knot(x, y).then_some(carved));
    }
}

/// The four-lobed knot, 19 dots across: four loops round a centre, each
/// crossing its neighbours.
fn knot(x: i32, y: i32) -> bool {
    [(0, -4), (4, 0), (0, 4), (-4, 0)].iter().any(|&(cx, cy)| {
        let d = (((x - cx).pow(2) + (y - cy).pow(2)) as f32).sqrt();
        (d - 4.5).abs() < 0.7
    })
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    put(buf, x, y, "MORRIS", Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    y += 1;
    for line in wrap(game.rules.name, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    y += 1;
    let to_move = game.position.to_move;
    let over = matches!(game.phase, Phase::Over { .. });
    for side in Side::BOTH {
        let who = match game.player(side) {
            Player::Human => "you".to_string(),
            Player::Computer(s) => format!("computer, {}", s.name()),
        };
        let active = side == to_move && !over;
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
        put(buf, x + 4, y, &format!("{} ({who})", side.name()), style);
        y += 1;
        let i = side.index();
        let hand = game.position.hand[i] as usize;
        let on = game.position.men[i].count_ones();
        let mut tray = format!("    {on} on the board");
        if hand > 0 {
            tray.push_str(&format!(", {hand} to enter"));
        }
        put(buf, x, y, &tray, Style::new().fg(DIM).bg(BG));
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
                Some(Outcome::Won(Side::White, _)) => "WHITE WINS",
                Some(Outcome::Won(Side::Black, _)) => "BLACK WINS",
                _ => "A DRAW",
            };
            put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
        Phase::Turn => {}
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &[
            "Arrows: move the cursor",
            "Enter: enter, pick up, put down",
            "Esc: let go   Mouse: click",
            "F1: help   Q: quit",
        ]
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
        title: "MORRIS",
        subtitle: "Three, Six, Nine and Twelve Men's Morris: the mill games.",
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
        // The help is 84 columns wide with 3 on each side. Only a single
        // word, a web address, may be wider (the help runs it on).
        for line in HELP.lines() {
            let word = !line.trim().contains(' ');
            assert!(line.chars().count() <= 78 || word, "too wide: {line}");
        }
    }

    /// A person's turn drawn: a man picked up, where it may go lit.
    #[test]
    fn a_picked_man_lights_its_points() {
        use crate::app::{Game, Player, Rng};
        let mut game = Game::new(Rules::nine_modern(), [Player::Human, Player::Human], Rng::new(1));
        let b = game.board.clone();
        let at = |n: &str| (0..b.len()).find(|&p| b.name(p) == n).unwrap();
        game.position.hand = [0, 0];
        game.position.men = [
            1 << at("d2") | 1 << at("a1") | 1 << at("g7") | 1 << at("a4"),
            1 << at("d6") | 1 << at("a7") | 1 << at("g1"),
        ];
        game.pick(at("d2"));
        let area = Rect::new(0, 0, 100, 30);
        let mut buf = Buffer::empty(area);
        draw_game(&mut buf, area, &game, &mut Hits::default());
        let text: String =
            (0..30).map(|y| (0..100).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect();
        assert_eq!(text.matches('◆').count(), 4, "d2 may go to d1, d3, b2, f2");
    }
}
