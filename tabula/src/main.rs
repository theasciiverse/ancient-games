//! Tabula, part of Ancient Games: the Roman game of tables, ancestor of
//! backgammon.
//!
//! Run: `cargo run --release -p tabula [-- --seed N] [--demo]
//! [--quit-after SECONDS]` (`RUST_LOG=debug ... 2>tabula.log` for a
//! session log).

mod ai;
mod app;
mod examples;
mod rules;
mod ui;

use ancient_core::capture;
use ancient_core::player::{Player, Strength};
use ancient_core::rng::Rng;
use ancient_core::shell::{self, Program, Setup};
use app::{Game, Phase};
use log::{debug, info};
use ratatui::crossterm::event::KeyCode;
use rules::Rules;
use std::io;
use std::time::{Duration, Instant};

enum Screen {
    Menu { row: usize },
    Playing,
}

struct App {
    rules: Vec<Rules>,
    setup: Setup,
    screen: Screen,
    game: Option<Game>,
    help: bool,
    help_lines: Vec<shell::Help>,
    help_scroll: usize,
    demo: bool,
    hits: ui::Hits,
    rng: Rng,
    quit: bool,
    demo_restart: Option<Instant>,
}

impl App {
    fn new(seed: u64, demo: bool) -> App {
        App {
            rules: Rules::all(),
            // Tabula, the person as White, who throws first.
            setup: Setup { rules: 0, opponent: 1, side: 0 },
            screen: Screen::Menu { row: 3 },
            game: None,
            help: false,
            help_lines: Vec::new(),
            help_scroll: 0,
            demo,
            hits: ui::Hits::default(),
            rng: Rng::new(seed),
            quit: false,
            demo_restart: None,
        }
    }

    fn start(&mut self) {
        let players = if self.demo {
            [Player::Computer(Strength::Normal), Player::Computer(Strength::Hard)]
        } else {
            self.setup.players()
        };
        let rng = Rng::new(self.rng.next());
        self.game = Some(Game::new(self.rules[self.setup.rules].clone(), players, rng));
        self.screen = Screen::Playing;
    }
}

impl Program for App {
    fn key(&mut self, code: KeyCode, now: Instant) {
        debug!("key {code:?}");
        if self.help {
            match code {
                KeyCode::Esc | KeyCode::F(1) | KeyCode::Char('?') => self.help = false,
                KeyCode::Char('q') | KeyCode::Char('Q') => self.quit = true,
                _ => {
                    shell::help_key(code, &mut self.help_scroll);
                }
            }
            return;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Char('Q') => return self.quit = true,
            KeyCode::F(1) | KeyCode::Char('?') => {
                // The rulebook chapter, opened at the rule set in play.
                (self.help_lines, self.help_scroll) = ui::help(&self.rules[self.setup.rules]);
                return self.help = true;
            }
            _ => {}
        }
        match &mut self.screen {
            Screen::Menu { row } => {
                if shell::menu_key(&mut self.setup, row, self.rules.len(), code) {
                    self.start();
                }
            }
            Screen::Playing => {
                let Some(game) = self.game.as_mut() else {
                    return;
                };
                if matches!(game.phase, Phase::Over { .. }) {
                    match code {
                        KeyCode::Enter | KeyCode::Char(' ') => self.start(),
                        KeyCode::Char('m') | KeyCode::Char('M') | KeyCode::Esc => self.screen = Screen::Menu { row: 3 },
                        _ => {}
                    }
                    return;
                }
                let dir = match code {
                    KeyCode::Up => Some((0, -1)),
                    KeyCode::Down => Some((0, 1)),
                    KeyCode::Left => Some((-1, 0)),
                    KeyCode::Right => Some((1, 0)),
                    _ => None,
                };
                if let Some(d) = dir {
                    if let Some(s) = self.hits.neighbour(game.cursor, d) {
                        game.cursor = s;
                    }
                    return;
                }
                match code {
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        let at = game.cursor;
                        game.act(at, now);
                    }
                    KeyCode::Esc => game.cancel(),
                    KeyCode::Char('m') | KeyCode::Char('M') => self.screen = Screen::Menu { row: 3 },
                    _ => {}
                }
            }
        }
    }

    /// A left click: throw, pick a man up, or move it.
    fn click(&mut self, x: u16, y: u16, now: Instant) {
        debug!("click {x},{y}");
        if self.help || !matches!(self.screen, Screen::Playing) {
            return;
        }
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let spot = self.hits.spots.iter().find(|(r, _)| r.contains((x, y).into())).map(|&(_, p)| p);
        match spot {
            Some(p) => game.act(p, now),
            None if game.phase == Phase::ToThrow => game.act(0, now),
            None => {}
        }
    }

    fn tick(&mut self, now: Instant) {
        if self.help {
            return;
        }
        if let (Screen::Playing, Some(game)) = (&self.screen, self.game.as_mut()) {
            game.tick(now);
            if self.demo && matches!(game.phase, Phase::Over { .. }) {
                match self.demo_restart {
                    None => self.demo_restart = Some(now + Duration::from_secs(4)),
                    Some(at) if now >= at => {
                        self.demo_restart = None;
                        self.start();
                    }
                    _ => {}
                }
            }
        }
    }

    fn draw(&mut self, frame: &mut ratatui::Frame) {
        let area = frame.area();
        let buf = frame.buffer_mut();
        match &self.screen {
            Screen::Menu { row } => {
                shell::draw_menu(buf, area, &ui::menu(&self.rules, self.setup.rules), &self.setup, *row)
            }
            Screen::Playing => {
                if let Some(game) = &self.game {
                    ui::draw_game(buf, area, game, &mut self.hits);
                }
            }
        }
        if self.help {
            shell::draw_help_at(buf, area, &self.help_lines, &mut self.help_scroll);
        }
    }

    fn quit(&self) -> bool {
        self.quit
    }
}

fn main() -> io::Result<()> {
    env_logger::init();
    let seed = shell::seed();
    let demo = shell::flag("--demo");
    info!("start: seed {seed}, demo {demo}");
    let mut app = App::new(seed, demo);
    // Pictures for the rulebook (rulebook/build.sh): the worked examples,
    // or a demo of one rule set drawn after some simulated seconds.
    if shell::flag("--rulebook-examples") {
        capture::print_examples(&examples::all());
        return Ok(());
    }
    if let Some((rules, seconds)) = capture::screen_arg() {
        app.setup.rules = rules.min(app.rules.len() - 1);
        app.demo = true;
        app.start();
        print!("{}", capture::svg(&capture::play_and_draw(&mut app, seconds)));
        return Ok(());
    }
    if demo {
        app.start();
    }
    let result = shell::run(&mut app);
    info!("quit");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_set_draws_at_any_size() {
        for rules in 0..Rules::all().len() {
            for demo in [true, false] {
                let mut app = App::new(3, demo);
                app.setup.rules = rules;
                app.start();
                capture::exercise(&mut app, demo);
            }
        }
    }
}
