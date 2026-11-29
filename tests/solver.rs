use quietboard::board::{Board, Placement, Square};
use quietboard::pieces::Piece;
use quietboard::solver::{
    MAX_BOARD_SIZE, MAX_MIXED_BOARD_SIZE, SolveError, solve, solve_all_combinations,
    solve_all_combinations_solutions, solve_all_solutions, solve_all_solutions_types, solve_types,
};

fn brute_force_count(piece: Piece, board: Board) -> usize {
    let squares = board.squares().collect::<Vec<_>>();
    let combinations = 1usize << squares.len();
    let mut best = 0;

    for mask in 0..combinations {
        let chosen = squares
            .iter()
            .enumerate()
            .filter_map(|(index, square)| {
                if mask & (1usize << index) != 0 {
                    Some(*square)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();

        if chosen.len() > best && board.is_valid_solution(piece, &chosen) {
            best = chosen.len();
        }
    }

    best
}

fn brute_force_mixed_count(pieces: &[Piece], board: Board) -> usize {
    let squares = board.squares().collect::<Vec<_>>();
    let allowed = Piece::ALL
        .into_iter()
        .filter(|piece| pieces.contains(piece))
        .collect::<Vec<_>>();
    let mut best = 0;

    fn search(
        index: usize,
        squares: &[Square],
        allowed: &[Piece],
        chosen: &mut Vec<Placement>,
        best: &mut usize,
    ) {
        if chosen.len() > *best {
            *best = chosen.len();
        }
        if index == squares.len() || chosen.len() + (squares.len() - index) <= *best {
            return;
        }

        let square = squares[index];
        for &piece in allowed {
            let candidate = Placement::new(square, piece);
            let compatible = chosen.iter().all(|placed| {
                !placed.piece.conflicts(placed.square, square)
                    && !piece.conflicts(square, placed.square)
            });
            if compatible {
                chosen.push(candidate);
                search(index + 1, squares, allowed, chosen, best);
                chosen.pop();
            }
        }

        search(index + 1, squares, allowed, chosen, best);
    }

    search(0, &squares, &allowed, &mut Vec::new(), &mut best);
    best
}

#[test]
fn small_boards_match_exhaustive_search() {
    let boards = [(1, 1), (1, 5), (2, 2), (2, 3), (3, 3), (3, 4), (4, 4)];

    for (rows, cols) in boards {
        let board = Board::new(rows, cols);
        for piece in Piece::ALL {
            let solution = solve(piece, board).expect("small board should solve");
            assert_eq!(
                solution.count(),
                brute_force_count(piece, board),
                "{piece:?} on {rows}×{cols}"
            );
        }
    }
}

#[test]
fn classic_board_solutions_are_valid_and_timed() {
    let board = Board::new(8, 8);
    for piece in Piece::ALL {
        let solution = solve(piece, board).expect("classic board should solve");
        assert!(board.is_valid_placements(&solution.placements));
        assert!(solution.duration.as_nanos() > 0);
        assert_eq!(solution.placements.len(), solution.count());
    }
}

#[test]
fn mixed_boards_match_exhaustive_search() {
    let boards = [(1, 1), (2, 2), (2, 3), (3, 3)];
    let selections = [
        vec![Piece::Knight, Piece::Pawn],
        vec![Piece::Knight, Piece::King],
        vec![Piece::Rook, Piece::Pawn],
        vec![Piece::Bishop, Piece::King],
        vec![Piece::Knight, Piece::Bishop, Piece::Pawn],
        Piece::ALL.to_vec(),
    ];

    for (rows, cols) in boards {
        let board = Board::new(rows, cols);
        for selection in &selections {
            let solution = solve_types(selection, board).expect("mixed board should solve");
            assert_eq!(
                solution.count(),
                brute_force_mixed_count(selection, board),
                "{selection:?} on {rows}×{cols}"
            );
            assert!(board.is_valid_placements(&solution.placements));
        }
    }
}

#[test]
fn mixed_classic_board_is_valid() {
    let board = Board::new(8, 8);
    let selection = [Piece::Knight, Piece::Pawn, Piece::King];
    let solution = solve_types(&selection, board).expect("mixed classic board should solve");
    assert!(board.is_valid_placements(&solution.placements));
    assert!(solution.duration.as_nanos() > 0);
    assert!(
        solution
            .piece_types()
            .iter()
            .all(|piece| selection.contains(piece))
    );
}

#[test]
fn all_combinations_solution_is_valid() {
    let board = Board::new(6, 6);
    let solution = solve_all_combinations(board).expect("all combinations should solve");
    assert!(board.is_valid_placements(&solution.placements));
    assert!(!solution.piece_types().is_empty());
    assert!(
        solution
            .piece_types()
            .iter()
            .all(|piece| Piece::ALL.contains(piece))
    );
}

#[test]
fn invalid_boards_are_rejected() {
    assert_eq!(
        solve(Piece::Knight, Board::new(0, 8)).unwrap_err(),
        SolveError::InvalidBoard { rows: 0, cols: 8 }
    );
    assert_eq!(
        solve(Piece::Knight, Board::new(MAX_BOARD_SIZE + 1, 8)).unwrap_err(),
        SolveError::TooLarge {
            rows: MAX_BOARD_SIZE + 1,
            cols: 8,
            max: MAX_BOARD_SIZE,
        }
    );
    assert_eq!(
        solve_types(
            &[Piece::Knight, Piece::Queen],
            Board::new(MAX_MIXED_BOARD_SIZE + 1, 8)
        )
        .unwrap_err(),
        SolveError::TooLargeForMixed {
            rows: MAX_MIXED_BOARD_SIZE + 1,
            cols: 8,
            max: MAX_MIXED_BOARD_SIZE,
        }
    );
    assert_eq!(
        solve_types(&[], Board::new(8, 8)).unwrap_err(),
        SolveError::NoPiecesSelected
    );
}

#[test]
fn solutions_are_sorted() {
    let solution = solve(Piece::Knight, Board::new(5, 7)).expect("board should solve");
    let sorted = {
        let mut placements = solution.placements.clone();
        placements.sort_unstable_by_key(|placement| {
            (placement.square.row, placement.square.col, placement.piece)
        });
        placements
    };
    assert_eq!(solution.placements, sorted);
    assert!(
        solution
            .placements
            .iter()
            .all(|placement| Board::new(5, 7).contains(placement.square))
    );
}

#[test]
fn square_helpers_cover_the_board() {
    let board = Board::new(3, 4);
    let squares = board.squares().collect::<Vec<_>>();
    assert_eq!(squares.len(), board.rows * board.cols);
    assert!(squares.contains(&Square::new(0, 0)));
    assert!(squares.contains(&Square::new(2, 3)));
    assert!(!board.contains(Square::new(3, 0)));
}

#[test]
fn queen_classic_board_has_all_optimal_solutions() {
    let board = Board::new(8, 8);
    let solutions = solve_all_solutions(Piece::Queen, board, 200).expect("queens should enumerate");
    assert_eq!(solutions.best_count(), 8);
    assert_eq!(solutions.solutions.len(), 92);
    assert!(!solutions.truncated);
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
}

#[test]
fn large_single_piece_enumeration_works() {
    let board = Board::new(MAX_BOARD_SIZE, MAX_BOARD_SIZE);
    let solutions = solve_all_solutions(Piece::Rook, board, 10).expect("rooks should enumerate");
    assert_eq!(solutions.best_count(), MAX_BOARD_SIZE);
    assert!(!solutions.is_empty());
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
}

#[test]
fn knight_classic_board_has_multiple_optimal_solutions() {
    let board = Board::new(8, 8);
    let solutions =
        solve_all_solutions(Piece::Knight, board, 50).expect("knights should enumerate");
    assert_eq!(solutions.best_count(), 32);
    assert!(solutions.solutions.len() >= 2);
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
}

#[test]
fn mixed_solutions_for_multiple_pieces_are_returned() {
    let board = Board::new(6, 6);
    let selection = [Piece::Knight, Piece::Bishop];
    let solutions =
        solve_all_solutions_types(&selection, board, 10).expect("mixed selection should enumerate");
    assert!(!solutions.is_empty());
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
    assert!(solutions.solutions.iter().all(|solution| {
        solution
            .piece_types()
            .iter()
            .all(|piece| selection.contains(piece))
    }));
}

#[test]
fn all_combinations_solutions_are_returned() {
    let board = Board::new(6, 6);
    let solutions =
        solve_all_combinations_solutions(board, 10).expect("all combinations should enumerate");
    assert!(!solutions.is_empty());
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
}

#[test]
#[ignore]
fn all_combinations_classic_board_enumerates() {
    let board = Board::new(8, 8);
    let solutions =
        solve_all_combinations_solutions(board, 5000).expect("all combinations should enumerate");
    assert!(!solutions.is_empty());
    assert!(
        solutions
            .solutions
            .iter()
            .all(|solution| board.is_valid_placements(&solution.placements))
    );
}
