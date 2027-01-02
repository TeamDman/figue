//! Conservative lexer for Facet's human-readable output. Normal pretty strings
//! use raw delimiters for embedded quotes, but ordinary quoted strings may
//! contain unescaped backslashes. Opaque Debug values can also use escaped
//! delimiters. Explore both possible regular-string boundaries, protect their
//! union, and collapse only whitespace known to be outside all literals.
use std::{collections::HashSet, ops::Range};

pub(super) fn literal_ranges(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut openings = Vec::new();
    let mut doubles = Vec::new();
    let mut escaped_doubles = Vec::new();
    let mut escaped_singles = Vec::new();
    let mut backslash_parity = false;

    // Record quote candidates once; binary search for a closing quote instead
    // of repeatedly rescanning a long escaped Debug literal.
    for (i, byte) in bytes.iter().copied().enumerate() {
        match byte {
            b'"' => {
                openings.push((i, i, None));
                doubles.push(i);
                if !backslash_parity {
                    escaped_doubles.push(i);
                }
            }
            b'\'' => {
                openings.push((i, i, None));
                if !backslash_parity {
                    escaped_singles.push(i);
                }
            }
            b'r' => {
                let mut end = i + 1;
                while bytes.get(end) == Some(&b'#') {
                    end += 1;
                }
                if bytes.get(end) == Some(&b'"') {
                    openings.push((i, end, Some(end - i - 1)));
                }
            }
            _ => {}
        }
        backslash_parity = byte == b'\\' && !backslash_parity;
    }
    let mut ranges = Vec::new();
    let mut starts = vec![0];
    let mut visited = HashSet::new();
    while let Some(start) = starts.pop() {
        let idx = openings.partition_point(|(offset, _, _)| *offset < start);
        let Some(&(offset, quote, raw)) = openings.get(idx) else {
            continue;
        };
        if !visited.insert(idx) {
            continue;
        }
        let next = |positions: &[usize]| {
            positions
                .get(positions.partition_point(|i| *i <= quote))
                .map_or(bytes.len(), |i| i + 1)
        };
        if let Some(hashes) = raw {
            let end = doubles[doubles.partition_point(|i| *i <= quote)..]
                .iter()
                .find_map(|&i| {
                    let end = i.checked_add(1 + hashes)?;
                    bytes
                        .get(i + 1..end)
                        .filter(|suffix| suffix.iter().all(|byte| *byte == b'#'))
                        .map(|_| end)
                })
                .unwrap_or(bytes.len());
            ranges.push(offset..end);
            starts.push(end);
        } else if bytes[quote] == b'"' {
            let plain = next(&doubles);
            let escaped = next(&escaped_doubles);
            ranges.push(offset..plain.max(escaped));
            starts.push(plain);
            if escaped != plain {
                starts.push(escaped);
            }
        } else {
            let end = next(&escaped_singles);
            ranges.push(offset..end);
            starts.push(end);
        }
    }
    ranges.sort_unstable_by_key(|range| (range.start, range.end));
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(last) = merged.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}
