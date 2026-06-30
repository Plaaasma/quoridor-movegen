//! # quoridor
//!
//! The fastest-possible 2-player **standard Quoridor** move generator: `u128`
//! bitboards, precomputed wall->edge masks, allocation-free legal move
//! generation (full jump + diagonal pawn rule and flood-fill wall legality),
//! incremental make/undo, and `perft`. Zero external dependencies (std only).
//!
//! Encoding: `cell = row*9 + col`; P0 starts at row 0 (goal row 8), P1 at row 8
//! (goal row 0). Wall slots are the 8x8 interior grid, `slot = sr*8 + sc`.

pub mod bitboard;
pub mod movegen;
pub mod state;

pub use bitboard::{
    cell, reaches, slot, BOARD, COL0, COL8, GOAL, HMASK, ROW0, ROW8, START_CELL, START_WALLS, VMASK,
};
pub use movegen::{generate_all_moves, generate_pseudo, is_wall_path_legal, MoveBuf, MAX_MOVES};
pub use state::{GameState, Move, MoveKind, Undo};

/// Tiny deterministic xorshift64 RNG (no external crates). Seed must be nonzero.
pub struct Rng(u64);

impl Rng {
    #[inline]
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform-ish value in `0..n` (n > 0).
    #[inline]
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % n as u64) as u32
    }
}

/// Count leaf nodes at `depth` using incremental make/undo. Players alternate;
/// terminal (goal-reached) positions are *not* pruned — `perft` counts the raw
/// move tree, which is what anchors correctness (`perft(1) == 131`).
pub fn perft(state: &mut GameState, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut buf = MoveBuf::new();
    generate_all_moves(state, &mut buf);
    if depth == 1 {
        return buf.len as u64;
    }
    let mut nodes = 0u64;
    for i in 0..buf.len {
        let m = buf.buf[i];
        let u = state.make_move(m);
        nodes += perft(state, depth - 1);
        state.undo_move(&u);
    }
    nodes
}

/// Reference `perft` that copy-restores the whole `GameState` per child instead
/// of using make/undo. Used to differentially validate the undo path.
pub fn perft_clone(state: &GameState, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut buf = MoveBuf::new();
    generate_all_moves(state, &mut buf);
    if depth == 1 {
        return buf.len as u64;
    }
    let mut nodes = 0u64;
    for i in 0..buf.len {
        let mut child = *state;
        child.make_move(buf.buf[i]);
        nodes += perft_clone(&child, depth - 1);
    }
    nodes
}

/// Play `plies` random legal moves from the start position (deterministic given
/// `rng`), resetting on a terminal position. Used by tests & the benchmark to
/// reach realistic mid-game states.
pub fn random_state(rng: &mut Rng, plies: u32) -> GameState {
    let mut s = GameState::start();
    let mut buf = MoveBuf::new();
    for _ in 0..plies {
        if s.is_terminal() {
            s = GameState::start();
        }
        generate_all_moves(&s, &mut buf);
        if buf.len == 0 {
            break;
        }
        let m = buf.buf[rng.below(buf.len as u32) as usize];
        s.make_move(m);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perft_one_is_131() {
        let mut s = GameState::start();
        assert_eq!(perft(&mut s, 1), 131);
    }

    #[test]
    fn perft_zero_is_one() {
        let mut s = GameState::start();
        assert_eq!(perft(&mut s, 0), 1);
    }

    #[test]
    fn start_pawn_moves_are_e_w_s() {
        // P0 at (row0,col4)=4: N is off-board; legal steps E=5, W=3, S=13.
        let s = GameState::start();
        let mut buf = MoveBuf::new();
        generate_all_moves(&s, &mut buf);
        let pawn: Vec<u8> = buf
            .as_slice()
            .iter()
            .filter(|m| !m.is_wall())
            .map(|m| m.dest())
            .collect();
        let mut pawn_sorted = pawn.clone();
        pawn_sorted.sort();
        assert_eq!(pawn_sorted, vec![3, 5, 13]);
        let walls = buf.as_slice().iter().filter(|m| m.is_wall()).count();
        assert_eq!(walls, 128);
    }

    #[test]
    fn make_undo_roundtrip_restores_state() {
        let mut rng = Rng::new(1);
        for _ in 0..200 {
            let plies = rng.below(40);
            let mut s = random_state(&mut rng, plies);
            let snapshot = s;
            let mut buf = MoveBuf::new();
            generate_all_moves(&s, &mut buf);
            for i in 0..buf.len {
                let m = buf.buf[i];
                let u = s.make_move(m);
                s.undo_move(&u);
                assert_eq!(s, snapshot, "make/undo changed state for {:?}", m);
            }
        }
    }

    #[test]
    fn perft_make_undo_equals_clone() {
        let mut s = GameState::start();
        for d in 0..=4 {
            let a = perft(&mut s, d);
            let b = perft_clone(&GameState::start(), d);
            assert_eq!(a, b, "perft mismatch at depth {d}");
            // The make/undo walk must leave the start position pristine.
            assert_eq!(s, GameState::start(), "state corrupted after perft depth {d}");
        }
    }

    #[test]
    fn perft_make_undo_equals_clone_from_random_states() {
        let mut rng = Rng::new(0xDEAD_BEEF);
        for _ in 0..40 {
            let plies = rng.below(30);
            let base = random_state(&mut rng, plies);
            let mut s = base;
            let a = perft(&mut s, 3);
            let b = perft_clone(&base, 3);
            assert_eq!(a, b);
            assert_eq!(s, base);
        }
    }
}
