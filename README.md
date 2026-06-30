# quoridor-movegen

A fast, correctness-first **move generator for standard 2-player Quoridor** (9×9 board, 10 walls per side), written in Rust with **zero external dependencies** (`std` only).

It uses `u128` bitboards, precomputed wall→edge masks, allocation-free legal move generation, and incremental make/undo. Wall legality (the part of Quoridor that makes naive engines slow or wrong) is checked with a flood-fill guarded by an incremental union-find so the expensive path-existence test runs only when a wall could actually disconnect the board.

## Features

- **Full pawn rules** — orthogonal steps, straight jumps over an adjacent pawn, and both diagonal jumps when the straight jump is blocked by a wall or the board edge.
- **Full wall rules** — 8×8 horizontal + 8×8 vertical slots, rejection of overlaps/crossings, and rejection of any wall that would leave *either* player with no path to their goal row.
- **Incremental make/undo** — `GameState` is `Copy`; moves apply with pure bit-twiddling and a reversible `Undo` token, no board copy required.
- **`perft`** — make/undo and copy-restore variants, differentially cross-checked.
- **Pseudo-legal fast path** — `generate_pseudo` + lazy `is_wall_path_legal` for engines that prefer to defer the flood-fill to the move actually played.
- **No `unsafe` in the public contract surface**, no allocations on the hot path (moves are written into a fixed `MoveBuf`).

## Correctness

Move generation is anchored by `perft` (the standard "count the move tree" test) and verified against an independent BFS oracle for wall legality:

| depth | perft |
|------:|------------:|
| 1 | 131 |
| 2 | 16,677 |
| 3 | 2,062,264 |

The test suite also covers hand-built jump/diagonal/wall-blocked positions, make/undo round-trips over thousands of random states, and a differential check of make/undo against full-clone perft.

```
cargo test --release
```

## Performance

Release build with `target-cpu=native` (see `.cargo/config.toml`). Numbers are representative on a modern x86-64 desktop:

- Fully-legal `generate_all_moves`: **~290 ns/call** (phase-averaged), ~460 M perft nodes/sec.
- Pseudo-legal fast path (`generate_pseudo`, geometry only): **~50–60 ns/call**.

Run the included phase-stratified benchmark (opening / midgame / endgame pools built via random self-play, with a hot-path breakdown):

```
cargo run --release --bin bench
```

## Usage

```toml
[dependencies]
quoridor = { git = "https://github.com/Plaaasma/quoridor-movegen" }
```

```rust
use quoridor::{GameState, MoveBuf, generate_all_moves, perft};

fn main() {
    let mut state = GameState::start();

    // Enumerate every legal move from the current position.
    let mut buf = MoveBuf::new();
    generate_all_moves(&state, &mut buf);
    println!("{} legal moves at the start", buf.len);

    // Apply / undo a move with no allocation.
    let mv = buf.buf[0];
    let undo = state.make_move(mv);
    state.undo_move(&undo);

    // perft sanity check.
    assert_eq!(perft(&mut GameState::start(), 1), 131);
}
```

### Board encoding

- `cell = row * 9 + col`. Player 0 starts at row 0 (goal row 8); player 1 starts at row 8 (goal row 0).
- Wall slots are the 8×8 interior grid, `slot = sr * 8 + sc`.
- A `Move` is packed into a `u16` (pawn destination, or wall slot + orientation); decode it ergonomically with `Move::kind()`.

## Layout

| file | what |
|------|------|
| `src/bitboard.rs` | board constants, `u128` masks, goal-reachability flood-fill, union-find post lattice |
| `src/state.rs` | `GameState`, `Move`, incremental `make_move` / `undo_move` |
| `src/movegen.rs` | pawn + wall move generation, pseudo-legal path, wall legality |
| `src/lib.rs` | `perft` / `perft_clone`, a tiny deterministic RNG, `random_state` |
| `src/bin/bench.rs` | phase-stratified benchmark + hot-path breakdown |

## License

MIT — see [LICENSE](LICENSE).
