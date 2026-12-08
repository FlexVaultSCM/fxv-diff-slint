//! A long row's text cut into pieces the pane can draw one at a time.
//!
//! Slint's software renderer panics on anything drawn wider than 32,767 physical pixels, and
//! one text item as wide as a long line crosses that at a few thousand columns. So a row draws
//! only the pieces that overlap the view, each a few thousand pixels at most, and how long the
//! line is stops mattering.
//!
//! Piece `k` begins at the first character cluster that starts at or after column
//! `k * PIECE_COLUMNS`, and runs to where piece `k + 1` begins. That lets the pane find the
//! pieces for a scroll position by division, with no search: the piece under column `c` is
//! piece `c / PIECE_COLUMNS`, or the one before it when a wide character straddles the
//! boundary.

// == External Crates
use unicode_segmentation::UnicodeSegmentation;

// == Internal Crates
use crate::text::display_width;

/// How many display columns a piece spans.
///
/// Mirrored by `CodePieces.columns` in `ui/internal/types.slint`, which the pane divides by;
/// a test asserts the two agree. Large enough that a pane shows two or three pieces at once,
/// small enough that a piece stays well under the renderer's limit at any likely scale factor
/// and font size: 256 columns of a 20px advance at a scale factor of 4 is 20,480 pixels.
pub const PIECE_COLUMNS: u32 = 256;

/// One piece of a row's display text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece<'a> {
    pub text: &'a str,
    /// The display column the piece starts at.
    pub column: u32,
    /// How many display columns its text occupies.
    pub columns: u32,
}

/// Cuts display text into pieces, or returns none when it fits in one.
///
/// None rather than one, so the common case of a short line costs the row nothing: the pane
/// draws the row's whole text when it has no pieces.
///
/// Cuts only between grapheme clusters, so a combining mark stays with its base character and
/// an emoji sequence joined by zero-width joiners stays whole. A cluster wider than a whole
/// piece leaves the boundaries it covers with empty pieces, so that piece `k` is still found
/// at index `k`.
pub fn pieces(text: &str) -> Vec<Piece<'_>> {
    // A character never occupies more columns than it has bytes, so text no longer in bytes
    // than a piece is wide fits in one without measuring it.
    if text.len() <= PIECE_COLUMNS as usize {
        return Vec::new();
    }

    let mut cut = Vec::new();
    let (mut start_byte, mut start_column, mut column) = (0, 0, 0);
    for (byte, cluster) in text.grapheme_indices(true) {
        if column >= next_boundary(cut.len()) {
            cut.push(Piece {
                text: &text[start_byte..byte],
                column: start_column,
                columns: column - start_column,
            });
            while next_boundary(cut.len()) <= column {
                cut.push(Piece {
                    text: "",
                    column,
                    columns: 0,
                });
            }
            start_byte = byte;
            start_column = column;
        }
        column += display_width(cluster) as u32;
    }

    if cut.is_empty() {
        // Wide in bytes but not in columns, as text outside ASCII often is.
        return Vec::new();
    }
    cut.push(Piece {
        text: &text[start_byte..],
        column: start_column,
        columns: column - start_column,
    });
    cut
}

/// The column the piece after the first `count` begins at or after.
fn next_boundary(count: usize) -> u32 {
    (count as u32 + 1) * PIECE_COLUMNS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks what every cut must satisfy, whatever the text.
    fn assert_well_formed(text: &str, cut: &[Piece]) {
        let joined: String = cut.iter().map(|p| p.text).collect();
        assert_eq!(joined, text, "the pieces put back together are the text");
        for (k, piece) in cut.iter().enumerate() {
            assert!(
                piece.column >= k as u32 * PIECE_COLUMNS,
                "piece {k} starts at {} before its boundary",
                piece.column
            );
            assert_eq!(piece.columns, display_width(piece.text) as u32);
        }
        let total: u32 = cut.iter().map(|p| p.columns).sum();
        assert_eq!(
            total,
            display_width(text) as u32,
            "no column lost or counted twice"
        );
    }

    #[test]
    fn a_line_that_fits_in_one_piece_is_not_cut() {
        assert!(pieces(&"x".repeat(PIECE_COLUMNS as usize)).is_empty());
        assert!(pieces("").is_empty());
    }

    #[test]
    fn a_line_wide_in_bytes_but_not_in_columns_is_not_cut() {
        // Each "é" is two bytes and one column.
        let text = "é".repeat(200);
        assert!(text.len() > PIECE_COLUMNS as usize);
        assert!(pieces(&text).is_empty());
    }

    #[test]
    fn a_long_line_is_cut_at_each_boundary() {
        let text = "x".repeat(PIECE_COLUMNS as usize * 3 + 10);
        let cut = pieces(&text);

        assert_eq!(cut.len(), 4);
        let starts: Vec<u32> = cut.iter().map(|p| p.column).collect();
        assert_eq!(starts, [0, 256, 512, 768]);
        assert_eq!(cut[3].columns, 10);
        assert_well_formed(&text, &cut);
    }

    #[test]
    fn a_wide_character_on_a_boundary_stays_in_the_piece_before() {
        // 255 narrow columns, then a two-column character over the boundary at 256.
        let text = format!("{}中{}", "x".repeat(255), "y".repeat(300));
        let cut = pieces(&text);

        assert!(cut[0].text.ends_with('中'));
        assert_eq!(cut[0].columns, 257);
        assert_eq!(cut[1].column, 257, "the next piece starts after it");
        assert_well_formed(&text, &cut);
    }

    #[test]
    fn a_combining_mark_is_never_separated_from_its_base() {
        // "e" plus a combining acute accent, the base at column 255 and the mark after it.
        let text = format!("{}e\u{301}{}", "x".repeat(255), "y".repeat(300));
        let cut = pieces(&text);

        assert!(cut[0].text.ends_with("e\u{301}"));
        assert!(!cut[1].text.starts_with('\u{301}'));
        assert_well_formed(&text, &cut);
    }

    #[test]
    fn an_emoji_sequence_is_never_split_at_its_joiner() {
        // A family emoji, three people joined by zero-width joiners, starting at column 254.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let text = format!("{}{family}{}", "x".repeat(254), "y".repeat(300));
        let cut = pieces(&text);

        assert!(cut[0].text.ends_with(family));
        assert_well_formed(&text, &cut);
    }

    #[test]
    fn a_cluster_wider_than_a_piece_leaves_empty_pieces_behind_it() {
        // One cluster of 300 joined emoji over columns 1..601, so none starts in 256..512.
        let joined = vec!["\u{1f600}"; 300].join("\u{200d}");
        let text = format!("x{joined}{}", "y".repeat(300));
        let cut = pieces(&text);

        assert_eq!(cut[1].text, "", "boundary 256 falls inside the cluster");
        assert!(cut[2].column >= 512);
        assert_well_formed(&text, &cut);
    }

    #[test]
    fn a_line_of_a_hundred_thousand_columns_is_cut_into_pieces_at_their_boundaries() {
        let text = "a".repeat(100_000);
        let cut = pieces(&text);

        assert_eq!(cut.len(), 100_000usize.div_ceil(PIECE_COLUMNS as usize));
        assert_well_formed(&text, &cut);
    }
}
