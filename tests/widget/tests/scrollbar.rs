//! Dragging the thumb of the shared horizontal scrollbar.
//!
//! The thumb has to stay under the pointer, however far the content runs: a long line makes the
//! content hundreds of thousands of pixels wide, and every pixel of thumb travel then stands for
//! hundreds of pixels of content.

// == External Crates
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

// == Internal Crates
use fxv_diff_slint_tests::{ScrollbarHarness, scrollbar_harness, settle};

/// The harness's track, and the thumb a 400 px view of 100,000 px gets: its 24 px least.
const TRACK: f32 = 400.0;
const THUMB: f32 = 24.0;
const RANGE: f32 = 100_000.0 - 400.0;

fn send(h: &ScrollbarHarness, event: WindowEvent) {
    h.window().dispatch_event(event);
    settle();
}

fn press(h: &ScrollbarHarness, x: f32) {
    send(
        h,
        WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, 5.0),
            button: PointerEventButton::Left,
        },
    );
}

fn move_to(h: &ScrollbarHarness, x: f32) {
    send(
        h,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, 5.0),
        },
    );
}

fn release(h: &ScrollbarHarness, x: f32) {
    send(
        h,
        WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, 5.0),
            button: PointerEventButton::Left,
        },
    );
}

/// The scroll position that puts the thumb's left edge `travel` pixels along the track.
fn scrolled_by(travel: f32) -> f32 {
    -(travel * RANGE / (TRACK - THUMB)).min(RANGE)
}

#[test]
fn the_thumb_moves_with_the_pointer_at_a_steady_rate() {
    let h = scrollbar_harness();
    press(&h, 12.0);
    for step in 1..=10_u8 {
        let travel = f32::from(step) * 10.0;
        move_to(&h, 12.0 + travel);
        let at = h.get_scroll_x();
        assert!(
            (at - scrolled_by(travel)).abs() < 1.0,
            "after {travel} px the view is at {at} px, not {} px",
            scrolled_by(travel)
        );
    }
    release(&h, 112.0);
}

#[test]
fn a_drag_from_where_the_view_already_is_starts_from_there() {
    let h = scrollbar_harness();
    h.set_scroll_x(scrolled_by(100.0));
    settle();
    press(&h, 112.0);
    move_to(&h, 132.0);
    assert!((h.get_scroll_x() - scrolled_by(120.0)).abs() < 1.0);
    move_to(&h, 102.0);
    assert!((h.get_scroll_x() - scrolled_by(90.0)).abs() < 1.0);
    release(&h, 102.0);
}

#[test]
fn a_drag_past_either_end_stops_at_that_end() {
    let h = scrollbar_harness();
    press(&h, 12.0);
    move_to(&h, 1_000.0);
    assert!((h.get_scroll_x() + RANGE).abs() < 0.01);
    move_to(&h, -1_000.0);
    assert!(h.get_scroll_x().abs() < 0.01);
    release(&h, -1_000.0);
}
