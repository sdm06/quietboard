use crate::board::{Board, Placement, Square};
use crate::pieces::Piece;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::time::{Duration, Instant};

mod mixed;

pub const MAX_BOARD_SIZE: usize = 16;
pub const MAX_MIXED_BOARD_SIZE: usize = 8;
pub const DEFAULT_SOLUTION_LIMIT: usize = 200;
pub const MAX_SOLUTION_LIMIT: usize = 5000;

const MIXED_METHOD: &str = "Exact list-aware branch and bound over mixed piece types.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution {
    pub board: Board,
    pub placements: Vec<Placement>,
    pub duration: Duration,
    pub method: &'static str,
}

impl Solution {
    pub fn count(&self) -> usize {
        self.placements.len()
    }

    pub fn squares(&self) -> Vec<Square> {
        self.placements
            .iter()
            .map(|placement| placement.square)
            .collect()
    }

    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.placements
            .iter()
            .find(|placement| placement.square == square)
            .map(|placement| placement.piece)
    }

    pub fn piece_types(&self) -> Vec<Piece> {
        Piece::ALL
            .into_iter()
            .filter(|piece| {
                self.placements
                    .iter()
                    .any(|placement| placement.piece == *piece)
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionSet {
    pub board: Board,
    pub solutions: Vec<Solution>,
    pub duration: Duration,
    pub method: &'static str,
    pub truncated: bool,
}

impl SolutionSet {
    pub fn best_count(&self) -> usize {
        self.solutions.first().map(Solution::count).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.solutions.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveError {
    InvalidBoard {
        rows: usize,
        cols: usize,
    },
    TooLarge {
        rows: usize,
        cols: usize,
        max: usize,
    },
    TooLargeForMixed {
        rows: usize,
        cols: usize,
        max: usize,
    },
    NoPiecesSelected,
    InvalidSolution,
}

impl fmt::Display for SolveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBoard { rows, cols } => {
                write!(formatter, "Board size {rows}×{cols} is not valid.")
            }
            Self::TooLarge { rows, cols, max } => write!(
                formatter,
                "Board size {rows}×{cols} is too large; use at most {max} per side."
            ),
            Self::TooLargeForMixed { rows, cols, max } => write!(
                formatter,
                "Mixed solving supports at most {max}×{max}; {rows}×{cols} is too large."
            ),
            Self::NoPiecesSelected => write!(formatter, "Select at least one piece type."),
            Self::InvalidSolution => write!(formatter, "The solver produced conflicting pieces."),
        }
    }
}

impl std::error::Error for SolveError {}

pub fn solve(piece: Piece, board: Board) -> Result<Solution, SolveError> {
    solve_types(&[piece], board)
}

pub fn solve_types(pieces: &[Piece], board: Board) -> Result<Solution, SolveError> {
    validate_board(board)?;

    let selected = select_pieces(pieces)?;
    validate_selection(board, &selected)?;

    let started = Instant::now();
    let mut placements = if selected.len() == 1 {
        solve_single_placements(selected[0], board)
    } else {
        mixed::solve_mixed(board, &selected)
    };
    placements.sort_unstable_by_key(|placement| {
        (placement.square.row, placement.square.col, placement.piece)
    });
    let duration = started.elapsed();

    if !board.is_valid_placements(&placements) {
        return Err(SolveError::InvalidSolution);
    }

    let method = if selected.len() == 1 {
        selected[0].method()
    } else {
        MIXED_METHOD
    };

    Ok(Solution {
        board,
        placements,
        duration,
        method,
    })
}

pub fn solve_all_combinations(board: Board) -> Result<Solution, SolveError> {
    let mut solution = solve_types(&Piece::ALL, board)?;
    solution.method = "Best over all piece-type combinations using exact mixed search.";
    Ok(solution)
}

pub fn solve_all_solutions(
    piece: Piece,
    board: Board,
    limit: usize,
) -> Result<SolutionSet, SolveError> {
    solve_all_solutions_types(&[piece], board, limit)
}

pub fn solve_all_solutions_types(
    pieces: &[Piece],
    board: Board,
    limit: usize,
) -> Result<SolutionSet, SolveError> {
    validate_board(board)?;
    let selected = select_pieces(pieces)?;
    validate_selection(board, &selected)?;

    let limit = limit.clamp(1, MAX_SOLUTION_LIMIT);
    let started = Instant::now();
    let placement_sets = mixed::enumerate_solutions(board, &selected, limit);
    let duration = started.elapsed();

    let solutions = placement_sets
        .into_iter()
        .map(|placements| Solution {
            board,
            placements,
            duration,
            method: method_for_selection(&selected),
        })
        .collect::<Vec<_>>();

    let Some(expected_count) = solutions.first().map(Solution::count) else {
        return Err(SolveError::InvalidSolution);
    };
    if solutions.iter().any(|solution| {
        !board.is_valid_placements(&solution.placements) || solution.count() != expected_count
    }) {
        return Err(SolveError::InvalidSolution);
    }

    let truncated = solutions.len() >= limit;
    Ok(SolutionSet {
        board,
        solutions,
        duration,
        method: method_for_selection(&selected),
        truncated,
    })
}

pub fn solve_all_combinations_solutions(
    board: Board,
    limit: usize,
) -> Result<SolutionSet, SolveError> {
    let mut solution_set = solve_all_solutions_types(&Piece::ALL, board, limit)?;
    solution_set.method = "Best over all piece-type combinations using exact mixed search.";
    Ok(solution_set)
}

fn select_pieces(pieces: &[Piece]) -> Result<Vec<Piece>, SolveError> {
    let selected = Piece::ALL
        .into_iter()
        .filter(|piece| pieces.contains(piece))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        Err(SolveError::NoPiecesSelected)
    } else {
        Ok(selected)
    }
}

fn validate_selection(board: Board, selected: &[Piece]) -> Result<(), SolveError> {
    if selected.len() > 1
        && (board.rows > MAX_MIXED_BOARD_SIZE || board.cols > MAX_MIXED_BOARD_SIZE)
    {
        return Err(SolveError::TooLargeForMixed {
            rows: board.rows,
            cols: board.cols,
            max: MAX_MIXED_BOARD_SIZE,
        });
    }

    Ok(())
}

fn method_for_selection(selected: &[Piece]) -> &'static str {
    if selected.len() == 1 {
        selected[0].method()
    } else {
        MIXED_METHOD
    }
}

fn validate_board(board: Board) -> Result<(), SolveError> {
    if board.rows == 0 || board.cols == 0 {
        return Err(SolveError::InvalidBoard {
            rows: board.rows,
            cols: board.cols,
        });
    }

    if board.rows > MAX_BOARD_SIZE || board.cols > MAX_BOARD_SIZE {
        return Err(SolveError::TooLarge {
            rows: board.rows,
            cols: board.cols,
            max: MAX_BOARD_SIZE,
        });
    }

    Ok(())
}

fn solve_single_placements(piece: Piece, board: Board) -> Vec<Placement> {
    let squares = match piece {
        Piece::Knight => solve_knights(board),
        Piece::Bishop => solve_bishops(board),
        Piece::Rook => solve_rooks(board),
        Piece::Queen => solve_queens(board),
        Piece::King => solve_kings(board),
        Piece::Pawn => solve_pawns(board),
    };
    squares
        .into_iter()
        .map(|square| Placement::new(square, piece))
        .collect()
}

fn solve_kings(board: Board) -> Vec<Square> {
    (0..board.rows)
        .step_by(2)
        .flat_map(move |row| {
            (0..board.cols)
                .step_by(2)
                .map(move |col| Square::new(row, col))
        })
        .collect()
}

fn solve_rooks(board: Board) -> Vec<Square> {
    (0..board.rows.min(board.cols))
        .map(|index| Square::new(index, index))
        .collect()
}

struct QueenState {
    columns: u64,
    back_diagonals: u64,
    forward_diagonals: u64,
    placed: Vec<Square>,
}

fn solve_queens(board: Board) -> Vec<Square> {
    let target = board.rows.min(board.cols);
    let mut state = QueenState {
        columns: 0,
        back_diagonals: 0,
        forward_diagonals: 0,
        placed: Vec::new(),
    };
    let mut best = Vec::new();
    queen_search(board, 0, &mut state, target, &mut best);
    best
}

fn queen_search(
    board: Board,
    row: usize,
    state: &mut QueenState,
    target: usize,
    best: &mut Vec<Square>,
) -> bool {
    if state.placed.len() > best.len() {
        *best = state.placed.clone();
    }

    if state.placed.len() == target {
        return true;
    }

    if row == board.rows || state.placed.len() + (board.rows - row) <= best.len() {
        return false;
    }

    for col in 0..board.cols {
        let column_bit = 1u64 << col;
        let back = back_diagonal(Square::new(row, col), board.cols);
        let forward = forward_diagonal(Square::new(row, col));
        let back_bit = 1u64 << back;
        let forward_bit = 1u64 << forward;

        if state.columns & column_bit != 0
            || state.back_diagonals & back_bit != 0
            || state.forward_diagonals & forward_bit != 0
        {
            continue;
        }

        state.placed.push(Square::new(row, col));
        state.columns |= column_bit;
        state.back_diagonals |= back_bit;
        state.forward_diagonals |= forward_bit;

        if queen_search(board, row + 1, state, target, best) {
            return true;
        }

        state.placed.pop();
        state.columns &= !column_bit;
        state.back_diagonals &= !back_bit;
        state.forward_diagonals &= !forward_bit;
    }

    false
}

fn solve_bishops(board: Board) -> Vec<Square> {
    let diagonal_count = board.rows + board.cols - 1;
    let mut result = Vec::new();

    for color in 0..2 {
        let color_squares: Vec<Square> = board
            .squares()
            .filter(|square| board.parity(*square) == color)
            .collect();

        let mut left_ids = vec![usize::MAX; diagonal_count];
        let mut right_ids = vec![usize::MAX; diagonal_count];
        let mut left_squares = Vec::new();
        let mut right_squares = Vec::new();

        for &square in &color_squares {
            let left = back_diagonal(square, board.cols);
            let right = forward_diagonal(square);

            if left_ids[left] == usize::MAX {
                left_ids[left] = left_squares.len();
                left_squares.push(square);
            }
            if right_ids[right] == usize::MAX {
                right_ids[right] = right_squares.len();
                right_squares.push(square);
            }
        }

        let mut adjacency = vec![Vec::new(); left_squares.len()];
        let mut square_by_pair = HashMap::new();

        for &square in &color_squares {
            let left = left_ids[back_diagonal(square, board.cols)];
            let right = right_ids[forward_diagonal(square)];
            adjacency[left].push(right);
            square_by_pair.insert((left, right), square);
        }

        let matching = hopcroft_karp(&adjacency, right_squares.len());
        for (left, right) in matching.pair_u.iter().enumerate() {
            if let Some(right) = right
                && let Some(&square) = square_by_pair.get(&(left, *right))
            {
                result.push(square);
            }
        }
    }

    result
}

fn solve_knights(board: Board) -> Vec<Square> {
    let left: Vec<Square> = board
        .squares()
        .filter(|square| board.parity(*square) == 0)
        .collect();
    let right: Vec<Square> = board
        .squares()
        .filter(|square| board.parity(*square) == 1)
        .collect();
    let right_index: HashMap<Square, usize> = right
        .iter()
        .enumerate()
        .map(|(index, &square)| (square, index))
        .collect();

    let mut adjacency = vec![Vec::new(); left.len()];
    for (index, &from) in left.iter().enumerate() {
        for &to in &right {
            if Piece::Knight.conflicts(from, to) {
                adjacency[index].push(right_index[&to]);
            }
        }
    }

    independent_set_from_matching(&adjacency, &left, &right)
}

fn solve_pawns(board: Board) -> Vec<Square> {
    let left: Vec<Square> = board
        .squares()
        .filter(|square| square.row % 2 == 0)
        .collect();
    let right: Vec<Square> = board
        .squares()
        .filter(|square| square.row % 2 == 1)
        .collect();
    let right_index: HashMap<Square, usize> = right
        .iter()
        .enumerate()
        .map(|(index, &square)| (square, index))
        .collect();

    let mut adjacency = vec![Vec::new(); left.len()];
    for (index, &from) in left.iter().enumerate() {
        for &to in &right {
            if Piece::Pawn.conflicts(from, to) {
                adjacency[index].push(right_index[&to]);
            }
        }
    }

    independent_set_from_matching(&adjacency, &left, &right)
}

fn independent_set_from_matching(
    adjacency: &[Vec<usize>],
    left: &[Square],
    right: &[Square],
) -> Vec<Square> {
    let matching = hopcroft_karp(adjacency, right.len());
    let (reachable_left, reachable_right) = alternating_reachability(adjacency, &matching);

    let mut result = Vec::new();
    for (index, &square) in left.iter().enumerate() {
        if reachable_left[index] {
            result.push(square);
        }
    }
    for (index, &square) in right.iter().enumerate() {
        if !reachable_right[index] {
            result.push(square);
        }
    }
    result
}

fn alternating_reachability(
    adjacency: &[Vec<usize>],
    matching: &Matching,
) -> (Vec<bool>, Vec<bool>) {
    let mut reachable_left = vec![false; adjacency.len()];
    let mut reachable_right = vec![false; matching.pair_v.len()];
    let mut queue = VecDeque::new();

    for (index, reachable) in reachable_left.iter_mut().enumerate() {
        if matching.pair_u[index].is_none() {
            *reachable = true;
            queue.push_back(index);
        }
    }

    while let Some(left) = queue.pop_front() {
        for &right in &adjacency[left] {
            if matching.pair_u[left] == Some(right) {
                continue;
            }

            if reachable_right[right] {
                continue;
            }

            reachable_right[right] = true;
            if let Some(next_left) = matching.pair_v[right]
                && !reachable_left[next_left]
            {
                reachable_left[next_left] = true;
                queue.push_back(next_left);
            }
        }
    }

    (reachable_left, reachable_right)
}

#[derive(Debug, Clone)]
struct Matching {
    pair_u: Vec<Option<usize>>,
    pair_v: Vec<Option<usize>>,
    distance: Vec<usize>,
}

fn hopcroft_karp(adjacency: &[Vec<usize>], right_len: usize) -> Matching {
    let mut matching = Matching {
        pair_u: vec![None; adjacency.len()],
        pair_v: vec![None; right_len],
        distance: vec![0; adjacency.len()],
    };

    while matching_bfs(adjacency, &mut matching) {
        for left in 0..adjacency.len() {
            if matching.pair_u[left].is_none() {
                matching_dfs(left, adjacency, &mut matching);
            }
        }
    }

    matching
}

fn matching_bfs(adjacency: &[Vec<usize>], matching: &mut Matching) -> bool {
    let mut queue = VecDeque::new();

    for left in 0..adjacency.len() {
        if matching.pair_u[left].is_none() {
            matching.distance[left] = 0;
            queue.push_back(left);
        } else {
            matching.distance[left] = usize::MAX;
        }
    }

    let mut found_free_right = false;
    while let Some(left) = queue.pop_front() {
        for &right in &adjacency[left] {
            match matching.pair_v[right] {
                None => found_free_right = true,
                Some(next_left) if matching.distance[next_left] == usize::MAX => {
                    matching.distance[next_left] = matching.distance[left] + 1;
                    queue.push_back(next_left);
                }
                _ => {}
            }
        }
    }

    found_free_right
}

fn matching_dfs(left: usize, adjacency: &[Vec<usize>], matching: &mut Matching) -> bool {
    for &right in &adjacency[left] {
        match matching.pair_v[right] {
            None => {
                matching.pair_u[left] = Some(right);
                matching.pair_v[right] = Some(left);
                return true;
            }
            Some(next_left) => {
                let expected_distance = matching.distance[left] + 1;
                if matching.distance[next_left] == expected_distance
                    && matching_dfs(next_left, adjacency, matching)
                {
                    matching.pair_u[left] = Some(right);
                    matching.pair_v[right] = Some(left);
                    return true;
                }
            }
        }
    }

    matching.distance[left] = usize::MAX;
    false
}

fn back_diagonal(square: Square, cols: usize) -> usize {
    square.row + cols - 1 - square.col
}

fn forward_diagonal(square: Square) -> usize {
    square.row + square.col
}
