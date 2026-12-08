//! Drawing a long line with Slint's software renderer, which the testing backend does not do.
//!
//! The software renderer panics on anything drawn wider than 32,767 physical pixels. A row used
//! to draw its text and its tint as one item each, as wide as the longest line, so a line of a
//! few thousand columns crashed the window. This draws a line of 100,000 columns, about 800,000
//! pixels at a scale factor of 2, at both ends of its scroll range and in the middle.
//!
//! Its own test binary, because it installs its own platform: the testing backend's draws
//! nothing.

// == Std
use std::collections::HashMap;
use std::rc::Rc;

// == External Crates
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent, set_platform};
use slint::{ComponentHandle, PhysicalSize, PlatformError, Rgba8Pixel, SharedPixelBuffer};

// == Internal Crates
use fxv_diff_slint::{DisplayedRow, Document, LineEnding, RenderOptions, RowClass, RowModel};
use fxv_diff_slint_tests::Harness;

/// Columns of the long line.
const LONG: usize = 100_000;

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

/// How many pixels of the long line's row, in the right half of the view, differ from the
/// value most of them have: the glyphs, against the row's tint.
fn ink(pixels: &SharedPixelBuffer<Rgba8Pixel>, scale: f32, row_height: f32, view: f32) -> usize {
    let width = pixels.width() as usize;
    let bottom = (row_height * scale) as usize;
    let (left, right) = ((view / 2.0 * scale) as usize, (view * scale) as usize - 1);
    let band: Vec<Rgba8Pixel> = (0..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .map(|(x, y)| pixels.as_slice()[y * width + x])
        .collect();

    let mut counts = HashMap::new();
    for p in &band {
        *counts.entry((p.r, p.g, p.b)).or_insert(0usize) += 1;
    }
    let (background, _) = counts.into_iter().max_by_key(|(_, n)| *n).unwrap();
    band.iter()
        .filter(|p| (p.r, p.g, p.b) != background)
        .count()
}

#[test]
fn a_line_of_a_hundred_thousand_columns_draws_from_end_to_end_at_any_scale() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    set_platform(Box::new(Headless(window.clone())))
        .expect("the only platform this test binary sets");

    let opts = RenderOptions::default();
    // Every character drawn, so there is ink wherever the view is.
    let text: String = "abcdefghij".repeat(LONG / 10);
    let rows = vec![
        DisplayedRow {
            class: RowClass::ADDED,
            ..DisplayedRow::line(1, Document::ONLY, &text, LineEnding::None, &opts)
        },
        DisplayedRow::line(2, Document::ONLY, "short", LineEnding::None, &opts),
    ];
    let view = RowModel::from_rows(rows);

    let h = Harness::new().expect("creating the harness window");
    h.set_gutter_columns(1);
    h.set_longest_line_columns(view.longest_line_columns());
    h.set_rows(view.model());

    for scale in [1.0f32, 2.0] {
        window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
        window.set_size(PhysicalSize::new(
            (h.get_view_width() * scale) as u32,
            (400.0 * scale) as u32,
        ));
        h.show().unwrap();
        // One pass so the list knows how wide it is.
        h.window().take_snapshot().unwrap();
        let far = -(h.get_scrollable_width() - h.get_visible_width());
        assert!(
            h.get_scrollable_width() * scale > 32_767.0,
            "the line must be wider than the renderer's limit, or this proves nothing"
        );

        for scroll in [0.0, (far / 2.0).round(), far] {
            h.set_scroll_x(scroll);
            let pixels = h.window().take_snapshot().unwrap();
            let drawn = ink(&pixels, scale, h.get_row_height(), h.get_visible_width());
            assert!(
                drawn > 100,
                "the line's text is drawn at scale {scale}, scrolled {scroll}: {drawn} pixels"
            );
        }
        h.hide().unwrap();
    }
}
