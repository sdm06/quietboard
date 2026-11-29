use crate::pieces::Piece;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    pub row: usize,
    pub col: usize,
}

impl Square {
    pub fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub square: Square,
    pub piece: Piece,
}

impl Placement {
    pub fn new(square: Square, piece: Piece) -> Self {
        Self { square, piece }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
}

impl Board {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self { rows, cols }
    }

    pub fn squares(&self) -> impl Iterator<Item = Square> + '_ {
        (0..self.rows).flat_map(move |row| (0..self.cols).map(move |col| Square::new(row, col)))
    }

    pub fn contains(&self, square: Square) -> bool {
        square.row < self.rows && square.col < self.cols
    }

    pub fn parity(&self, square: Square) -> usize {
        (square.row + square.col) % 2
    }

    pub fn is_valid_solution(&self, piece: Piece, squares: &[Square]) -> bool {
        let placements = squares
            .iter()
            .map(|&square| Placement::new(square, piece))
            .collect::<Vec<_>>();
        self.is_valid_placements(&placements)
    }

    pub fn is_valid_placements(&self, placements: &[Placement]) -> bool {
        if !placements
            .iter()
            .all(|placement| self.contains(placement.square))
        {
            return false;
        }

        let mut occupied = std::collections::HashSet::new();
        for placement in placements {
            if !occupied.insert(placement.square) {
                return false;
            }
        }

        for (index, first) in placements.iter().enumerate() {
            for second in placements.iter().skip(index + 1) {
                if first.piece.conflicts(first.square, second.square)
                    || second.piece.conflicts(second.square, first.square)
                {
                    return false;
                }
            }
        }

        true
    }
}
