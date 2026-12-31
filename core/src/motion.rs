//! Pieces that move. A game gives the pieces as they stand in each frame;
//! `Motion` compares them with the frame before, and a piece that has gone
//! from one place and come to another slides there with a little lift, a
//! piece taken fades, and a new one comes down. This is only drawing: the
//! game has already moved, nothing waits for it, and the rules never see
//! it. Any key or click finishes the moves at once; `--still` leaves them
//! out.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Goes up with every key and click (see `skip`).
static SKIPS: AtomicU64 = AtomicU64::new(0);

/// Finishes the moves now on the way, in the next frame.
pub fn skip() {
    SKIPS.fetch_add(1, Ordering::Relaxed);
}

/// A piece where it stands: `place` a number for the point or square (and
/// the place in the heap on it), `kind` for pieces that look the same, and
/// its middle in pixels (see `look`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub place: u32,
    pub kind: u32,
    pub at: (f32, f32),
}

/// A piece as it is to be drawn: where, how high over the board, and how
/// much of it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub place: u32,
    pub kind: u32,
    pub at: (f32, f32),
    pub lift: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    token: Token,
    /// Where it comes from, or none for a new piece.
    from: Option<(f32, f32)>,
    start: Instant,
    time: Duration,
}

/// The pieces of one game, from frame to frame.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    known: Vec<Token>,
    layout: Option<u64>,
    flights: Vec<Flight>,
    /// Pieces taken, and when.
    gone: Vec<(Token, Instant)>,
    skips: u64,
}

const COME: Duration = Duration::from_millis(170);
const GO: Duration = Duration::from_millis(320);
/// More new pieces than this at once are a new game, not a move.
const MANY: usize = 5;

impl Motion {
    /// The pieces to draw now, in this order: those that go, those that
    /// stand, those that move. `layout` is any number for the size and
    /// place of the board: when it changes, or a new game begins,
    /// everything stands where it is at once.
    pub fn frame(&mut self, layout: u64, tokens: &[Token]) -> Vec<Shown> {
        if crate::shell::flag("--still") {
            return tokens.iter().map(|t| standing(*t)).collect();
        }
        self.frame_at(layout, tokens, Instant::now())
    }

    /// As `frame`, at a given time.
    pub fn frame_at(&mut self, layout: u64, tokens: &[Token], now: Instant) -> Vec<Shown> {
        let skips = SKIPS.load(Ordering::Relaxed);
        if skips != self.skips {
            self.skips = skips;
            self.flights.clear();
            self.gone.clear();
        }
        self.flights
            .retain(|f| now.saturating_duration_since(f.start) < f.time);
        self.gone
            .retain(|(_, start)| now.saturating_duration_since(*start) < GO);

        let same = |a: &Token, b: &Token| a.place == b.place && a.kind == b.kind;
        let mut left: Vec<Token> = self
            .known
            .iter()
            .filter(|k| !tokens.iter().any(|t| same(k, t)))
            .copied()
            .collect();
        let come: Vec<Token> = tokens
            .iter()
            .filter(|t| !self.known.iter().any(|k| same(k, t)))
            .copied()
            .collect();
        if self.layout != Some(layout) || come.len() > MANY {
            self.layout = Some(layout);
            self.flights.clear();
            self.gone.clear();
        } else {
            for token in come {
                // The nearest piece of its kind that has gone is the one
                // that came here, from where it was last drawn.
                let near =
                    |t: &Token| (t.at.0 - token.at.0).powi(2) + (t.at.1 - token.at.1).powi(2);
                let source = (0..left.len())
                    .filter(|&i| left[i].kind == token.kind)
                    .min_by(|&a, &b| near(&left[a]).total_cmp(&near(&left[b])));
                let (from, time) = match source {
                    Some(i) => {
                        let old = left.remove(i);
                        let from = self
                            .flights
                            .iter()
                            .find(|f| same(&f.token, &old))
                            .map_or(old.at, |f| place(f, now).at);
                        let far =
                            ((from.0 - token.at.0).powi(2) + (from.1 - token.at.1).powi(2)).sqrt();
                        (
                            Some(from),
                            Duration::from_millis(150 + (far * 4.0).min(170.0) as u64),
                        )
                    }
                    None => (None, COME),
                };
                self.flights.retain(|f| !same(&f.token, &token));
                self.flights.push(Flight {
                    token,
                    from,
                    start: now,
                    time,
                });
            }
            self.gone.extend(left.into_iter().map(|t| (t, now)));
            self.flights
                .retain(|f| tokens.iter().any(|t| same(t, &f.token)));
        }
        self.known = tokens.to_vec();

        let mut shown: Vec<Shown> = Vec::with_capacity(tokens.len() + self.gone.len());
        for (token, start) in &self.gone {
            let k = now.saturating_duration_since(*start).as_secs_f32() / GO.as_secs_f32();
            shown.push(Shown {
                alpha: 1.0 - k,
                ..standing(*token)
            });
        }
        let moving = |t: &Token| self.flights.iter().any(|f| same(&f.token, t));
        shown.extend(tokens.iter().filter(|t| !moving(t)).map(|t| standing(*t)));
        shown.extend(self.flights.iter().map(|f| place(f, now)));
        shown
    }
}

fn standing(t: Token) -> Shown {
    Shown {
        place: t.place,
        kind: t.kind,
        at: t.at,
        lift: 0.0,
        alpha: 1.0,
    }
}

fn place(f: &Flight, now: Instant) -> Shown {
    let k = (now.saturating_duration_since(f.start).as_secs_f32() / f.time.as_secs_f32())
        .clamp(0.0, 1.0);
    let ease = k * k * (3.0 - 2.0 * k);
    match f.from {
        Some(from) => {
            let at = (
                from.0 + (f.token.at.0 - from.0) * ease,
                from.1 + (f.token.at.1 - from.1) * ease,
            );
            Shown {
                at,
                lift: 1.6 * (std::f32::consts::PI * k).sin(),
                ..standing(f.token)
            }
        }
        None => Shown {
            lift: 2.0 * (1.0 - ease),
            alpha: 0.25 + 0.75 * ease,
            ..standing(f.token)
        },
    }
}

/// A number for a board's place and size, for `Motion::frame`.
pub fn layout(r: ratatui::layout::Rect, rules: &str) -> u64 {
    let name = rules
        .bytes()
        .fold(7u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64));
    [r.x, r.y, r.width, r.height]
        .iter()
        .fold(name, |h, &v| h.wrapping_mul(65_599).wrapping_add(v as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// `skip` is shared by the whole program, so the tests take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn t(place: u32, kind: u32) -> Token {
        Token {
            place,
            kind,
            at: (place as f32 * 10.0, 5.0),
        }
    }

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_move_slides_and_ends_where_the_piece_is() {
        let _turn = TURN.lock().unwrap();
        let (mut m, start) = (Motion::default(), Instant::now());
        let first = m.frame_at(1, &[t(1, 0), t(5, 1)], start);
        assert!(
            first.iter().all(|s| s.lift == 0.0 && s.alpha == 1.0),
            "nothing moves in the first frame"
        );
        m.frame_at(1, &[t(3, 0), t(5, 1)], start);
        let half = m.frame_at(1, &[t(3, 0), t(5, 1)], after(start, 110));
        let mover = half.iter().find(|s| s.kind == 0).unwrap();
        assert!(
            mover.at.0 > 10.0 && mover.at.0 < 30.0 && mover.lift > 0.0,
            "{mover:?}"
        );
        assert_eq!(*half.last().unwrap(), *mover, "over the pieces that stand");
        let done = m.frame_at(1, &[t(3, 0), t(5, 1)], after(start, 1000));
        assert_eq!(done.len(), 2);
        assert!(done.iter().all(|s| s.lift == 0.0 && s.alpha == 1.0));
    }

    #[test]
    fn a_taken_piece_fades_away() {
        let _turn = TURN.lock().unwrap();
        let (mut m, start) = (Motion::default(), Instant::now());
        m.frame_at(1, &[t(1, 0), t(5, 1)], start);
        m.frame_at(1, &[t(5, 0)], start);
        let half = m.frame_at(1, &[t(5, 0)], after(start, 100));
        let taken = half.iter().find(|s| s.kind == 1).unwrap();
        assert!(taken.alpha > 0.0 && taken.alpha < 1.0);
        assert_eq!(m.frame_at(1, &[t(5, 0)], after(start, 1000)).len(), 1);
    }

    #[test]
    fn a_key_finishes_the_move() {
        let _turn = TURN.lock().unwrap();
        let (mut m, start) = (Motion::default(), Instant::now());
        m.frame_at(1, &[t(1, 0)], start);
        m.frame_at(1, &[t(3, 0)], start);
        skip();
        let next = m.frame_at(1, &[t(3, 0)], after(start, 30));
        assert_eq!(next, vec![standing(t(3, 0))]);
    }

    #[test]
    fn a_new_board_or_a_new_game_stands_at_once() {
        let _turn = TURN.lock().unwrap();
        let (mut m, start) = (Motion::default(), Instant::now());
        m.frame_at(1, &[t(1, 0)], start);
        let resized = m.frame_at(2, &[t(3, 0)], start);
        assert_eq!(resized, vec![standing(t(3, 0))]);
        let many: Vec<Token> = (10..20).map(|p| t(p, 0)).collect();
        assert!(
            m.frame_at(2, &many, start)
                .iter()
                .all(|s| s.lift == 0.0 && s.alpha == 1.0)
        );
    }

    #[test]
    fn a_second_move_goes_on_from_where_the_piece_is() {
        let _turn = TURN.lock().unwrap();
        let (mut m, start) = (Motion::default(), Instant::now());
        m.frame_at(1, &[t(1, 0)], start);
        m.frame_at(1, &[t(3, 0)], start);
        let before = m.frame_at(1, &[t(3, 0)], after(start, 100))[0];
        let turned = m.frame_at(1, &[t(4, 0)], after(start, 100))[0];
        assert!(
            (before.at.0 - turned.at.0).abs() < 0.01,
            "{before:?} {turned:?}"
        );
    }
}
