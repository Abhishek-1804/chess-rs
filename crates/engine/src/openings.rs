//! Opening names: about 3,800 named openings with their ECO codes
//! (`data/openings.tsv`, public domain).
//!
//! Names are looked up by position, not by move order, so transpositions are
//! named too. A game's opening is the name of the latest position in it that
//! has one, the way chess sites name the opening of a game.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::game::Game;
use crate::notation::parse_move;
use crate::position::Position;

const DATA: &str = include_str!("../data/openings.tsv");

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// Encyclopaedia of Chess Openings code, e.g. "C65".
    pub eco: &'static str,
    /// Full name, e.g. "Ruy Lopez: Berlin Defense".
    pub name: &'static str,
}

/// Position key: the Zobrist hash, which ignores the move counters.
fn table() -> &'static HashMap<u64, Opening> {
    static TABLE: OnceLock<HashMap<u64, Opening>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut map = HashMap::with_capacity(4096);
        for line in DATA.lines().skip(1) {
            let mut cols = line.split('\t');
            let (Some(eco), Some(name), Some(pgn)) = (cols.next(), cols.next(), cols.next()) else { continue };
            let Some(pos) = play_line(pgn) else { continue };
            // A later, longer line for the same position keeps the earlier name:
            // the file lists the most common name first.
            map.entry(pos.hash()).or_insert(Opening { eco, name });
        }
        map
    })
}

/// The position after a line like "1. e4 e5 2. Nf3".
fn play_line(pgn: &str) -> Option<Position> {
    let mut pos = Position::startpos();
    for tok in pgn.split_whitespace().filter(|t| !t.ends_with('.')) {
        pos = pos.make_move(parse_move(&pos, tok).ok()?);
    }
    Some(pos)
}

/// The named opening this exact position belongs to, if it has a name.
pub fn lookup(pos: &Position) -> Option<Opening> {
    table().get(&pos.hash()).copied()
}

/// The opening of a game: the name of the latest named position in it.
pub fn of_game(game: &Game) -> Option<Opening> {
    of_game_at(game, game.ply_count())
}

/// The opening of a game as it stood after `ply` half-moves.
pub fn of_game_at(game: &Game, ply: usize) -> Option<Opening> {
    (0..=ply.min(game.ply_count())).rev().find_map(|i| lookup(game.position_at(i)))
}

/// How many named openings are known.
pub fn count() -> usize {
    table().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(moves: &str) -> Game {
        let mut g = Game::new();
        for m in moves.split_whitespace() {
            let mv = parse_move(g.position(), m).unwrap();
            g.play(mv).unwrap();
        }
        g
    }

    #[test]
    fn every_line_in_the_file_is_legal() {
        for line in DATA.lines().skip(1) {
            let pgn = line.split('\t').nth(2).unwrap();
            assert!(play_line(pgn).is_some(), "illegal opening line: {line}");
        }
        assert!(count() > 3000, "only {} openings", count());
    }

    #[test]
    fn names_well_known_openings() {
        let name = |m: &str| of_game(&game(m)).map(|o| o.name);
        assert_eq!(name("e4 e5 Nf3 Nc6 Bb5"), Some("Ruy Lopez"));
        assert_eq!(name("e4 e5 Nf3 Nc6 Bb5 Nf6"), Some("Ruy Lopez: Berlin Defense"));
        assert_eq!(name("e4 c5"), Some("Sicilian Defense"));
        assert_eq!(name("d4 d5 c4"), Some("Queen's Gambit"));
        assert_eq!(of_game(&game("e4 c5")).unwrap().eco, "B20");
        assert_eq!(name(""), None);
    }

    #[test]
    fn keeps_the_name_after_leaving_the_book_and_follows_transpositions() {
        // Out of the book after 4.h3?!: still a Ruy Lopez.
        let g = game("e4 e5 Nf3 Nc6 Bb5 a6 h3");
        assert!(of_game(&g).unwrap().name.starts_with("Ruy Lopez"));
        // 1.Nf3 d5 2.d4 reaches the same position as 1.d4 d5 2.Nf3.
        assert_eq!(of_game(&game("Nf3 d5 d4")), of_game(&game("d4 d5 Nf3")));
        // Earlier plies keep their own names.
        assert_eq!(of_game_at(&game("e4 c5 Nf3"), 2).unwrap().name, "Sicilian Defense");
    }
}
