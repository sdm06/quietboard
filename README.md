# Quietboard — Non-Attacking Chess Solver

**Quietboard** is a native Rust desktop app that calculates and draws the maximum number of non-attacking chess pieces that can share a board. Pick one piece type, select several types, or ask for the best mixed result across every piece type; Quietboard solves the board and renders the arrangement.

## Description

Quietboard supports every classic chess piece: knights, bishops, rooks, queens, kings, and pawns. The board starts at the classic **8×8** size and can be resized up to **16×16**.

The solver does not hardcode board answers. Each piece is solved from its rules:

- **Knights and pawns** use maximum matching on a bipartite conflict graph.
- **Bishops** use maximum matching between diagonal families.
- **Queens** use bitmask backtracking with column and diagonal constraints.
- **Rooks and kings** use direct row and column constructions derived from their movement rules.

Mixed selections use exact branch and bound. Because the mixed search is much larger, mixed-piece solving is capped at **8×8**; single-piece solving still supports **16×16**. The UI enumerates optimal arrangements and shows them as a slideshow with previous, next, and play controls. It reports the maximum count, exact enumeration time, board dimensions, piece types used, and method. It runs as a normal native desktop window with no WebAssembly or browser toolchain.

## Motivation

Chess placement puzzles are a clear way to show graph theory, search, and visualization working together. Quietboard was built to make the algorithm visible: instead of only printing a number, it draws the solution and reports how long the computation took.

The rebuild uses stable native crates so the project runs with the existing Rust installation and a plain `cargo run`. Solver logic stays separate from UI code, so the core can be tested independently.

## Quick Start

Requirements:

- Rust 1.92 or newer

Run the app from the project directory:

```bash
cargo run
```

Build a release binary:

```bash
cargo build --release
```

The release executable is created at `target/release/quietboard`.

Run the native checks:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## Usage

1. Start the app with `cargo run`.
2. Toggle one or more chess piece types, or choose **All combinations** for the best result across every type.
3. Set the number of rows and columns, from 1 to 16 for one piece type or up to 8 for mixed types.
4. Set **Solution limit** to control how many optimal arrangements are collected.
5. Press **Solve**. Enable **Auto-solve on change** to solve after every control change.
6. Use **Previous**, **Next**, and **Play** to browse the optimal arrangements. For example, choose knight on 8×8 to browse every collected way to place 32 knights.
7. Read the result panel:
   - **Pieces** — maximum non-attacking pieces found.
   - **Solution** — current arrangement number out of the collected arrangements.
   - **Enumerated time** — full enumeration time in milliseconds.
   - **Types** — piece types present in the displayed arrangement.
   - **Method** — solver approach used for the selection.
8. Use **Reset to 8×8** to return to the classic board.
9. Use **Solve again** to rerun the current solver and refresh the timing.

The solver is implemented in `src/solver.rs` with the mixed search in `src/solver/mixed.rs`; movement rules are in `src/pieces.rs`, board helpers in `src/board.rs`, and the native egui UI in `src/app.rs`. Tests live in `tests/solver.rs` and verify small boards against exhaustive search rather than fixed answer tables.

## Contributing

Contributions are welcome. To work on Quietboard:

1. Create a branch for the change.
2. Keep solver logic independent of UI code.
3. Add or update tests for any algorithm change.
4. Run `cargo fmt`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
5. Verify the native build with `cargo build --release`.

Ideas for future work include blocked squares, fixed starting pieces, exporting arrangements, and faster mixed search on larger boards.
