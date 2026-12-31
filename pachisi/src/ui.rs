//! Drawing: the cross of cloth, its castles, the men of the four colours,
//! the middle with the men still to enter and those home, the cowries or
//! dice as they fell, the throws still to use, a side panel, the menu and
//! the help.

use crate::app::{Game, Phase};
use crate::rules::{COLOURS, HOME, READY, Rules, TEAMS, Throws, cell, loop_square};
use ancient_core::ornament;
use ancient_core::draw::{AMBER, BG, DIM, TEXT, fill, put, wrap};
use ancient_core::player::Player;
use ancient_core::look::{Material, Pix, Shape, ink, middle};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::shell::{self, Help, Menu};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const CLOTH: Color = Color::Rgb(206, 186, 146);
const CASTLE: Color = Color::Rgb(176, 120, 84);
const MIDDLE: Color = Color::Rgb(120, 42, 34);
const LIT: Color = Color::Rgb(236, 220, 170);
const PICKED: Color = Color::Rgb(255, 200, 90);
const MARK: Color = Color::Rgb(30, 90, 160);

pub fn colour(c: usize) -> Color {
    [Color::Rgb(196, 32, 24), Color::Rgb(196, 140, 0), Color::Rgb(18, 16, 14), Color::Rgb(24, 128, 52)][c]
}

/// Where each cell was drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    pub cells: Vec<(Rect, (u8, u8))>,
    motion: Motion,
}

const PANEL: u16 = 37;

/// A cell's width and height: three columns by one row on the screen the
/// game is made for, larger on a larger one (`2s + 1` by `s`).
fn cell_size(area: Rect) -> (u16, u16) {
    let by_height = area.height.saturating_sub(1) / 19;
    let by_width = (area.width.saturating_sub(PANEL + 3) / 19).saturating_sub(1) / 2;
    let s = by_height.min(by_width).clamp(1, 4);
    (2 * s + 1, s)
}

fn on_cross(r: u8, c: u8) -> bool {
    (8..=10).contains(&r) || (8..=10).contains(&c)
}

pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.cells.clear();
    let rules = &game.rules;
    let p = &game.position;
    let (cw, ch) = cell_size(area);
    let bw = 19 * cw;
    let bh = 19 * ch;
    let total = bw + 3 + PANEL;
    let bx = area.x + area.width.saturating_sub(total) / 2;
    let by = area.y + area.height.saturating_sub(bh + 1) / 2;
    let lit = game.lit();
    let moving = game.moving();
    let selected = game.selected.map(|s| cell(moving, s));
    let last_to = game.last.as_ref().map(|m| cell(m.colour as usize, m.to));

    // What stands on each cell: (colour, count) for each colour there.
    let mut men = std::collections::HashMap::<(u8, u8), Vec<(usize, u8)>>::new();
    for c in 0..4 {
        for &s in &p.men[c] {
            if s == 0 || s == HOME || s == READY {
                continue;
            }
            let at = cell(c, s);
            let list = men.entry(at).or_default();
            match list.iter_mut().find(|(k, _)| *k == c) {
                Some((_, n)) => *n += 1,
                None => list.push((c, 1)),
            }
        }
    }
    let mut pix = Pix::new(area);
    let mut chips = Vec::new();
    let reach = (ch as f32 * 0.86).max(1.25);
    for r in 0..19u8 {
        for c in 0..19u8 {
            if !on_cross(r, c) {
                continue;
            }
            let x = bx + c as u16 * cw;
            let y = by + r as u16 * ch;
            let rect = Rect::new(x, y, cw, ch);
            hits.cells.push((rect, (r, c)));
            let centre = (8..=10).contains(&r) && (8..=10).contains(&c);
            let castle = !centre && (0..68).any(|sq| rules.castle(sq) && cell(0, loop_step(sq)) == (r, c));
            let mut bg = if centre {
                MIDDLE
            } else if castle {
                CASTLE
            } else if (r as u16 + c as u16).is_multiple_of(2) {
                CLOTH
            } else {
                Color::Rgb(198, 178, 138)
            };
            if lit.contains(&(r, c)) {
                bg = LIT;
            }
            if selected == Some((r, c)) {
                bg = PICKED;
            }
            pix.surface(rect, Material::Cloth, bg);
            // A hem where the cloth ends.
            let (l, t) = (x as f32 + 0.5, y as f32 * 2.0 + 0.5);
            let (e, b) = (l + cw as f32 - 1.0, t + ch as f32 * 2.0 - 1.0);
            let cloth = |dr: i8, dc: i8| {
                let (r, c) = (r as i8 + dr, c as i8 + dc);
                (0..19).contains(&r) && (0..19).contains(&c) && on_cross(r as u8, c as u8)
            };
            let (light, dark) = (Color::Rgb(255, 250, 230), Color::Rgb(40, 24, 12));
            for (edge, from, to, tint, alpha) in [
                (cloth(-1, 0), (l, t), (e, t), light, 0.35),
                (cloth(0, -1), (l, t), (l, b), light, 0.35),
                (cloth(1, 0), (l, b), (e, b), dark, 0.3),
                (cloth(0, 1), (e, t), (e, b), dark, 0.3),
            ] {
                if !edge {
                    pix.stroke(from, to, 1.0, tint, alpha);
                }
            }
            if centre {
                continue;
            }
            if last_to == Some((r, c)) && game.selected.is_none() {
                pix.wash(rect, PICKED, 0.75);
            }
            // The men: one chip for a colour, side by side when two or more
            // colours share a castle.
            let at = middle(rect);
            let list = men.get(&(r, c)).map_or(&[][..], |l| &l[..]);
            for (i, &(k, _)) in list.iter().take(3).enumerate() {
                let off = (i as f32 - (list.len().min(3) - 1) as f32 / 2.0) * reach * 0.9;
                chips.push(Token { place: (r as u32 * 19 + c as u32) * 4 + i as u32, kind: k as u32, at: (at.0 + off, at.1) });
            }
        }
    }
    let cross = Rect::new(bx, by, bw, bh);
    for m in hits.motion.frame(motion::layout(cross, rules.id), &chips) {
        pix.piece(Shape::Stone, m.at, reach, colour(m.kind as usize), m.lift, m.alpha);
    }
    pix.blit(buf);
    for r in 0..19u8 {
        for c in 0..19u8 {
            if !on_cross(r, c) || ((8..=10).contains(&r) && (8..=10).contains(&c)) {
                continue;
            }
            let (mx, my) = (bx + c as u16 * cw + cw / 2, by + r as u16 * ch + ch / 2);
            match men.get(&(r, c)) {
                Some(list) if list.len() == 1 && list[0].1 > 1 => ink(buf, mx, my, &list[0].1.to_string(), Color::Rgb(255, 250, 236), true),
                Some(_) => {}
                None if lit.contains(&(r, c)) => ink(buf, mx, my, "◆", MARK, true),
                None if (0..68).any(|sq| rules.castle(sq) && cell(0, loop_step(sq)) == (r, c)) => ink(buf, mx, my, "✕", MIDDLE, false),
                None => {}
            }
        }
    }
    // The middle: each colour's men home on its own side; on the very
    // middle the men of the colour moving that still wait to come out.
    for c in 0..4 {
        let home = p.men[c].iter().filter(|&&s| s == HOME).count();
        let (r, k) = cell(c, 1);
        let toward = |v: u8| (9 + (v as i8 - 9).signum()) as u8;
        let (r, k) = (toward(r), toward(k));
        if home > 0 {
            put(buf, bx + k as u16 * cw + cw / 2 - 1, by + r as u16 * ch + ch / 2, &format!("⌂{home}"), Style::new().fg(bright(c)).bg(MIDDLE).add_modifier(Modifier::BOLD));
        }
    }
    let waiting = p.men[moving].iter().filter(|&&s| s == 0 || s == READY).count();
    let mid_bg = if lit.contains(&(9, 9)) { LIT } else if selected == Some((9, 9)) { PICKED } else { MIDDLE };
    if waiting > 0 {
        fill(buf, Rect::new(bx + 9 * cw, by + 9 * ch, cw, ch), mid_bg);
        put(buf, bx + 9 * cw + cw / 2 - 1, by + 9 * ch + ch / 2, &format!("○{waiting}"), Style::new().fg(if mid_bg == MIDDLE { bright(moving) } else { colour(moving) }).bg(mid_bg).add_modifier(Modifier::BOLD));
    }
    if game.human() && game.phase == Phase::Playing {
        let (r, c) = game.cursor;
        let x = bx + c as u16 * cw;
        let style = Style::new().fg(MARK).add_modifier(Modifier::BOLD);
        put(buf, x.saturating_sub(1), by + r as u16 * ch + ch / 2, "▶", style);
    }
    let panel_h = (bh + 1).max(20).min(area.height);
    let panel = Rect::new(bx + bw + 3, by, PANEL, panel_h);
    draw_panel(buf, panel, game);
    // The cowries or the dice as they fell: in the corner of the cross
    // next to the panel, or on a larger terminal, where the corners have
    // their flowers, in the panel above the keys.
    let floor = if ornament::roomy(area) {
        Rect::new(panel.x, panel.bottom().saturating_sub(12), 24, 8)
    } else {
        Rect::new(bx + 11 * cw + 1, by, 8 * cw - 1, 8 * ch)
    };
    draw_throw(buf, floor.intersection(area), game);

    // On a terminal larger than the game is made for, in the four corners
    // beside the cross (clear of the cursor's column), the flower at the
    // centre of the board in "Maharaja Sovan Singh playing pachisi",
    // Udaipur, about 1868 (Metropolitan Museum of Art 2019.123).
    if ornament::roomy(area) {
        for (r, c) in [(0, 0), (0, 11), (11, 0), (11, 11)] {
            let corner = Rect::new(bx + c * cw, by + r * ch, 8 * cw - 1, 8 * ch);
            draw_flower(buf, corner.intersection(area));
        }
    }
}

/// The colours of the men as they read on the dark middle.
fn bright(c: usize) -> Color {
    [Color::Rgb(255, 128, 104), Color::Rgb(246, 194, 60), Color::Rgb(226, 214, 200), Color::Rgb(122, 214, 132)][c]
}

/// What was thrown: six cowries in two rows, those mouth up with their
/// slit, or the long dice with the face that came up.
fn draw_throw(buf: &mut Buffer, floor: Rect, game: &Game) {
    let falling = matches!(game.phase, Phase::Throwing { .. });
    if game.fallen.is_empty() || matches!(game.phase, Phase::ToThrow) || floor.width < 21 || floor.height < 7 {
        return;
    }
    let mut pix = Pix::new(floor);
    let mut faces = Vec::new();
    if game.rules.throws == Throws::LongDice {
        for (i, t) in game.fallen.iter().take(3).enumerate() {
            let r = Rect::new(floor.x + 2 + i as u16 % 2 * 3, floor.y + 1 + i as u16 * 2, 15, 1);
            pix.die(r, Color::Rgb(238, 226, 198));
            faces.push((r, t.shows));
        }
    } else {
        let up = game.fallen.first().map_or(0, |t| t.shows);
        for i in 0..6u8 {
            // Not quite in line, as thrown things lie.
            let (dx, dy) = [(0.0, 0.5), (0.4, 0.0), (0.0, 0.8), (0.5, 0.0), (0.0, 0.6), (0.3, 0.2)][i as usize];
            let at = (floor.x as f32 + 4.0 + (i % 3) as f32 * 7.0 + dx, floor.y as f32 * 2.0 + 4.0 + (i / 3) as f32 * 7.0 + dy);
            pix.cowrie(at, 2.9, !falling && i < up);
        }
    }
    pix.blit(buf);
    for (r, n) in faces {
        if !falling {
            let text = vec!["●"; n as usize].join(" ");
            ink(buf, r.x + (r.width - (2 * n as u16).saturating_sub(1).min(r.width)) / 2, r.y, &text, Color::Rgb(40, 28, 20), false);
        }
    }
}

/// The flower: eight long pointed petals, eight short ones between them,
/// a ring at the middle.
fn draw_flower(buf: &mut Buffer, area: Rect) {
    let white = ornament::dim(LIT, BG, 0.6);
    let (cx, cy) = (area.width as i32, area.height as i32 * 2);
    // Up to 22 dots, so the flower stays behind the play.
    let r = (cx.min(cy) - 2).min(22) as f32;
    if r < 8.0 {
        return;
    }
    ornament::paint(buf, area, white, |x, y| {
        let (x, y) = ((x - cx) as f32, (y - cy) as f32);
        let d = (x * x + y * y).sqrt();
        let step = std::f32::consts::TAU / 16.0;
        let angle = x.atan2(-y).rem_euclid(std::f32::consts::TAU);
        let k = ((angle + step / 2.0) / step) as usize % 16;
        let off = angle - k as f32 * step;
        let (along, across) = (d * off.cos(), d * off.sin());
        // Long petals on the even spokes, short ones on the odd.
        let (from, to, width) = if k % 2 == 0 { (0.2, 1.0, 0.13) } else { (0.55, 0.85, 0.09) };
        let (mid, half) = (r * (from + to) / 2.0, r * (to - from) / 2.0);
        let u = (along - mid) / half;
        let petal = u * u + (across / (r * width)).powi(2) <= 1.0;
        let ring = (d - r * 0.12).abs() < 0.6;
        petal || ring
    });
}

/// Red's step for loop square `sq`.
fn loop_step(sq: u8) -> u8 {
    (8..=75).find(|&t| loop_square(0, t) == Some(sq)).unwrap_or(8)
}

fn draw_panel(buf: &mut Buffer, panel: Rect, game: &Game) {
    let mut y = panel.y;
    let x = panel.x;
    let title = if game.rules.throws == Throws::LongDice { "CHAUPAR" } else { "PACHISI" };
    put(buf, x, y, title, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    y += 1;
    for line in wrap(game.rules.name, panel.width as usize) {
        put(buf, x, y, &line, Style::new().fg(DIM).bg(BG));
        y += 1;
    }
    let over = matches!(game.phase, Phase::Over { .. });
    let p = &game.position;
    for t in 0..2 {
        let who = match game.players[t] {
            Player::Human => "you".to_string(),
            Player::Computer(s) => format!("computer, {}", s.name()),
        };
        put(buf, x, y, &format!("{} ({who})", TEAMS[t]), Style::new().fg(TEXT).bg(BG));
        y += 1;
        for c in [t, t + 2] {
            let active = c == p.to_move && !over;
            let style = if active { Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD) } else { Style::new().fg(DIM).bg(BG) };
            let waiting = p.men[c].iter().filter(|&&s| s == 0 || s == READY).count();
            let home = p.men[c].iter().filter(|&&s| s == HOME).count();
            put(buf, x, y, if active { "▶" } else { " " }, style);
            put(buf, x + 2, y, "●", Style::new().fg(bright(c)).bg(BG).add_modifier(Modifier::BOLD));
            put(buf, x + 4, y, &format!("{:<7}{waiting} to enter, {home} home", COLOURS[c]), style);
            y += 1;
        }
    }
    y += 1;
    // The throw as it fell, and the throws to use.
    if !game.fallen.is_empty() && !matches!(game.phase, Phase::ToThrow) || !game.turn.throws.is_empty() {
        let falling = matches!(game.phase, Phase::Throwing { .. });
        let fell = if falling {
            "...".to_string()
        } else if game.rules.throws == Throws::LongDice {
            game.fallen.iter().map(|t| format!("[{}]", t.shows)).collect::<Vec<_>>().join(" ")
        } else {
            let up = game.fallen.first().map_or(0, |t| t.shows);
            (0..6).map(|i| if i < up { "◉" } else { "◯" }).collect::<Vec<_>>().join("")
        };
        put(buf, x, y, &format!("Thrown: {fell}"), Style::new().fg(TEXT).bg(BG));
        y += 1;
        let toks = game.tokens();
        if !toks.is_empty() && !falling {
            let list: Vec<String> = toks.iter().map(|t| if t.enters && game.rules.throws != Throws::LongDice { "1*".to_string() } else { t.value.to_string() }).collect();
            put(buf, x, y, &format!("To use: {}", list.join(" ")), Style::new().fg(AMBER).bg(BG));
        }
        y += 1;
    }
    y += 1;
    for line in wrap(&game.message, panel.width as usize).into_iter().take(4) {
        put(buf, x, y, &line, Style::new().fg(TEXT).bg(BG));
        y += 1;
    }
    if let Phase::Over { winner } = game.phase {
        put(buf, x, y, &format!("{} WIN", TEAMS[winner].to_uppercase()), Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
    }
    let keys: &[&str] = if over {
        &["Enter: play again", "M: menu   F1: help   Q: quit"]
    } else if game.human() && game.phase == Phase::ToThrow {
        &["Enter or Space: throw", "M: menu   F1: help   Q: quit"]
    } else if game.human() && game.phase == Phase::Playing {
        &["Arrows, Enter: pick up, put down", "Esc: let go   P: leave the rest", "Mouse: click   F1: help   Q: quit"]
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
        title: "PACHISI AND CHAUPAR",
        subtitle: "The cross-shaped race games of India, for two partnerships.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["Red and Black, who begin", "Yellow and Green"],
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
