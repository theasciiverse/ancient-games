//! Drawing: the eight-pointed star on dark wood (the kewai on a ring, each
//! joined to its neighbours and by a spoke to the pūtahi), the white and
//! black men, the cursor and the men that may move, a side panel, the menu
//! and the help.

use crate::app::{Game, Phase, name};
use crate::rules::{CENTRE, POINTS, Rules, Side};
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::look::{Material, Pix, Shape, around, mid};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::player::Player;
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const WOOD: Color = Color::Rgb(92, 58, 34);
const LINE: Color = Color::Rgb(196, 150, 96);
const WHITE: Color = Color::Rgb(246, 242, 230);
const BLACK: Color = Color::Rgb(16, 14, 12);
const RING: Color = Color::Rgb(150, 112, 70);
const HOLLOW: Color = Color::Rgb(44, 26, 15);

/// Where each point was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub points: Vec<(Rect, usize)>,
    /// Where each point was drawn, for the cursor keys.
    pub at: [(i32, i32); POINTS],
    motion: Motion,
}

/// Where each point stands on the screen: the kewai on an ellipse twice
/// as wide as tall (so the diagonal spokes look diagonal), the pūtahi in
/// the middle.
pub fn layout(cx: u16, cy: u16, r: u16) -> [(i32, i32); POINTS] {
    let mut at = [(cx as i32, cy as i32); POINTS];
    for (k, point) in at.iter_mut().take(8).enumerate() {
        let a = (k as f64 * 45.0 - 90.0).to_radians();
        *point = (
            cx as i32 + (2.0 * r as f64 * a.cos()).round() as i32,
            cy as i32 + (r as f64 * a.sin()).round() as i32,
        );
    }
    at
}

fn colour(side: Side) -> Color {
    match side {
        Side::White => WHITE,
        Side::Black => BLACK,
    }
}

/// The size of the board for `area`: the ellipse's height in rows from the
/// middle, a man's reach in pixels, and the board's width and height, with
/// room round the ring for the men.
fn size(area: Rect) -> (u16, f32, u16, u16) {
    let most = area.height.saturating_sub(8).min(60) / 2;
    let of = |r: u16| {
        let reach = (r as f32 * 0.3).clamp(1.5, 6.5);
        let (across, down) = (reach.ceil() as u16 + 3, (reach / 2.0).ceil() as u16 + 1);
        (r, reach, 4 * r + 1 + 2 * across, 2 * r + 1 + 2 * down)
    };
    (4..=most.max(4))
        .rev()
        .map(of)
        .find(|&(_, _, w, h)| w + 3 + PANEL <= area.width && h + 2 <= area.height)
        .unwrap_or(of(4))
}

const PANEL: u16 = 34;

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.points.clear();
    let (r, reach, bw, bh) = size(area);
    let panel_w = PANEL;
    let total = bw + 3 + panel_w;
    let bx = area.x + area.width.saturating_sub(total) / 2;
    let by = area.y + area.height.saturating_sub(bh) / 2;
    let wood = Rect::new(bx, by, bw, bh);
    let mut pix = Pix::new(area);
    pix.board(wood, Material::Wood, WOOD);
    let at = layout(bx + bw / 2, by + bh / 2, r);
    hits.at = at;
    let px = |p: usize| mid(at[p].0 as u16, at[p].1 as u16);

    // The ring through the kewai, and the lines to the pūtahi.
    pix.oval(px(CENTRE), (2.0 * r as f32, 2.0 * r as f32), 0.9, RING, 0.7);
    for p in 0..8 {
        pix.rule(px(CENTRE), px(p), LINE, 0.8);
    }
    if let Some(mv) = &game.last {
        pix.ring(px(mv.to as usize), reach + 0.9, 1.0, AMBER, 0.45);
    }
    let movable = game.movable();
    let mut men = Vec::new();
    for p in 0..POINTS {
        let (x, y) = (at[p].0 as u16, at[p].1 as u16);
        hits.points.push((around(x, y, reach), p));
        match game.position.at[p] {
            Some(side) => {
                if movable.contains(&p) {
                    pix.ring(px(p), reach + 0.7, 1.4, AMBER, 0.9);
                }
                men.push(Token { place: p as u32, kind: side.index() as u32, at: px(p) });
            }
            None => pix.hollow(px(p), reach * 0.7, HOLLOW),
        }
    }
    for m in hits.motion.frame(motion::layout(wood, game.rules.id), &men) {
        pix.piece(Shape::Stone, m.at, reach, colour(Side::BOTH[m.kind as usize]), m.lift, m.alpha);
    }
    if game.human_to_move() {
        pix.aim(px(game.cursor), reach);
    }
    pix.blit(buf);

    draw_panel(buf, Rect::new(bx + bw + 3, by, panel_w, bh.max(16)), game);
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    put(buf, x, y, "MŪ TŌRERE", Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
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
        let colour = match side {
            Side::White => WHITE,
            Side::Black => Color::Rgb(110, 100, 92),
        };
        put(buf, x + 2, y, "●", Style::new().fg(colour).bg(BG));
        put(buf, x + 4, y, &format!("{} ({who})", side.name()), style);
        y += 1;
    }
    y += 1;
    let empty = format!("Empty: {}", name(game.position.empty()));
    put(buf, x, y, &empty, Style::new().fg(DIM).bg(BG));
    y += 2;
    for line in wrap(&game.message, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    if let Phase::Over { winner } = &game.phase {
        let result = match winner {
            Some(Side::White) => "WHITE WINS",
            Some(Side::Black) => "BLACK WINS",
            None => "A DRAW",
        };
        put(buf, x, y + 1, result, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human_to_move() {
        &["Arrows: move the cursor", "Enter: move that man", "Mouse: click a man", "F1: help   Q: quit"]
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
        title: "MŪ TŌRERE",
        subtitle: "The Māori game of the eight-pointed star.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["White", "Black"],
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
}
