pub mod app;
pub mod board;
pub mod pieces;
pub mod solver;

pub use app::run;
pub use board::{Board, Placement, Square};
pub use pieces::Piece;
pub use solver::{
    DEFAULT_SOLUTION_LIMIT, MAX_BOARD_SIZE, MAX_MIXED_BOARD_SIZE, MAX_SOLUTION_LIMIT, Solution,
    SolutionSet, SolveError, solve, solve_all_combinations, solve_all_combinations_solutions,
    solve_all_solutions, solve_all_solutions_types, solve_types,
};
