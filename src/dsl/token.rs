use std::fmt;

/// Source location in the input text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub line: usize,   // 1-based line number
    pub col: usize,    // 1-based column number
    pub len: usize,    // length in bytes
}

/// A token with its source location.
#[derive(Debug, Clone, PartialEq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub span: Span,
}

/// A parse error with location and optional suggestion.
#[derive(Debug, Clone)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
    pub source_line: String,
    pub suggestion: Option<String>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Error at line {}:", self.span.line)?;
        writeln!(f, "   |")?;
        writeln!(f, "{:>3} | {}", self.span.line, self.source_line)?;

        // Caret pointer
        let padding = self.span.col.saturating_sub(1);
        let carets = "^".repeat(self.span.len.max(1));
        writeln!(f, "   | {}{} {}", " ".repeat(padding), carets, self.message)?;

        if let Some(ref suggestion) = self.suggestion {
            writeln!(f, "   | hint: {}", suggestion)?;
        }
        Ok(())
    }
}

/// Tokenize an input string into Tokens with span information.
pub fn tokenize(input: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    for (line_idx, line) in input.lines().enumerate() {
        let line_num = line_idx + 1;
        let mut col = 1;
        for segment in line.split_whitespace() {
            // Find the actual column of this segment in the line
            let byte_offset = line[col - 1..].find(segment).unwrap_or(0);
            let actual_col = col + byte_offset;
            tokens.push(Token {
                text: segment,
                span: Span {
                    line: line_num,
                    col: actual_col,
                    len: segment.len(),
                },
            });
            col = actual_col + segment.len();
        }
    }
    tokens
}

/// Simple Levenshtein distance for did-you-mean suggestions.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a_len = a.len();
    let b_len = b.len();
    if a_len == 0 { return b_len; }
    if b_len == 0 { return a_len; }

    let mut prev: Vec<usize> = (0..=b_len).collect();
    let mut curr = vec![0; b_len + 1];

    for (i, ca) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.chars().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            curr[j + 1] = (prev[j] + cost)
                .min(prev[j + 1] + 1)
                .min(curr[j] + 1);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_len]
}

/// Find the closest match from a list of candidates.
/// Returns None if no candidate is within max_distance.
pub fn suggest_closest<'a>(input: &str, candidates: &[&'a str], max_distance: usize) -> Option<&'a str> {
    let input_lower = input.to_lowercase();
    candidates
        .iter()
        .filter_map(|&c| {
            let dist = levenshtein(&input_lower, &c.to_lowercase());
            if dist <= max_distance { Some((c, dist)) } else { None }
        })
        .min_by_key(|&(_, d)| d)
        .map(|(c, _)| c)
}

/// Known instrument names for suggestions.
pub const KNOWN_INSTRUMENTS: &[&str] = &[
    "guitar", "acoustic_guitar", "piano", "drums", "water", "rain", "wind", "leaf", "grass",
    "leaves", "tree", "banyan", "synth", "lead", "bass", "pad", "chip",
    "chiptune", "eguitar", "electric_guitar", "bass_guitar", "bass_gtr",
    "violin", "strings",
];

/// Known chord qualities for suggestions.
pub const KNOWN_CHORD_QUALITIES: &[&str] = &[
    "maj", "m", "min", "7", "maj7", "m7", "min7", "dim", "aug", "sus2", "sus4",
];

/// Known drum symbols for suggestions.
pub const KNOWN_DRUM_SYMBOLS: &[&str] = &["K", "S", "H", "O", "C", "_"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_levenshtein() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("", "abc"), 3);
        assert_eq!(levenshtein("abc", "abc"), 0);
    }

    #[test]
    fn test_suggest_closest() {
        assert_eq!(suggest_closest("gitar", KNOWN_INSTRUMENTS, 2), Some("guitar"));
        assert_eq!(suggest_closest("pano", KNOWN_INSTRUMENTS, 2), Some("piano"));
        assert_eq!(suggest_closest("xyz123", KNOWN_INSTRUMENTS, 2), None);
    }

    #[test]
    fn test_tokenize() {
        let tokens = tokenize("C4:q D4:h\nE4:w");
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0].text, "C4:q");
        assert_eq!(tokens[0].span.line, 1);
        assert_eq!(tokens[1].text, "D4:h");
        assert_eq!(tokens[2].text, "E4:w");
        assert_eq!(tokens[2].span.line, 2);
    }

    #[test]
    fn test_parse_error_display() {
        let err = ParseError {
            span: Span { line: 5, col: 15, len: 4 },
            message: "unknown chord quality 'Xmaj'".to_string(),
            source_line: "    C4:q D4:q Xmaj:h G4:q".to_string(),
            suggestion: Some("did you mean 'maj', 'min', or 'm7'?".to_string()),
        };
        let output = format!("{}", err);
        assert!(output.contains("Error at line 5:"));
        assert!(output.contains("^^^^"));
        assert!(output.contains("hint:"));
    }
}
