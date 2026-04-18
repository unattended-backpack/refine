use anyhow::{bail, Result};

use crate::Edit;

pub fn apply_edits(source: &str, mut edits: Vec<Edit>) -> Result<String> {
    if edits.is_empty() {
        return Ok(source.to_string());
    }

    edits.sort_by_key(|e| e.range.start);
    for pair in edits.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.range.end > b.range.start {
            bail!(
                "overlapping edits: [{}..{}) and [{}..{})",
                a.range.start,
                a.range.end,
                b.range.start,
                b.range.end
            );
        }
    }

    for e in &edits {
        if e.range.end > source.len() {
            bail!(
                "edit range [{}..{}) exceeds source length {}",
                e.range.start,
                e.range.end,
                source.len()
            );
        }
        if !source.is_char_boundary(e.range.start) || !source.is_char_boundary(e.range.end) {
            bail!(
                "edit range [{}..{}) does not lie on char boundaries",
                e.range.start,
                e.range.end
            );
        }
    }

    let mut out = source.to_string();
    for e in edits.into_iter().rev() {
        out.replace_range(e.range, &e.replacement);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_edits_returns_source() {
        let out = apply_edits("hello", vec![]).unwrap();
        assert_eq!(out, "hello");
    }

    #[test]
    fn single_insertion() {
        let edits = vec![Edit {
            range: 5..5,
            replacement: " world".to_string(),
        }];
        let out = apply_edits("hello", edits).unwrap();
        assert_eq!(out, "hello world");
    }

    #[test]
    fn single_replacement() {
        let edits = vec![Edit {
            range: 0..5,
            replacement: "HELLO".to_string(),
        }];
        let out = apply_edits("hello world", edits).unwrap();
        assert_eq!(out, "HELLO world");
    }

    #[test]
    fn multiple_non_overlapping() {
        let edits = vec![
            Edit {
                range: 0..5,
                replacement: "HELLO".to_string(),
            },
            Edit {
                range: 6..11,
                replacement: "WORLD".to_string(),
            },
        ];
        let out = apply_edits("hello world", edits).unwrap();
        assert_eq!(out, "HELLO WORLD");
    }

    #[test]
    fn unsorted_input_still_works() {
        let edits = vec![
            Edit {
                range: 6..11,
                replacement: "WORLD".to_string(),
            },
            Edit {
                range: 0..5,
                replacement: "HELLO".to_string(),
            },
        ];
        let out = apply_edits("hello world", edits).unwrap();
        assert_eq!(out, "HELLO WORLD");
    }

    #[test]
    fn adjacent_edits_allowed() {
        let edits = vec![
            Edit {
                range: 0..1,
                replacement: "X".to_string(),
            },
            Edit {
                range: 1..2,
                replacement: "Y".to_string(),
            },
        ];
        let out = apply_edits("ab", edits).unwrap();
        assert_eq!(out, "XY");
    }

    #[test]
    fn overlapping_edits_error() {
        let edits = vec![
            Edit {
                range: 0..3,
                replacement: "X".to_string(),
            },
            Edit {
                range: 2..4,
                replacement: "Y".to_string(),
            },
        ];
        let err = apply_edits("abcd", edits).unwrap_err();
        assert!(err.to_string().contains("overlapping"));
    }

    #[test]
    fn out_of_bounds_error() {
        let edits = vec![Edit {
            range: 0..100,
            replacement: "X".to_string(),
        }];
        assert!(apply_edits("abc", edits).is_err());
    }
}
