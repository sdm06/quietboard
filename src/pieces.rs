use crate::board::Square;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Piece {
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
    Pawn,
}

impl Piece {
    pub const ALL: [Piece; 6] = [
        Self::Knight,
        Self::Bishop,
        Self::Rook,
        Self::Queen,
        Self::King,
        Self::Pawn,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Knight => "Knight",
            Self::Bishop => "Bishop",
            Self::Rook => "Rook",
            Self::Queen => "Queen",
            Self::King => "King",
            Self::Pawn => "Pawn",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Self::Knight => "♘",
            Self::Bishop => "♗",
            Self::Rook => "♖",
            Self::Queen => "♕",
            Self::King => "♔",
            Self::Pawn => "♙",
        }
    }

    pub fn method(self) -> &'static str {
        match self {
            Self::Knight => "Bipartite knight graph, maximum matching, and Kőnig's theorem.",
            Self::Bishop => "Maximum matching between the two diagonal families of each color.",
            Self::Rook => "One rook per row and column, up to the smaller board dimension.",
            Self::Queen => "Bitmask search with row, column, and diagonal conflict masks.",
            Self::King => "Every second row and column, so kings are never adjacent.",
            Self::Pawn => "Bipartite pawn-conflict graph by row parity and maximum matching.",
        }
    }

    pub fn attacks(self, from: Square, to: Square) -> bool {
        let row_diff = from.row.abs_diff(to.row);
        let col_diff = from.col.abs_diff(to.col);

        match self {
            Self::Knight => (row_diff == 1 && col_diff == 2) || (row_diff == 2 && col_diff == 1),
            Self::Bishop => row_diff == col_diff && row_diff > 0,
            Self::Rook => (row_diff == 0 && col_diff > 0) || (col_diff == 0 && row_diff > 0),
            Self::Queen => {
                (row_diff == col_diff && row_diff > 0)
                    || (row_diff == 0 && col_diff > 0)
                    || (col_diff == 0 && row_diff > 0)
            }
            Self::King => row_diff <= 1 && col_diff <= 1 && (from != to),
            Self::Pawn => from.row.checked_add(1) == Some(to.row) && col_diff == 1,
        }
    }

    pub fn conflicts(self, first: Square, second: Square) -> bool {
        self.attacks(first, second) || self.attacks(second, first)
    }
}
