//! Drawing: the board after the one from the royal tombs of Ur (lapis
//! lazuli, shell and red limestone), the pieces with their five dots, the
//! throwing lots, the menu and the help.

use crate::app::{Game, Phase};
use ancient_core::draw::{AMBER, BG, DIM, TEXT, centre, fill, put};
use ancient_core::ornament;
use ancient_core::look::{Material, Pix, Shape, ink, middle, shade, snap};
use ancient_core::motion::{self, Motion, Token};
use ancient_core::shell::{self, Help, Menu};
use ancient_core::player::Player;
use crate::rules::{Board, Lots, ROWS, Rules, START, Side, TABLET_TAGS};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

const LAPIS: Color = Color::Rgb(28, 52, 120);
const LAPIS_DARK: Color = Color::Rgb(16, 30, 74);
const SHELL: Color = Color::Rgb(214, 198, 160);
const SHELL_SHADE: Color = Color::Rgb(176, 158, 120);
const CARNELIAN: Color = Color::Rgb(178, 52, 40);
const LIGHT_PIECE: Color = Color::Rgb(250, 246, 236);
const DARK_PIECE: Color = Color::Rgb(36, 30, 38);

/// Places from here on are in the trays.
const TRAY: u32 = 1000;

/// Where things were drawn, for mouse clicks.
#[derive(Default, Clone)]
pub struct Hits {
    /// The board square at a grid cell, in screen coordinates.
    pub squares: Vec<(Rect, usize, usize)>,
    motion: Motion,
}

/// The size of one board square for an area: about twice as wide as tall,
/// so squares look square.
fn square_size(area: Rect, board: Board) -> (u16, u16) {
    let cols = board.cols() as u16;
    // The board plus eleven rows: title, names, lots, message and keys.
    let by_height = (area.height.saturating_sub(13) / ROWS as u16).clamp(3, 14);
    let width = (area.width.saturating_sub(2) / cols).clamp(6, 28);
    let h = by_height.min(width.div_ceil(2));
    (width.min(h * 2), h)
}

/// The tray for a side's waiting pieces (`home` false) or finished ones:
/// the gap squares of the Ur board, or four cells each beside the short
/// rows of Twenty Squares.
fn tray_cols(board: Board, home: bool) -> (usize, usize) {
    match (board, home) {
        (Board::Ur, false) => (4, 1),
        (Board::Ur, true) => (5, 1),
        (Board::TwentySquares, false) => (4, 4),
        (Board::TwentySquares, true) => (8, 4),
    }
}




/// Draws the whole game screen.
pub fn draw_game(buf: &mut Buffer, area: Rect, game: &Game, hits: &mut Hits) {
    fill(buf, area, BG);
    hits.squares.clear();

    let board = game.rules.board;
    let home = game.rules.home();
    let (sw, sh) = square_size(area, board);
    let cols = board.cols();
    let board_w = sw * cols as u16 + 2;
    let board_h = sh * ROWS as u16 + 2;
    let bx = area.x + area.width.saturating_sub(board_w) / 2;
    // Three rows above the board, eight below: names, lots, message, keys.
    let top = area.y + area.height.saturating_sub(board_h + 11) / 2;
    let by = top + 3;

    // Title and the far side's name.
    centre(
        buf,
        area,
        top,
        "THE ROYAL GAME OF UR",
        Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD),
    );
    centre(
        buf,
        area,
        top + 1,
        &format!("{} rules", game.rules.name),
        Style::new().fg(DIM).bg(BG),
    );
    side_label(buf, bx, by - 1, game, Side::Dark);

    // The board body: lapis with a dark rim.
    let board_area = Rect::new(bx, by, board_w, board_h);
    let mut pix = Pix::new(area);
    pix.board(board_area, Material::Glaze, LAPIS_DARK);

    let choosing = match &game.phase {
        Phase::Choosing { moves, selected, .. } => Some((moves.as_slice(), *selected)),
        _ => None,
    };

    let mut trays = Vec::new();
    for row in 0..ROWS {
        for col in 0..cols {
            let x = bx + 1 + col as u16 * sw;
            let y = by + 1 + row as u16 * sh;
            let cell = Rect::new(x, y, sw, sh);
            if board.on_board(row, col) {
                draw_square(&mut pix, cell, row, col, board);
                hits.squares.push((cell, row, col));
            } else {
                for home in [false, true] {
                    let (first, span) = tray_cols(board, home);
                    if col == first {
                        let tray = Rect::new(x, y, sw * span as u16, sh);
                        trays.push((tray, row, home));
                    }
                    if (first..first + span).contains(&col) {
                        hits.squares.push((cell, row, first));
                    }
                }
            }
        }
    }

    // The moves to choose from, and the chosen one's target; or where the
    // last move went.
    let place = |side, pos| inner(place_cell(bx, by, sw, sh, board, side, pos));
    let mut target = None;
    if let Some((moves, selected)) = choosing {
        let side = game.to_move();
        for (i, mv) in moves.iter().enumerate() {
            let chosen = i == selected;
            let from = place(side, mv.from);
            pix.wash(from, AMBER, if chosen { 0.4 } else { 0.1 });
            pix.frame(from, AMBER, if chosen { 1.0 } else { 0.5 });
            if chosen {
                pix.frame(place(side, mv.to), AMBER, 1.0);
                target = Some((place(side, mv.to), mv));
            }
        }
    } else if let Some((side, mv)) = game.last {
        pix.frame(place(side, mv.to), AMBER, 0.8);
        pix.frame(place(side, mv.from), AMBER, 0.25);
    }

    // The pieces: on the board, and as small discs in the trays. The
    // tablet's birds are told apart by their tags.
    let reach = (((sw - 1) as f32 - 2.0) / 2.0).min((sh - 1) as f32 - 0.6).max(1.0);
    // How large the pieces in the trays are.
    let mut waiting = 1.35;
    let mut pieces = Vec::new();
    for side in [Side::Light, Side::Dark] {
        let bird = |piece: usize| side.index() as u32 + if game.rules.distinct() { 2 * piece as u32 } else { 0 };
        for (piece, &pos) in game.position.of(side).iter().enumerate() {
            if pos != START && pos != home {
                let (row, col) = board.square(side, pos);
                let at = middle(inner(cell_of(bx, by, sw, sh, row, col)));
                pieces.push(Token { place: (row * 16 + col) as u32, kind: bird(piece), at });
            }
        }
        for at_home in [false, true] {
            let pos = if at_home { home } else { START };
            let tray = place(side, pos);
            let here: Vec<usize> = (0..game.position.of(side).len()).filter(|&i| game.position.of(side)[i] == pos).collect();
            // As many as fit in the tray, in two rows where there is the
            // height; the label gives the count.
            let rows = if tray.height >= 4 { 2 } else { 1 };
            let step = (tray.width / 4).min((tray.height * 2 - 2) / rows as u16).max(3) as usize;
            waiting = step as f32 * 0.45;
            let row = (tray.width as usize / step).max(1);
            let shown = here.len().min(row * rows);
            let x0 = tray.x as f32 + (tray.width as f32 - (step * row) as f32) / 2.0 + step as f32 / 2.0;
            let y0 = tray.y as f32 * 2.0 + step as f32 / 2.0 + if rows == 2 { 0.0 } else { 1.0 };
            for (i, &piece) in here.iter().take(shown).enumerate() {
                let heap = TRAY + side.index() as u32 * 32 + at_home as u32 * 16;
                let at = (x0 + (i % row * step) as f32, y0 + (i / row * step) as f32);
                pieces.push(Token { place: heap + i as u32, kind: bird(piece), at });
            }
        }
    }
    let drawn = hits.motion.frame(motion::layout(board_area, game.rules.id), &pieces);
    for m in &drawn {
        let light = m.kind.is_multiple_of(2);
        let (colour, dot) = if light { (LIGHT_PIECE, DARK_PIECE) } else { (DARK_PIECE, LIGHT_PIECE) };
        if m.place >= TRAY {
            // The dark ones a little paler, to stand out from the lapis.
            let colour = if light { colour } else { shade(colour, 0.22) };
            pix.piece(Shape::Stone, m.at, waiting, colour, m.lift, m.alpha);
            continue;
        }
        if reach < 2.5 && light {
            // So small a light piece is lost on shell: darken its square.
            let (w, h) = (sw - 1, sh - 1);
            let cell = Rect::new((m.at.0 - w as f32 / 2.0).max(0.0).round() as u16, ((m.at.1 - h as f32).max(0.0) / 2.0).round() as u16, w, h);
            pix.wash(cell, LAPIS, 0.75 * m.alpha);
        }
        pix.piece(Shape::Disc, m.at, reach, colour, m.lift, m.alpha);
        if !game.rules.distinct() {
            // Five dots: four round one in the middle.
            // On the smallest board there is room for one.
            let d = reach * 0.45;
            let spots = [(0.0, 0.0), (-d, -d), (d, -d), (-d, d), (d, d)];
            for &(dx, dy) in &spots[..if reach < 2.5 { 1 } else { 5 }] {
                let at = (snap(m.at.0 + dx), snap(m.at.1 + dy - m.lift));
                pix.dot(at, (reach * 0.16).max(0.6), dot, m.alpha);
            }
        }
    }
    pix.blit(buf);
    // The birds' names: in full where they fit, else their tags.
    if game.rules.distinct() {
        for m in &drawn {
            let piece = m.kind as usize / 2;
            let room = if m.place >= TRAY { 2 } else { (reach * 1.8) as usize };
            let label = game.rules.piece_name(piece).filter(|n| n.len() <= room).unwrap_or(TABLET_TAGS[piece]);
            let x = m.at.0 - label.chars().count() as f32 / 2.0;
            let dark = m.kind.is_multiple_of(2);
            let fg = if dark { DARK_PIECE } else { LIGHT_PIECE };
            ink(buf, (x + 0.25).max(0.0) as u16, (m.at.1.max(0.0) / 2.0) as u16, label, fg, true);
        }
    }
    for (tray, row, at_home) in trays {
        let side = if row == 0 { Side::Dark } else { Side::Light };
        let (pos, label) = if at_home { (home, "home") } else { (START, "to go") };
        let tray = inner(tray);
        // Next to each other, so the short words on a narrow board.
        let label = match (tray.width, at_home) {
            (7.., _) => label,
            (_, true) => "in",
            (_, false) => "go",
        };
        let text = format!("{} {label}", game.position.count_at(side, pos));
        let x = tray.x + tray.width.saturating_sub(text.len() as u16) / 2;
        ink(buf, x, tray.y + tray.height / 2 + 1, &text, SHELL_SHADE, false);
    }
    if let Some((cell, mv)) = target {
        let label = if mv.to == home { "home" } else { "here" };
        let x = cell.x + cell.width.saturating_sub(label.len() as u16) / 2;
        put(buf, x, cell.bottom() - 1, label, Style::new().fg(AMBER).bg(LAPIS_DARK));
    }

    side_label(buf, bx, by + board_h, game, Side::Light);

    // The lots and the message under the board.
    let ly = by + board_h + 2;
    draw_lots(buf, area, ly, game);
    centre(
        buf,
        area,
        ly + 4,
        &game.message,
        Style::new().fg(TEXT).bg(BG),
    );
    let keys = match game.phase {
        Phase::Over { .. } => "Enter: play again   M: menu   F1: help   Q: quit",
        Phase::Choosing { can_dare: true, .. } => {
            "D: dare the ox bone   Arrows: choose   Enter: move   F1: help   Q: quit"
        }
        Phase::Choosing { .. } => "Arrows or Tab: choose   Enter: move   F1: help   Q: quit",
        _ if game.human_to_move() => "Space: throw   F1: help   Q: quit",
        _ => "F1: help   Q: quit",
    };
    centre(buf, area, ly + 5, keys, Style::new().fg(DIM).bg(BG));

    // Last, so it only goes where nothing else is.
    draw_rim(buf, board_area);
    draw_margins(buf, area, board_area);
}

/// The board's border after the original in the British Museum: a row of
/// small shell lozenges along the edge (a bead of shell on the short ends).
fn draw_rim(buf: &mut Buffer, board: Rect) {
    let shell = ornament::dim(SHELL, LAPIS_DARK, 0.45);
    // Lozenges three dots wide, three apart.
    let lozenge = |x: i32, y: i32| match y % 4 {
        0 | 3 => x == 2,
        _ => (1..=3).contains(&x),
    };
    ornament::rim(buf, board, shell, 6, lozenge, |_, y| matches!(y % 4, 1 | 2));
}

/// On a terminal larger than the game is made for, the board's rosettes
/// in the margins beside it: eight petals, red and blue in turn, a red
/// centre, as inlaid on the five rosette squares.
fn draw_margins(buf: &mut Buffer, area: Rect, board: Rect) {
    if !ornament::roomy(area) {
        return;
    }
    let red = ornament::dim(CARNELIAN, BG, 0.5);
    let blue = ornament::dim(Color::Rgb(70, 100, 190), BG, 0.5);
    for column in ornament::beside(area, board) {
        // Petals of up to fourteen dots, with two cells free on each side.
        let r = (column.width as i32 - 4).min(14);
        if r < 5 {
            continue;
        }
        let petal = |x, y| ornament::rosette(8, r as f32, x, y);
        // The petals in outline, as incised in the shell; the centre whole.
        ornament::stack(buf, column, 2 * r + 1, 2 * r + 1, |_, x, y| match petal(x, y)? {
            0 => Some(red),
            _ if !ornament::edge(x, y, petal) => None,
            k if k % 2 == 0 => Some(blue),
            _ => Some(red),
        });
    }
}

fn cell_of(bx: u16, by: u16, sw: u16, sh: u16, row: usize, col: usize) -> Rect {
    Rect::new(bx + 1 + col as u16 * sw, by + 1 + row as u16 * sh, sw, sh)
}

/// The screen cell for a path position: a board square, or the side's tray
/// (start in the fifth column, home in the sixth, off the outer rows on
/// both boards).
fn place_cell(bx: u16, by: u16, sw: u16, sh: u16, board: Board, side: Side, pos: u8) -> Rect {
    let own = side.row();
    if pos == START || pos == board.home() {
        let (first, span) = tray_cols(board, pos != START);
        let cell = cell_of(bx, by, sw, sh, own, first);
        Rect::new(cell.x, cell.y, sw * span as u16, sh)
    } else {
        let (row, col) = board.square(side, pos);
        cell_of(bx, by, sw, sh, row, col)
    }
}

fn side_label(buf: &mut Buffer, bx: u16, y: u16, game: &Game, side: Side) {
    let who = match game.player(side) {
        Player::Human => "you".to_string(),
        Player::Computer(s) => format!("computer, {}", s.name()),
    };
    let to_move = game.to_move() == side && !matches!(game.phase, Phase::Over { .. });
    let marker = if to_move { "▶ " } else { "  " };
    let style = if to_move {
        Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(DIM).bg(BG)
    };
    let swatch = match side {
        Side::Light => LIGHT_PIECE,
        Side::Dark => DARK_PIECE,
    };
    put(buf, bx, y, marker, style);
    put(buf, bx + 2, y, "●", Style::new().fg(swatch).bg(SHELL_SHADE));
    let name = format!("{} ({who})", side.name());
    put(buf, bx + 4, y, &name, style);
    // A betting game: the purse, and the pool by the far side's name.
    if game.rules.stakes.is_some() {
        let purse = format!("   purse {}", game.purses[side.index()]);
        put(buf, bx + 4 + name.chars().count() as u16, y, &purse, Style::new().fg(AMBER).bg(BG));
        if side == Side::Dark {
            let pool = format!("pool {}", game.pool);
            let board = game.rules.board;
            let width = (board.cols() as u16) * square_size(buf.area, board).0 + 2;
            let x = bx + width.saturating_sub(pool.len() as u16);
            put(buf, x, y, &pool, Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD));
        }
    }
}

/// A square without the gap on its right and bottom.
fn inner(cell: Rect) -> Rect {
    Rect::new(cell.x, cell.y, cell.width - 1, cell.height - 1)
}

/// A shell square with its inlay: rosettes in carnelian and lapis, the other
/// squares with dot and diamond motifs.
fn draw_square(pix: &mut Pix, cell: Rect, row: usize, col: usize, board: Board) {
    let cell = inner(cell);
    pix.tile(cell, Material::Stone, SHELL);
    let (cx, cy) = middle(cell);
    let r = (cell.width as f32 / 2.0).min(cell.height as f32);
    if board.is_rosette(row, col) {
        // Eight petals, red and blue in turn, round a red middle.
        for k in 0..8 {
            let (s, c) = (std::f32::consts::FRAC_PI_4 * k as f32).sin_cos();
            let at = |d: f32| (cx + d * r * s, cy - d * r * c);
            let colour = if k % 2 == 0 { LAPIS } else { CARNELIAN };
            if r < 6.0 {
                // Too small for petals: a ring of eight sharp dots.
                let (x, y) = at(0.7);
                pix.dot((snap(x), snap(y)), if r < 3.0 { 0.5 } else { 0.75 }, colour, 1.0);
            } else {
                pix.stroke(at(0.38), at(0.74), r * 0.24, colour, 0.95);
            }
        }
        pix.dot((cx, cy), r * 0.2, CARNELIAN, 1.0);
    } else if (row + col) % 2 == 0 {
        // Five dots, as on many of the board's squares, spread with the
        // square.
        let d = r * 0.5;
        for (dx, dy) in [(-d, -d), (d, -d), (-d, d), (d, d)] {
            pix.dot((cx + dx, cy + dy), (r * 0.17).max(0.6), LAPIS, 0.9);
        }
        pix.dot((cx, cy), (r * 0.17).max(0.6), CARNELIAN, 0.95);
    } else {
        // A lozenge in outline round a dot.
        let d = r * 0.6;
        let points = [(0.0, -d), (d, 0.0), (0.0, d), (-d, 0.0)];
        for i in 0..4 {
            let (a, b) = (points[i], points[(i + 1) % 4]);
            pix.stroke((cx + a.0, cy + a.1), (cx + b.0, cy + b.1), (r * 0.16).max(0.8), CARNELIAN, 0.85);
        }
        pix.dot((cx, cy), (r * 0.15).max(0.55), LAPIS, 0.9);
    }
}

/// The throwing lots: little pyramids, the marked tip white when up; or the
/// tablet's two knucklebones.
fn draw_lots(buf: &mut Buffer, area: Rect, y: u16, game: &Game) {
    if game.rules.lots == Lots::Astragals {
        draw_bones(buf, area, y, game);
        return;
    }
    let n = game.lots.len() as u16;
    let width = n * 6 + 8;
    let x0 = area.x + area.width.saturating_sub(width) / 2;
    let tumbling = matches!(game.phase, Phase::Throwing { .. });
    let thrown = !matches!(game.phase, Phase::ToThrow) || tumbling;
    let mut pix = Pix::new(Rect::new(x0, y, n * 6, 3).intersection(area));
    for (i, &marked) in game.lots.iter().enumerate() {
        let tip = if thrown && marked { LIGHT_PIECE } else { shade(SHELL_SHADE, -0.55) };
        pix.pyramid(x0 + i as u16 * 6, y, SHELL_SHADE, Some(tip));
    }
    pix.blit(buf);
    let result = match &game.phase {
        Phase::Throwing { .. } => "...".to_string(),
        Phase::ToThrow => "".to_string(),
        _ => {
            let throw = game.shown;
            if throw.again {
                format!("= {}, again", throw.moves)
            } else {
                format!("= {}", throw.moves)
            }
        }
    };
    put(
        buf,
        x0 + n * 6 + 1,
        y + 1,
        &result,
        Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD),
    );
}

/// The sheep and ox knucklebones: the sheep bone's face, and the ox bone's
/// answer when it has been dared.
fn draw_bones(buf: &mut Buffer, area: Rect, y: u16, game: &Game) {
    let x0 = area.x + area.width.saturating_sub(44) / 2;
    let bone = Style::new().fg(BG).bg(SHELL);
    let label = Style::new().fg(DIM).bg(BG);
    let tumbling = matches!(game.phase, Phase::Throwing { .. });
    let sheep = if matches!(game.phase, Phase::ToThrow) {
        "  ".to_string()
    } else {
        format!("{}", game.sheep)
    };
    put(buf, x0, y, "sheep", label);
    put(buf, x0, y + 1, &format!(" ({sheep:^3}) "), bone);
    let daring = matches!(game.phase, Phase::Daring { .. });
    let ox = match game.ox {
        None => "   ".to_string(),
        Some(true) => "yes".to_string(),
        Some(false) => "no".to_string(),
    };
    let ox_style = if game.ox.is_some() || daring {
        Style::new().fg(BG).bg(SHELL_SHADE).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(DIM).bg(LAPIS_DARK)
    };
    put(buf, x0 + 12, y, "ox", label);
    put(buf, x0 + 12, y + 1, &format!(" ( {ox:^3} ) "), ox_style);
    let result = match &game.phase {
        _ if tumbling || daring => "...".to_string(),
        Phase::ToThrow => String::new(),
        _ => format!("= {}", game.shown.moves),
    };
    put(
        buf,
        x0 + 26,
        y + 1,
        &result,
        Style::new().fg(AMBER).bg(BG).add_modifier(Modifier::BOLD),
    );
}

/// The menu's text.
pub fn menu(rules: &[Rules], chosen: usize) -> Menu<'_> {
    Menu {
        title: "THE ROYAL GAME OF UR",
        subtitle: "Ur, Mesopotamia, about 2600 BC. Rules from a Babylonian tablet of 177 BC.",
        rules: rules.iter().map(|r| r.name).collect(),
        source: rules[chosen].source,
        sides: ["Light (near side)", "Dark (far side)"],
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
mod tests {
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
