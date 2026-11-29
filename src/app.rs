use crate::board::Board;
use crate::pieces::Piece;
use crate::solver::{
    DEFAULT_SOLUTION_LIMIT, MAX_BOARD_SIZE, MAX_MIXED_BOARD_SIZE, MAX_SOLUTION_LIMIT, Solution,
    SolutionSet, solve_all_combinations_solutions, solve_all_solutions_types,
};
use eframe::egui;
use std::collections::HashMap;
use std::time::{Duration, Instant};

struct QuietBoardApp {
    rows: usize,
    cols: usize,
    selected_pieces: Vec<Piece>,
    all_types: bool,
    auto_solve: bool,
    solution_limit: usize,
    solution_set: Option<SolutionSet>,
    solution_index: usize,
    playing: bool,
    last_advance: Option<Instant>,
    error: Option<String>,
    dirty: bool,
}

impl Default for QuietBoardApp {
    fn default() -> Self {
        let mut app = Self {
            rows: 8,
            cols: 8,
            selected_pieces: vec![Piece::Knight],
            all_types: false,
            auto_solve: false,
            solution_limit: DEFAULT_SOLUTION_LIMIT,
            solution_set: None,
            solution_index: 0,
            playing: false,
            last_advance: None,
            error: None,
            dirty: false,
        };
        app.resolve();
        app
    }
}

impl eframe::App for QuietBoardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.heading("QuietBoard");
        ui.label("Maximum non-attacking pieces, solved exactly on the selected board.");
        ui.add_space(8.0);

        ui.columns(2, |columns| {
            self.controls_ui(&mut columns[0]);
            self.board_ui(&mut columns[1]);
            self.result_ui(&mut columns[1]);
        });

        if self.playing
            && self
                .solution_set
                .as_ref()
                .is_some_and(|set| set.solutions.len() > 1)
        {
            let ready = self
                .last_advance
                .is_none_or(|instant| instant.elapsed() >= Duration::from_millis(700));
            if ready {
                self.next_solution();
                self.last_advance = Some(Instant::now());
            }
            ui.ctx().request_repaint();
        }

        if self.auto_solve && self.dirty {
            self.resolve();
        }
    }
}

impl QuietBoardApp {
    fn board(&self) -> Board {
        Board::new(self.rows, self.cols)
    }

    fn effective_piece_count(&self) -> usize {
        if self.all_types {
            Piece::ALL.len()
        } else {
            self.selected_pieces.len()
        }
    }

    fn selection_label(&self) -> String {
        if self.all_types {
            "All combinations".to_string()
        } else {
            self.selected_pieces
                .iter()
                .map(|piece| piece.name())
                .collect::<Vec<_>>()
                .join(" + ")
        }
    }

    fn current_solution(&self) -> Option<&Solution> {
        self.solution_set
            .as_ref()?
            .solutions
            .get(self.solution_index)
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.error = None;
    }

    fn set_board_size(&mut self, rows: usize, cols: usize) {
        if self.rows != rows || self.cols != cols {
            self.rows = rows;
            self.cols = cols;
            self.mark_dirty();
        }
    }

    fn toggle_piece(&mut self, piece: Piece) {
        self.all_types = false;
        if self.selected_pieces.contains(&piece) {
            if self.selected_pieces.len() > 1 {
                self.selected_pieces.retain(|selected| *selected != piece);
            }
        } else {
            self.selected_pieces.push(piece);
            self.selected_pieces.sort_by_key(|selected| {
                Piece::ALL
                    .iter()
                    .position(|candidate| candidate == selected)
                    .unwrap_or(usize::MAX)
            });
        }
        self.mark_dirty();
    }

    fn set_all_types(&mut self, enabled: bool) {
        self.all_types = enabled;
        self.mark_dirty();
    }

    fn next_solution(&mut self) {
        if let Some(set) = &self.solution_set
            && !set.solutions.is_empty()
        {
            self.solution_index = (self.solution_index + 1) % set.solutions.len();
        }
    }

    fn previous_solution(&mut self) {
        if let Some(set) = &self.solution_set
            && !set.solutions.is_empty()
        {
            self.solution_index =
                (self.solution_index + set.solutions.len() - 1) % set.solutions.len();
        }
    }

    fn resolve(&mut self) {
        let result = if self.all_types {
            solve_all_combinations_solutions(self.board(), self.solution_limit)
        } else {
            solve_all_solutions_types(&self.selected_pieces, self.board(), self.solution_limit)
        };

        match result {
            Ok(solution_set) => {
                self.solution_set = Some(solution_set);
                self.solution_index = 0;
                self.playing = false;
                self.last_advance = None;
                self.error = None;
                self.dirty = false;
            }
            Err(error) => {
                self.error = Some(error.to_string());
                self.playing = false;
                self.dirty = false;
            }
        }
    }

    fn controls_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Controls");
        ui.add_space(4.0);

        ui.label("Board size");
        ui.horizontal(|ui| {
            let mut rows = self.rows;
            ui.label("Rows");
            if ui
                .add(
                    egui::DragValue::new(&mut rows)
                        .speed(0.05)
                        .range(1..=MAX_BOARD_SIZE),
                )
                .changed()
            {
                self.set_board_size(rows, self.cols);
            }
        });
        ui.horizontal(|ui| {
            let mut cols = self.cols;
            ui.label("Cols");
            if ui
                .add(
                    egui::DragValue::new(&mut cols)
                        .speed(0.05)
                        .range(1..=MAX_BOARD_SIZE),
                )
                .changed()
            {
                self.set_board_size(self.rows, cols);
            }
        });
        if ui.button("Reset to 8×8").clicked() {
            self.set_board_size(8, 8);
        }

        ui.add_space(10.0);
        ui.label("Allowed pieces");
        ui.horizontal_wrapped(|ui| {
            for piece in Piece::ALL {
                let selected = self.all_types || self.selected_pieces.contains(&piece);
                let label = format!("{} {}", piece.glyph(), piece.name());
                if ui.selectable_label(selected, label).clicked() {
                    self.toggle_piece(piece);
                }
            }
        });
        if ui
            .selectable_label(self.all_types, "All combinations (best mixed result)")
            .clicked()
        {
            self.set_all_types(!self.all_types);
        }
        ui.label(format!("Selection: {}", self.selection_label()));

        if self.effective_piece_count() > 1
            && (self.rows > MAX_MIXED_BOARD_SIZE || self.cols > MAX_MIXED_BOARD_SIZE)
        {
            ui.add_space(4.0);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "Mixed solving is capped at {MAX_MIXED_BOARD_SIZE}×{MAX_MIXED_BOARD_SIZE}."
                ),
            );
        }

        ui.add_space(10.0);
        ui.label("Solution limit");
        let mut limit = self.solution_limit;
        if ui
            .add(
                egui::DragValue::new(&mut limit)
                    .speed(1.0)
                    .range(1..=MAX_SOLUTION_LIMIT),
            )
            .changed()
        {
            self.solution_limit = limit;
            self.mark_dirty();
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let text = if self.solution_set.is_some() {
                "Solve again"
            } else {
                "Solve"
            };
            if ui
                .add(egui::Button::new(text).min_size(egui::vec2(110.0, 34.0)))
                .clicked()
            {
                self.resolve();
            }
        });

        let mut auto_solve = self.auto_solve;
        if ui
            .checkbox(&mut auto_solve, "Auto-solve on change")
            .changed()
        {
            self.auto_solve = auto_solve;
            if auto_solve {
                self.dirty = true;
            }
        }
    }

    fn board_ui(&self, ui: &mut egui::Ui) {
        ui.heading("Board");
        let Some(solution) = self.current_solution() else {
            ui.label("No valid result to display yet.");
            return;
        };

        let placements = solution
            .placements
            .iter()
            .map(|placement| (placement.square, placement.piece))
            .collect::<HashMap<_, _>>();
        let rows = solution.board.rows as f32;
        let cols = solution.board.cols as f32;
        let cell = (ui.available_width().max(120.0) / cols)
            .min(420.0 / rows)
            .min(56.0);
        let width = cell * cols;
        let height = cell * rows;
        let left_pad = (ui.available_width() - width).max(0.0) / 2.0;

        ui.add_space(left_pad);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        let painter = ui.painter();
        let origin = rect.min;

        for row in 0..solution.board.rows {
            for col in 0..solution.board.cols {
                let cell_rect = egui::Rect::from_min_size(
                    egui::pos2(origin.x + col as f32 * cell, origin.y + row as f32 * cell),
                    egui::vec2(cell, cell),
                );
                let light = (row + col) % 2 == 0;
                let fill = if light {
                    egui::Color32::from_rgb(238, 218, 185)
                } else {
                    egui::Color32::from_rgb(125, 85, 55)
                };
                painter.rect_filled(cell_rect, 0.0, fill);

                let square = crate::board::Square::new(row, col);
                if let Some(piece) = placements.get(&square) {
                    let color = if light {
                        egui::Color32::from_gray(25)
                    } else {
                        egui::Color32::WHITE
                    };
                    painter.text(
                        cell_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        piece.glyph(),
                        egui::FontId::proportional(cell * 0.62),
                        color,
                    );
                }
            }
        }
    }

    fn result_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.heading("Result");

        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if self.dirty {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Parameters changed — press Solve to update.",
            );
        }

        let has_multiple_solutions = self
            .solution_set
            .as_ref()
            .is_some_and(|set| set.solutions.len() > 1);

        if has_multiple_solutions {
            ui.horizontal(|ui| {
                if ui.button("Previous").clicked() {
                    self.previous_solution();
                }
                if ui.button("Next").clicked() {
                    self.next_solution();
                }
                let mut playing = self.playing;
                let play_label = if playing { "Pause" } else { "Play" };
                if ui.button(play_label).clicked() {
                    playing = !playing;
                    self.playing = playing;
                    self.last_advance = Some(Instant::now());
                }
            });
        }

        if let Some(set) = &self.solution_set {
            if self.error.is_some() {
                ui.label("Last valid result");
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(set.best_count().to_string())
                        .size(30.0)
                        .strong(),
                );
                ui.label(format!("pieces on {}×{}", set.board.rows, set.board.cols));
            });
            ui.label(format!(
                "Solution {} of {}",
                self.solution_index + 1,
                set.solutions.len()
            ));
            ui.label(format!(
                "Enumerated in {:.3} ms",
                set.duration.as_secs_f64() * 1000.0
            ));
            if set.truncated {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("Showing the first {} arrangements.", set.solutions.len()),
                );
            }
            ui.label(set.method);
        }

        if let Some(solution) = self.current_solution() {
            let types = solution
                .piece_types()
                .iter()
                .map(|piece| format!("{} {}", piece.glyph(), piece.name()))
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(format!("Types: {types}"));
        }
    }
}

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "QuietBoard",
        options,
        Box::new(|_cc| Ok(Box::new(QuietBoardApp::default()))),
    )
}
