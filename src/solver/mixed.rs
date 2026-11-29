use crate::board::{Board, Placement, Square};
use crate::pieces::Piece;
use std::collections::HashMap;

const PIECE_COUNT: usize = 6;
const SEARCH_ORDER: [usize; PIECE_COUNT] = [5, 0, 1, 2, 3, 4];
const BLOCK_SIZE: usize = 4;

type AttackMask = Vec<u64>;
type AttackMasks = Vec<[[AttackMask; PIECE_COUNT]; PIECE_COUNT]>;
type SmallAttackTable = [[[u16; PIECE_COUNT]; PIECE_COUNT]; BLOCK_SIZE * BLOCK_SIZE];

struct SmallRules<'a> {
    piece_mask: u8,
    table: &'a SmallAttackTable,
}

struct SearchState {
    squares: Vec<Square>,
    rows: usize,
    cols: usize,
    processed: Vec<bool>,
    blocked: Vec<u8>,
    block_bounds: Vec<usize>,
    block_cache: HashMap<(usize, usize, [u8; BLOCK_SIZE * BLOCK_SIZE]), usize>,
    small_tables: HashMap<(usize, usize), SmallAttackTable>,
    chosen: Vec<Placement>,
    best: Vec<Placement>,
    solutions: Vec<Vec<Placement>>,
    limit: usize,
    piece_mask: u8,
}

pub(crate) fn solve_mixed(board: Board, pieces: &[Piece]) -> Vec<Placement> {
    enumerate_solutions(board, pieces, 1)
        .into_iter()
        .next()
        .unwrap_or_default()
}

pub(crate) fn enumerate_solutions(
    board: Board,
    pieces: &[Piece],
    limit: usize,
) -> Vec<Vec<Placement>> {
    let squares = board.squares().collect::<Vec<_>>();
    let attack_masks = build_attack_masks(&squares);
    let piece_mask = mask_for_pieces(pieces);
    let degrees = build_degrees(&squares, piece_mask);
    let block_count = board.rows.div_ceil(BLOCK_SIZE) * board.cols.div_ceil(BLOCK_SIZE);
    let mut state = SearchState {
        squares,
        rows: board.rows,
        cols: board.cols,
        processed: Vec::new(),
        blocked: Vec::new(),
        block_bounds: vec![0; block_count],
        block_cache: HashMap::new(),
        small_tables: HashMap::new(),
        chosen: Vec::new(),
        best: Vec::new(),
        solutions: Vec::new(),
        limit: limit.max(1),
        piece_mask,
    };
    state.processed = vec![false; state.squares.len()];
    state.blocked = vec![0; state.squares.len()];
    let greedy = greedy_seed(&mut state, &attack_masks);
    state.best = greedy.clone();
    state.blocked.fill(0);
    for block in 0..state.block_bounds.len() {
        refresh_block(&mut state, block);
    }

    search(&mut state, &attack_masks, &degrees);
    if state.solutions.is_empty() {
        state.solutions.push(greedy);
    }

    for solution in &mut state.solutions {
        sort_placements(solution);
    }
    state.solutions
}

fn sort_placements(placements: &mut [Placement]) {
    placements.sort_unstable_by_key(|placement| {
        (placement.square.row, placement.square.col, placement.piece)
    });
}

fn greedy_seed(state: &mut SearchState, attack_masks: &AttackMasks) -> Vec<Placement> {
    let mut greedy = Vec::new();

    for index in 0..state.squares.len() {
        let candidates = state.piece_mask & !state.blocked[index];
        let Some(piece_index) = SEARCH_ORDER
            .iter()
            .copied()
            .find(|piece_index| candidates & (1u8 << piece_index) != 0)
        else {
            continue;
        };

        greedy.push(Placement::new(
            state.squares[index],
            Piece::ALL[piece_index],
        ));
        let _ = block_conflicts(state, index, piece_index, attack_masks);
    }

    greedy
}

fn mask_for_pieces(pieces: &[Piece]) -> u8 {
    pieces
        .iter()
        .fold(0, |mask, &piece| mask | piece_bit(piece))
}

fn piece_bit(piece: Piece) -> u8 {
    match piece {
        Piece::Knight => 1 << 0,
        Piece::Bishop => 1 << 1,
        Piece::Rook => 1 << 2,
        Piece::Queen => 1 << 3,
        Piece::King => 1 << 4,
        Piece::Pawn => 1 << 5,
    }
}

fn conflicts(first: Piece, first_square: Square, second: Piece, second_square: Square) -> bool {
    first.conflicts(first_square, second_square) || second.conflicts(second_square, first_square)
}

fn build_attack_masks(squares: &[Square]) -> AttackMasks {
    squares
        .iter()
        .enumerate()
        .map(|(first_index, &first_square)| {
            let word_count = squares.len().div_ceil(64);
            let mut by_placed_type: [[AttackMask; PIECE_COUNT]; PIECE_COUNT] =
                std::array::from_fn(|_| std::array::from_fn(|_| vec![0u64; word_count]));
            for (placed_index, &placed_piece) in Piece::ALL.iter().enumerate() {
                for (candidate_index, &candidate_piece) in Piece::ALL.iter().enumerate() {
                    for (square_index, &candidate_square) in squares.iter().enumerate() {
                        if square_index == first_index {
                            continue;
                        }
                        if conflicts(
                            placed_piece,
                            first_square,
                            candidate_piece,
                            candidate_square,
                        ) {
                            by_placed_type[placed_index][candidate_index][square_index / 64] |=
                                1u64 << (square_index % 64);
                        }
                    }
                }
            }
            by_placed_type
        })
        .collect()
}

fn build_degrees(squares: &[Square], piece_mask: u8) -> Vec<usize> {
    squares
        .iter()
        .map(|&square| {
            squares
                .iter()
                .filter(|&other| {
                    *other != square
                        && (0..PIECE_COUNT).any(|index| {
                            piece_mask & (1u8 << index) != 0
                                && conflicts(Piece::ALL[index], square, Piece::ALL[index], *other)
                        })
                })
                .count()
        })
        .collect()
}

fn search(state: &mut SearchState, attack_masks: &AttackMasks, degrees: &[usize]) {
    record_solution(state);

    let potential = state.chosen.len() + upper_bound(state);
    if potential < state.best.len() {
        return;
    }
    if potential == state.best.len() && (state.limit == 1 || state.solutions.len() >= state.limit) {
        return;
    }

    let mut chosen_square = None;
    let mut fewest_options = usize::MAX;
    let mut strongest_degree = 0usize;

    for (index, &degree) in degrees.iter().enumerate() {
        if state.processed[index] {
            continue;
        }

        let candidates = state.piece_mask & !state.blocked[index];
        if candidates == 0 {
            continue;
        }

        let option_count = candidates.count_ones() as usize;
        if option_count < fewest_options
            || (option_count == fewest_options && degree > strongest_degree)
        {
            chosen_square = Some(index);
            fewest_options = option_count;
            strongest_degree = degree;
        }
    }

    let Some(index) = chosen_square else {
        return;
    };

    let candidates = state.piece_mask & !state.blocked[index];
    let square = state.squares[index];

    for &piece_index in &SEARCH_ORDER {
        let piece_bit = 1u8 << piece_index;
        if candidates & piece_bit == 0 {
            continue;
        }

        state.processed[index] = true;
        state
            .chosen
            .push(Placement::new(square, Piece::ALL[piece_index]));
        let changes = block_conflicts(state, index, piece_index, attack_masks);
        let mut blocks = vec![square_block(state, index)];
        for &(target, _) in &changes {
            add_unique_block(&mut blocks, square_block(state, target));
        }
        let old_bounds = capture_block_bounds(state, &blocks);
        for &(block, _) in &old_bounds {
            refresh_block(state, block);
        }

        search(state, attack_masks, degrees);

        restore_conflicts(&mut state.blocked, changes);
        restore_block_bounds(state, old_bounds);
        state.chosen.pop();
        state.processed[index] = false;
    }

    let block = square_block(state, index);
    let old_bound = (block, state.block_bounds[block]);
    state.processed[index] = true;
    refresh_block(state, block);
    search(state, attack_masks, degrees);
    state.block_bounds[block] = old_bound.1;
    state.processed[index] = false;
}

fn record_solution(state: &mut SearchState) {
    let chosen_len = state.chosen.len();
    let best_len = state.best.len();

    if chosen_len > best_len {
        state.best = state.chosen.clone();
        state.solutions.clear();
    } else if chosen_len < best_len || state.solutions.len() >= state.limit {
        return;
    }

    if state.solutions.len() < state.limit {
        state.solutions.push(state.chosen.clone());
    }
}

fn upper_bound(state: &SearchState) -> usize {
    let block_bound: usize = state.block_bounds.iter().sum();
    if state.piece_mask != piece_bit(Piece::Rook) && state.piece_mask != piece_bit(Piece::Queen) {
        return block_bound;
    }

    let mut active_rows = vec![false; state.rows];
    let mut active_cols = vec![false; state.cols];
    for (index, &processed) in state.processed.iter().enumerate() {
        if processed || state.piece_mask & state.blocked[index] != 0 {
            continue;
        }
        let square = state.squares[index];
        active_rows[square.row] = true;
        active_cols[square.col] = true;
    }

    let line_bound = active_rows
        .iter()
        .filter(|&&active| active)
        .count()
        .min(active_cols.iter().filter(|&&active| active).count());
    block_bound.min(line_bound)
}

fn square_block(state: &SearchState, square_index: usize) -> usize {
    let blocks_per_row = state.cols.div_ceil(BLOCK_SIZE);
    let row = square_index / state.cols;
    let col = square_index % state.cols;
    (row / BLOCK_SIZE) * blocks_per_row + col / BLOCK_SIZE
}

fn add_unique_block(blocks: &mut Vec<usize>, block: usize) {
    if !blocks.contains(&block) {
        blocks.push(block);
    }
}

fn capture_block_bounds(state: &SearchState, blocks: &[usize]) -> Vec<(usize, usize)> {
    blocks
        .iter()
        .map(|&block| (block, state.block_bounds[block]))
        .collect()
}

fn restore_block_bounds(state: &mut SearchState, old_bounds: Vec<(usize, usize)>) {
    for (block, bound) in old_bounds {
        state.block_bounds[block] = bound;
    }
}

fn refresh_block(state: &mut SearchState, block: usize) {
    let key = block_key(state, block);
    let (row_start, col_start, row_end, col_end) = block_range(state, block);
    let height = row_end - row_start;
    let width = col_end - col_start;
    let cache_key = (height, width, key);

    let bound = if let Some(&bound) = state.block_cache.get(&cache_key) {
        bound
    } else {
        let indices = block_indices(height, width, &key);
        let bound = {
            let table = state
                .small_tables
                .entry((height, width))
                .or_insert_with(|| build_small_table(height, width));
            let rules = SmallRules {
                piece_mask: state.piece_mask,
                table,
            };
            small_block_max(&indices, &key, &rules)
        };
        state.block_cache.insert(cache_key, bound);
        bound
    };

    state.block_bounds[block] = bound;
}

fn block_range(state: &SearchState, block: usize) -> (usize, usize, usize, usize) {
    let blocks_per_row = state.cols.div_ceil(BLOCK_SIZE);
    let row_start = (block / blocks_per_row) * BLOCK_SIZE;
    let col_start = (block % blocks_per_row) * BLOCK_SIZE;
    (
        row_start,
        col_start,
        (row_start + BLOCK_SIZE).min(state.rows),
        (col_start + BLOCK_SIZE).min(state.cols),
    )
}

fn block_key(state: &SearchState, block: usize) -> [u8; BLOCK_SIZE * BLOCK_SIZE] {
    let (row_start, col_start, row_end, col_end) = block_range(state, block);
    let mut key = [0u8; BLOCK_SIZE * BLOCK_SIZE];
    let mut offset = 0;

    for row in row_start..row_end {
        for col in col_start..col_end {
            let index = row * state.cols + col;
            key[offset] = if state.processed[index] {
                0
            } else {
                state.piece_mask & !state.blocked[index]
            };
            offset += 1;
        }
    }

    key
}

fn block_indices(height: usize, width: usize, key: &[u8; BLOCK_SIZE * BLOCK_SIZE]) -> Vec<usize> {
    (0..height * width)
        .filter(|&offset| key[offset] != 0)
        .collect()
}

fn build_small_table(rows: usize, cols: usize) -> SmallAttackTable {
    let mut table = [[[0u16; PIECE_COUNT]; PIECE_COUNT]; BLOCK_SIZE * BLOCK_SIZE];

    for (index, entry) in table.iter_mut().enumerate().take(rows * cols) {
        let from = Square::new(index / cols, index % cols);
        for (placed_index, &placed_piece) in Piece::ALL.iter().enumerate() {
            for (candidate_index, &candidate_piece) in Piece::ALL.iter().enumerate() {
                for other in 0..rows * cols {
                    if other == index {
                        continue;
                    }
                    let to = Square::new(other / cols, other % cols);
                    if conflicts(placed_piece, from, candidate_piece, to) {
                        entry[placed_index][candidate_index] |= 1u16 << other;
                    }
                }
            }
        }
    }

    table
}

fn small_block_max(
    indices: &[usize],
    allowed: &[u8; BLOCK_SIZE * BLOCK_SIZE],
    rules: &SmallRules,
) -> usize {
    let mut blocked = [0u8; BLOCK_SIZE * BLOCK_SIZE];
    let mut remaining = [0usize; BLOCK_SIZE * BLOCK_SIZE];
    remaining[..indices.len()].copy_from_slice(indices);
    let mut best = 0;

    small_search(
        &mut blocked,
        allowed,
        rules,
        &mut remaining,
        indices.len(),
        0,
        &mut best,
    );
    best
}

fn small_search(
    blocked: &mut [u8; BLOCK_SIZE * BLOCK_SIZE],
    allowed: &[u8; BLOCK_SIZE * BLOCK_SIZE],
    rules: &SmallRules,
    remaining: &mut [usize; BLOCK_SIZE * BLOCK_SIZE],
    remaining_len: usize,
    chosen: usize,
    best: &mut usize,
) {
    if chosen > *best {
        *best = chosen;
    }
    if chosen + remaining_len <= *best {
        return;
    }

    let mut chosen_position = None;
    let mut fewest_options = usize::MAX;

    for (position, &index) in remaining.iter().enumerate().take(remaining_len) {
        let candidates = allowed[index] & !blocked[index];
        if candidates == 0 {
            continue;
        }

        let option_count = candidates.count_ones() as usize;
        if option_count < fewest_options {
            chosen_position = Some(position);
            fewest_options = option_count;
        }
    }

    let Some(position) = chosen_position else {
        return;
    };

    let index = remaining[position];
    remaining[position] = remaining[remaining_len - 1];
    let next_len = remaining_len - 1;
    for &piece_index in &SEARCH_ORDER {
        let piece_bit = 1u8 << piece_index;
        if allowed[index] & !blocked[index] & piece_bit == 0 {
            continue;
        }

        let changes = apply_small_conflicts(blocked, rules, index, piece_index);
        small_search(
            blocked,
            allowed,
            rules,
            remaining,
            next_len,
            chosen + 1,
            best,
        );
        restore_conflicts(blocked, changes);
    }

    small_search(blocked, allowed, rules, remaining, next_len, chosen, best);
    remaining[next_len] = index;
}

fn apply_small_conflicts(
    blocked: &mut [u8; BLOCK_SIZE * BLOCK_SIZE],
    rules: &SmallRules,
    square_index: usize,
    piece_index: usize,
) -> Vec<(usize, u8)> {
    let mut changes = Vec::new();

    for (candidate_index, &candidate_mask) in
        rules.table[square_index][piece_index].iter().enumerate()
    {
        let candidate_bit = 1u8 << candidate_index;
        if rules.piece_mask & candidate_bit == 0 {
            continue;
        }

        let mut affected = candidate_mask as u32;
        while affected != 0 {
            let target = affected.trailing_zeros() as usize;
            let previous = blocked[target];
            changes.push((target, previous));
            blocked[target] |= candidate_bit;
            affected &= affected - 1;
        }
    }

    changes
}

fn block_conflicts(
    state: &mut SearchState,
    square_index: usize,
    piece_index: usize,
    attack_masks: &AttackMasks,
) -> Vec<(usize, u8)> {
    apply_conflicts(
        &mut state.blocked,
        state.piece_mask,
        square_index,
        piece_index,
        attack_masks,
    )
}

fn apply_conflicts(
    blocked: &mut [u8],
    piece_mask: u8,
    square_index: usize,
    piece_index: usize,
    attack_masks: &AttackMasks,
) -> Vec<(usize, u8)> {
    let mut changes = Vec::new();

    for (candidate_index, candidate_words) in
        attack_masks[square_index][piece_index].iter().enumerate()
    {
        let candidate_bit = 1u8 << candidate_index;
        if piece_mask & candidate_bit == 0 {
            continue;
        }

        for (word_index, &word) in candidate_words.iter().enumerate() {
            let mut affected = word;
            while affected != 0 {
                let target = word_index * 64 + affected.trailing_zeros() as usize;
                let previous = blocked[target];
                changes.push((target, previous));
                blocked[target] |= candidate_bit;
                affected &= affected - 1;
            }
        }
    }

    changes
}

fn restore_conflicts(blocked: &mut [u8], changes: Vec<(usize, u8)>) {
    for (index, previous) in changes.into_iter().rev() {
        blocked[index] = previous;
    }
}
