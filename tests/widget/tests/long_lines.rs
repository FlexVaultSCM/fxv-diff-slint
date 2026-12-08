//! Lines far wider than anything the renderer can draw as one item.
//!
//! Slint's software renderer panics on anything drawn wider than 32,767 physical pixels, so a
//! row never draws anything wider than the view: its text goes out a piece at a time, and its
//! tint, highlights and selection are cut to what is on screen. These check the geometry of
//! that with the testing backend; `renderer.rs` draws it for real.

// == External Crates
use i_slint_backend_testing::ElementHandle;

// == Internal Crates
use fxv_diff_slint::{
    CodePosition, DisplayedRow, Document, LineEnding, PIECE_COLUMNS, RenderOptions, RowClass,
};
use fxv_diff_slint_tests::{Harness, harness_with_rows, settle};

/// Columns of the long line: far past the renderer's limit at any advance.
const LONG: usize = 100_000;

/// A pane holding one line of `LONG` columns and nothing else, so every piece of text on
/// screen is a piece of it.
fn long_line() -> Harness {
    let opts = RenderOptions::default();
    let row = DisplayedRow::line(
        1,
        Document::ONLY,
        &"x".repeat(LONG),
        LineEnding::None,
        &opts,
    );
    let h = harness_with_rows(vec![row], 1);
    settle();
    h
}

/// Every piece of text on screen, as (x, width), left to right.
fn long_pieces(h: &Harness) -> Vec<(f32, f32)> {
    let mut drawn: Vec<(f32, f32)> = ElementHandle::find_by_element_id(h, "RowView::i-content")
        .map(|e| (e.absolute_position().x, e.size().width))
        .collect();
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    drawn
}

fn scroll_to(h: &Harness, x: f32) {
    h.set_scroll_x(x);
    settle();
}

fn far_end(h: &Harness) -> f32 {
    -(h.get_scrollable_width() - h.get_visible_width())
}

#[test]
fn the_pane_cuts_pieces_at_the_same_column_as_the_crate() {
    let h = long_line();
    assert_eq!(h.get_piece_columns() as u32, PIECE_COLUMNS);
}

#[test]
fn a_long_line_can_be_scrolled_to_its_end() {
    let h = long_line();
    assert_eq!(
        h.get_scrollable_width(),
        h.get_gutter_width() + LONG as f32 * h.get_advance(),
        "the scroll range covers the whole line"
    );
    scroll_to(&h, far_end(&h));
    assert_eq!(h.get_scroll_x(), far_end(&h), "and the view gets there");
}

#[test]
fn only_the_pieces_near_the_view_are_drawn() {
    let h = long_line();
    let piece_width = PIECE_COLUMNS as f32 * h.get_advance();
    let most = (h.get_visible_width() / piece_width).ceil() as usize + 2;

    for scroll in [0.0, far_end(&h) / 2.0, far_end(&h)] {
        scroll_to(&h, scroll);
        let drawn = long_pieces(&h);
        assert!(!drawn.is_empty(), "something is drawn, scrolled {scroll}");
        assert!(
            drawn.len() <= most,
            "{} pieces of {} columns for a view of {}, scrolled {scroll}",
            drawn.len(),
            PIECE_COLUMNS,
            h.get_visible_width()
        );
    }
}

#[test]
fn the_pieces_in_view_sit_on_the_grid_and_cover_the_view() {
    let h = long_line();
    let piece_width = PIECE_COLUMNS as f32 * h.get_advance();

    for scroll in [0.0, (far_end(&h) / 2.0).round(), far_end(&h)] {
        scroll_to(&h, scroll);
        let drawn = long_pieces(&h);

        for (x, _) in &drawn {
            // Every piece of an all-ASCII line starts on a piece boundary.
            let column = (x - h.get_gutter_width() - scroll) / h.get_advance();
            assert_eq!(
                column % PIECE_COLUMNS as f32,
                0.0,
                "a piece at {x} is off the grid, scrolled {scroll}"
            );
        }
        for pair in drawn.windows(2) {
            assert_eq!(
                pair[1].0 - pair[0].0,
                piece_width,
                "pieces follow one another"
            );
        }

        let left = drawn.first().unwrap().0;
        let right = drawn.iter().map(|(x, w)| x + w).fold(f32::MIN, f32::max);
        assert!(
            left <= h.get_gutter_width().max(0.0),
            "nothing missing at the left: {left}, scrolled {scroll}"
        );
        assert!(
            right >= h.get_visible_width(),
            "nothing missing at the right: {right}, scrolled {scroll}"
        );
    }
}

#[test]
fn a_long_line_is_tinted_and_selected_only_across_the_view() {
    let opts = RenderOptions::default();
    let row = DisplayedRow {
        class: RowClass::ADDED,
        ..DisplayedRow::line(1, Document::ONLY, &"x".repeat(LONG), LineEnding::Lf, &opts)
    };
    let h = harness_with_rows(vec![row.clone(), row], 1);
    settle();
    // Both rows whole, so each is drawn from its first column to past its end.
    h.set_selection_anchor(CodePosition { row: 0, column: 0 });
    h.set_selection_focus(CodePosition {
        row: 1,
        column: LONG as i32,
    });

    for scroll in [0.0, far_end(&h) / 2.0, far_end(&h)] {
        scroll_to(&h, scroll);
        for id in ["RowView::i-body", "RowView::i-selection"] {
            for element in ElementHandle::find_by_element_id(&h, id) {
                let (x, width) = (element.absolute_position().x, element.size().width);
                assert!(
                    x >= 0.0,
                    "{id} starts at {x}, left of the view, scrolled {scroll}"
                );
                assert!(
                    x + width <= h.get_visible_width(),
                    "{id} ends at {}, right of the view, scrolled {scroll}",
                    x + width
                );
                assert!(width > 0.0, "{id} is drawn, scrolled {scroll}");
            }
        }
    }
}

#[test]
fn a_header_stays_at_the_left_edge_while_the_lines_scroll() {
    let opts = RenderOptions::default();
    let mut rows = vec![DisplayedRow {
        full_width: true,
        text: "src/main.rs".into(),
        ..DisplayedRow::blank(RowClass::HEADER)
    }];
    rows.push(DisplayedRow::line(
        1,
        Document::ONLY,
        &"x".repeat(LONG),
        LineEnding::None,
        &opts,
    ));
    let h = harness_with_rows(rows, 1);
    settle();

    let header = || {
        ElementHandle::find_by_element_id(&h, "RowView::i-header")
            .next()
            .expect("the header row draws its text")
            .absolute_position()
            .x
    };
    let before = header();
    scroll_to(&h, far_end(&h));
    assert_eq!(header(), before);
}
