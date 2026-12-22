use crate::whitespace::sp;
use std::fmt;

/// What a parser expected to find where it failed
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Expected {
    /// A keyword or a punctuation token, by its text. Ex: `interface`, `;`
    Token(&'static str),
    /// An identifier
    Identifier,
    /// An integer literal
    Integer,
    /// A floating point literal
    Float,
    /// A string literal
    String,
    /// The end of the input
    EndOfInput,
    /// A grammar rule nothing of which was found. Ex: `a definition`,
    /// `an interface member`
    Rule(&'static str),
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expected::Token(token) => write!(f, "`{}`", token),
            Expected::Identifier => f.write_str("an identifier"),
            Expected::Integer => f.write_str("an integer"),
            Expected::Float => f.write_str("a float"),
            Expected::String => f.write_str("a string"),
            Expected::EndOfInput => f.write_str("the end of the input"),
            Expected::Rule(rule) => f.write_str(rule),
        }
    }
}

/// Where a parser failed, and what it expected there
///
/// It is the furthest failure of the parse: of the alternatives of the
/// grammar, the one that got deepest into the input before it failed, a
/// failure that an optional or a repeated part of the grammar recovered from
/// included.
///
/// A failure is what [`Parse::parse_at`](crate::Parse::parse_at) returns,
/// small as every parser that fails returns one. In the source it is of, it
/// is an [`Error`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Failure {
    offset: usize,
    // A reference keeps the failure, and the cursor that carries one, small.
    expected: &'static Expected,
}

impl Failure {
    /// The byte offset of the failure into the input given to the parser
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// What the parser expected at [`offset`](Self::offset)
    pub fn expected(&self) -> Expected {
        *self.expected
    }

    fn is_rule(&self) -> bool {
        matches!(self.expected, Expected::Rule(_))
    }
}

/// Where the input stopped being WebIDL, and what was expected there
///
/// It displays as a code frame: what was expected, the line and the column,
/// and the lines of the source that lead to it. It keeps those lines, so it
/// borrows nothing of the source.
///
/// ### Example
///
/// ```
/// use weedle::Expected;
///
/// let source = "interface Window {\n    readonly attribute Storage sessionStorage\n};";
/// let error = weedle::parse(source).unwrap_err();
///
/// assert_eq!(error.expected(), Expected::Token(";"));
/// assert_eq!((error.line(), error.column()), (3, 1));
/// assert_eq!(
///     error.to_string(),
///     "\
/// expected `;`
///  --> 3:1
///   |
/// 1 | interface Window {
/// 2 |     readonly attribute Storage sessionStorage
/// 3 | };
///   | ^"
/// );
/// ```
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct Error {
    failure: Failure,
    line: usize,
    column: usize,
    // The line of the failure and the lines before it that the frame shows,
    // without the line break that ends the last.
    lines: Box<str>,
}

/// The lines a frame shows before the one of the failure: what is missing is
/// often missing from the end of the line before.
const CONTEXT_LINES: usize = 2;

impl Error {
    /// The error `failure` is in `source`, the input given to the parser that
    /// failed with it
    pub fn new(failure: Failure, source: &str) -> Self {
        let bytes = source.as_bytes();
        let offset = failure.offset.min(bytes.len());
        let before = &bytes[..offset];
        let start_of_line = |end: usize| {
            bytes[..end]
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |newline| newline + 1)
        };
        let line_start = start_of_line(offset);
        let line_end = bytes[offset..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(bytes.len(), |newline| offset + newline);
        let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
        // A character is every byte but the continuation bytes of UTF-8.
        let column = before[line_start..]
            .iter()
            .filter(|&&byte| byte & 0xC0 != 0x80)
            .count()
            + 1;
        let mut frame_start = line_start;
        for _ in 0..CONTEXT_LINES.min(line - 1) {
            frame_start = start_of_line(frame_start - 1);
        }
        // A frame doesn't open on a blank line.
        while frame_start < line_start {
            let end = frame_start + source[frame_start..].find('\n').unwrap_or(0);
            if !source[frame_start..end].trim().is_empty() {
                break;
            }
            frame_start = end + 1;
        }
        Error {
            failure,
            line,
            column,
            lines: source[frame_start..line_end].into(),
        }
    }

    /// The byte offset of the failure into the input given to the parser
    pub fn offset(&self) -> usize {
        self.failure.offset
    }

    /// What the parser expected at [`offset`](Self::offset)
    pub fn expected(&self) -> Expected {
        self.failure.expected()
    }

    /// The line of the failure, from 1
    pub fn line(&self) -> usize {
        self.line
    }

    /// The column of the failure in its line, from 1, in characters
    pub fn column(&self) -> usize {
        self.column
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        error.failure
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = || {
            self.lines
                .split('\n')
                .map(|line| line.trim_end_matches('\r'))
        };
        let first = self.line + 1 - lines().count();
        let gutter = self.line.to_string().len();

        writeln!(f, "expected {}", self.failure.expected)?;
        writeln!(f, "{:gutter$}--> {}:{}", "", self.line, self.column)?;
        writeln!(f, "{:gutter$} |", "")?;
        for (index, line) in lines().enumerate() {
            write!(f, "{:>gutter$} |", first + index)?;
            if !line.is_empty() {
                write!(f, " {}", line)?;
            }
            writeln!(f)?;
        }
        write!(f, "{:gutter$} | ", "")?;
        // A tab is as wide under the line as it is in it.
        let failed = lines().next_back().unwrap_or_default();
        for character in failed.chars().take(self.column - 1) {
            f.write_str(if character == '\t' { "\t" } else { " " })?;
        }
        f.write_str("^")
    }
}

// The frame, as it is what `unwrap` and an error returned from `main` print.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Error {}

/// A position in the input being parsed, and the furthest failure met on the
/// way to it
///
/// [`Parse::parse_at`](crate::Parse::parse_at) takes a cursor and returns the
/// one past what it parsed. A parser that goes on after a part of it fails,
/// to an alternative or past an optional part, keeps that failure in the
/// cursor, so that the error of a parse is the furthest failure of all it
/// tried and not that of the parser that gave up last.
///
/// ### Example
///
/// ```
/// use weedle::common::Identifier;
/// use weedle::{Cursor, Expected, Failure, Parse};
///
/// /// Parses `identifier, identifier`
/// struct Pair<'a>(Identifier<'a>, Identifier<'a>);
///
/// impl<'a> Parse<'a> for Pair<'a> {
///     fn parse_at(cursor: Cursor<'a>) -> Result<(Cursor<'a>, Self), Failure> {
///         let (cursor, first) = Identifier::parse_at(cursor)?;
///         let (cursor, _) = <weedle::term!(,)>::parse_at(cursor)?;
///         let (cursor, second) = Identifier::parse_at(cursor)?;
///         Ok((cursor, Pair(first, second)))
///     }
/// }
///
/// let error = Pair::parse("first second").err().unwrap();
/// assert_eq!((error.offset(), error.expected()), (6, Expected::Token(",")));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    rest: &'a str,
    // Of the whole input, which offsets are counted from the start of.
    len: usize,
    furthest: Option<Failure>,
}

impl<'a> Cursor<'a> {
    /// The cursor at the start of `input`
    pub fn new(input: &'a str) -> Self {
        Cursor {
            rest: input,
            len: input.len(),
            furthest: None,
        }
    }

    /// The input left to parse
    pub fn rest(&self) -> &'a str {
        self.rest
    }

    /// The byte offset of the cursor into the input
    pub fn offset(&self) -> usize {
        self.len - self.rest.len()
    }

    /// The failure of a parser that fails here for want of `expected`: the
    /// furthest failure, which is one met on the way where that is further
    /// into the input, or is a rule that nothing was found of here.
    ///
    /// `expected` is a constant, as in `cursor.fail(&Expected::Identifier)`.
    pub fn fail(&self, expected: &'static Expected) -> Failure {
        let offset = self.offset();
        match self.furthest {
            Some(furthest) if furthest.offset > offset => furthest,
            // What is expected next says more than what else could have come
            // before it, but less than the rule that could have.
            Some(furthest) if furthest.offset == offset && furthest.is_rule() => furthest,
            _ => Failure { offset, expected },
        }
    }

    pub(crate) fn skip_whitespace(self) -> Self {
        Cursor {
            rest: sp(self.rest),
            ..self
        }
    }

    /// The cursor at `rest`, the end of the input left to parse here.
    pub(crate) fn advance_to(self, rest: &'a str) -> Self {
        debug_assert!(self.rest.ends_with(rest));
        Cursor { rest, ..self }
    }

    /// The failure of the rule `rule` that began here. Where nothing of the
    /// rule was found, the rule is what was expected: at one offset the name
    /// of the outermost rule is reported, not the token its first alternative
    /// begins with.
    pub(crate) fn rule(&self, failure: Failure, rule: &'static Expected) -> Failure {
        let start = self.offset();
        let nothing_found = failure.offset == start
            || failure.offset > start && failure.offset == self.len - sp(self.rest).len();
        if nothing_found {
            Failure {
                offset: failure.offset,
                expected: rule,
            }
        } else {
            failure
        }
    }

    /// The error of a list an item of which matched without consuming
    /// anything, which would repeat forever: what the item passed over, if
    /// that failed here.
    pub(crate) fn stuck(&self) -> Failure {
        let offset = self.offset();
        match self.furthest {
            Some(furthest) if furthest.offset >= offset => furthest,
            _ => Failure {
                offset,
                expected: &Expected::Rule("a list item"),
            },
        }
    }
}

/// What the combinators parse: a [`Cursor`], which carries the failure of
/// what they backtrack from, or the text of a token, which fails as a whole.
pub(crate) trait Backtrack: Copy {
    type Failure: Copy;

    /// The input, for what is parsed in place of what failed with `failure`.
    fn carry(self, failure: Self::Failure) -> Self;

    /// The failure of two alternatives that both failed.
    fn either(self, first: Self::Failure, second: Self::Failure) -> Self::Failure;
}

impl Backtrack for Cursor<'_> {
    type Failure = Failure;

    // An error is the furthest failure where it is returned, so it replaces
    // the one of the cursor it is carried by.
    fn carry(self, failure: Failure) -> Self {
        Cursor {
            furthest: Some(failure),
            ..self
        }
    }

    // The second alternative was given the failure of the first, so its own
    // is no less far. At one offset the first alternative is the one
    // reported, unless the second names a rule.
    fn either(self, first: Failure, second: Failure) -> Failure {
        if second.offset == first.offset && (first.is_rule() || !second.is_rule()) {
            first
        } else {
            second
        }
    }
}

impl Backtrack for &str {
    type Failure = ();

    fn carry(self, (): ()) -> Self {
        self
    }

    fn either(self, (): (), (): ()) {}
}

#[cfg(test)]
mod test {
    use super::*;

    fn failure(offset: usize) -> Failure {
        Failure {
            offset,
            expected: &Expected::Identifier,
        }
    }

    fn line_column(offset: usize, source: &str) -> (usize, usize) {
        let error = Error::new(failure(offset), source);
        (error.line(), error.column())
    }

    fn frame(offset: usize, source: &str) -> String {
        Error::new(failure(offset), source).to_string()
    }

    #[test]
    fn should_compute_line_and_column() {
        let source = "ab\ncd\n\nef";
        assert_eq!(line_column(0, source), (1, 1));
        assert_eq!(line_column(1, source), (1, 2));
        // A line ends with its `\n`.
        assert_eq!(line_column(2, source), (1, 3));
        assert_eq!(line_column(3, source), (2, 1));
        assert_eq!(line_column(6, source), (3, 1));
        assert_eq!(line_column(8, source), (4, 2));
    }

    #[test]
    fn should_compute_line_and_column_of_the_end_of_the_input() {
        assert_eq!(line_column(0, ""), (1, 1));
        assert_eq!(line_column(3, "ab\n"), (2, 1));
        assert_eq!(line_column(2, "ab"), (1, 3));
        // An offset into another, longer input is the end of this one.
        assert_eq!(line_column(9, "ab"), (1, 3));
    }

    #[test]
    fn should_count_a_column_in_characters() {
        assert_eq!(line_column(5, "é—😀\né x"), (1, 3));
        assert_eq!(line_column(13, "é—😀\né x"), (2, 3));
    }

    #[test]
    fn should_frame_the_line_and_the_two_before_it() {
        let source = "one\ntwo\nthree\nfour\nfive";
        assert_eq!(
            frame(16, source),
            "\
expected an identifier
 --> 4:3
  |
2 | two
3 | three
4 | four
  |   ^"
        );
        assert_eq!(
            frame(5, source),
            "\
expected an identifier
 --> 2:2
  |
1 | one
2 | two
  |  ^"
        );
    }

    #[test]
    fn should_frame_the_end_of_the_input() {
        assert_eq!(
            frame(0, ""),
            "expected an identifier\n --> 1:1\n  |\n1 |\n  | ^"
        );
        assert_eq!(
            frame(3, "ab\n"),
            "expected an identifier\n --> 2:1\n  |\n1 | ab\n2 |\n  | ^"
        );
    }

    #[test]
    fn should_align_the_gutter_and_the_caret() {
        let source = "\n".repeat(7) + "x\n\n\ta\tb\r\n";
        assert_eq!(
            frame(13, &source),
            "\
expected an identifier
  --> 10:4
   |
 8 | x
 9 |
10 | \ta\tb
   | \t \t^"
        );
        // A frame doesn't open on a blank line.
        assert_eq!(
            frame(8, "x\n \r\n\n  y"),
            "expected an identifier\n --> 4:3\n  |\n4 |   y\n  |   ^"
        );
        // A caret is under a character, however many bytes it is.
        assert_eq!(
            frame(5, "é—😀 x"),
            "expected an identifier\n --> 1:3\n  |\n1 | é—😀 x\n  |   ^"
        );
    }

    #[test]
    fn should_debug_as_it_displays() {
        let error = Error::new(failure(1), "ab");
        assert_eq!(format!("{:?}", error), error.to_string());
    }

    #[test]
    fn should_fail_with_the_furthest_failure() {
        let start = Cursor::new("a b");
        let token = &Expected::Token(";");
        let rule = &Expected::Rule("a rule");

        assert_eq!(
            start.fail(token),
            Failure {
                offset: 0,
                expected: token
            }
        );

        // A failure further into the input than the cursor is kept.
        let further = Failure {
            offset: 2,
            expected: rule,
        };
        assert_eq!(start.carry(further).fail(token), further);

        // At the offset of the cursor, what it expects replaces a token, but
        // not a rule.
        let here = Failure {
            offset: 0,
            expected: &Expected::Identifier,
        };
        assert_eq!(start.carry(here).fail(token).expected(), *token);
        let here = Failure {
            offset: 0,
            expected: rule,
        };
        assert_eq!(start.carry(here).fail(token).expected(), *rule);

        // A failure behind the cursor is replaced.
        let after = start.advance_to("b");
        assert_eq!(
            after.carry(here).fail(token),
            Failure {
                offset: 2,
                expected: token
            }
        );
    }

    #[test]
    fn should_name_a_rule_nothing_of_which_is_found() {
        let start = Cursor::new("  /* c */ a b");
        let rule = &Expected::Rule("a rule");
        let token = &Expected::Token(";");

        // The rule begins past the whitespace and the comments.
        let at_start = Failure {
            offset: 10,
            expected: token,
        };
        assert_eq!(
            start.rule(at_start, rule),
            Failure {
                offset: 10,
                expected: rule
            }
        );

        let inside = Failure {
            offset: 12,
            expected: token,
        };
        assert_eq!(start.rule(inside, rule), inside);
    }

    #[test]
    fn should_prefer_the_first_alternative_at_one_offset() {
        let cursor = Cursor::new("");
        let first = Failure {
            offset: 1,
            expected: &Expected::Token("a"),
        };
        let second = Failure {
            offset: 1,
            expected: &Expected::Token("b"),
        };
        let rule = Failure {
            offset: 1,
            expected: &Expected::Rule("a rule"),
        };
        let further = Failure {
            offset: 2,
            expected: &Expected::Token("b"),
        };

        assert_eq!(cursor.either(first, second), first);
        assert_eq!(cursor.either(first, rule), rule);
        assert_eq!(cursor.either(rule, second), rule);
        assert_eq!(cursor.either(first, further), further);
    }

    #[test]
    fn should_display_what_is_expected() {
        let display = |expected: Expected| expected.to_string();
        assert_eq!(display(Expected::Token("interface")), "`interface`");
        assert_eq!(display(Expected::Identifier), "an identifier");
        assert_eq!(display(Expected::Integer), "an integer");
        assert_eq!(display(Expected::Float), "a float");
        assert_eq!(display(Expected::String), "a string");
        assert_eq!(display(Expected::EndOfInput), "the end of the input");
        assert_eq!(display(Expected::Rule("a definition")), "a definition");
    }
}
