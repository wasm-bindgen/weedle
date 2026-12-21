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

/// Where the input stopped being WebIDL, and what was expected there
///
/// It is the furthest failure of the parse: of the alternatives of the
/// grammar, the one that got deepest into the input before it failed, a
/// failure that an optional or a repeated part of the grammar recovered from
/// included.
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
/// assert_eq!(error.line_column(source), (3, 1));
/// assert_eq!(error.to_string(), "expected `;` at byte 65");
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Error {
    offset: usize,
    // A reference keeps the error, and the cursor that carries one, small:
    // every parser that fails returns one.
    expected: &'static Expected,
}

impl Error {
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

    /// The line and the column of the failure in `source`, the input given to
    /// the parser. Both start at 1, and a column is a character.
    pub fn line_column(&self, source: &str) -> (usize, usize) {
        let before = &source.as_bytes()[..self.offset.min(source.len())];
        let line_start = before
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |newline| newline + 1);
        let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
        // A character is every byte but the continuation bytes of UTF-8.
        let column = before[line_start..]
            .iter()
            .filter(|&&byte| byte & 0xC0 != 0x80)
            .count()
            + 1;
        (line, column)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected {} at byte {}", self.expected, self.offset)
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
/// use weedle::{Cursor, Expected, Parse};
///
/// /// Parses `identifier, identifier`
/// struct Pair<'a>(Identifier<'a>, Identifier<'a>);
///
/// impl<'a> Parse<'a> for Pair<'a> {
///     fn parse_at(cursor: Cursor<'a>) -> weedle::Result<(Cursor<'a>, Self)> {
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
    furthest: Option<Error>,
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

    /// The error of a parser that fails here for want of `expected`: the
    /// furthest failure, which is one met on the way where that is further
    /// into the input, or is a rule that nothing was found of here.
    ///
    /// `expected` is a constant, as in `cursor.error(&Expected::Identifier)`.
    pub fn error(&self, expected: &'static Expected) -> Error {
        let offset = self.offset();
        match self.furthest {
            Some(furthest) if furthest.offset > offset => furthest,
            // What is expected next says more than what else could have come
            // before it, but less than the rule that could have.
            Some(furthest) if furthest.offset == offset && furthest.is_rule() => furthest,
            _ => Error { offset, expected },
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
    pub(crate) fn rule(&self, failure: Error, rule: &'static Expected) -> Error {
        let start = self.offset();
        let nothing_found = failure.offset == start
            || failure.offset > start && failure.offset == self.len - sp(self.rest).len();
        if nothing_found {
            Error {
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
    pub(crate) fn stuck(&self) -> Error {
        let offset = self.offset();
        match self.furthest {
            Some(furthest) if furthest.offset >= offset => furthest,
            _ => Error {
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
    type Failure = Error;

    // An error is the furthest failure where it is returned, so it replaces
    // the one of the cursor it is carried by.
    fn carry(self, failure: Error) -> Self {
        Cursor {
            furthest: Some(failure),
            ..self
        }
    }

    // The second alternative was given the failure of the first, so its own
    // is no less far. At one offset the first alternative is the one
    // reported, unless the second names a rule.
    fn either(self, first: Error, second: Error) -> Error {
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

    fn error(offset: usize) -> Error {
        Error {
            offset,
            expected: &Expected::Identifier,
        }
    }

    #[test]
    fn should_compute_line_and_column() {
        let source = "ab\ncd\n\nef";
        assert_eq!(error(0).line_column(source), (1, 1));
        assert_eq!(error(1).line_column(source), (1, 2));
        // A line ends with its `\n`.
        assert_eq!(error(2).line_column(source), (1, 3));
        assert_eq!(error(3).line_column(source), (2, 1));
        assert_eq!(error(6).line_column(source), (3, 1));
        assert_eq!(error(8).line_column(source), (4, 2));
    }

    #[test]
    fn should_compute_line_and_column_of_the_end_of_the_input() {
        assert_eq!(error(0).line_column(""), (1, 1));
        assert_eq!(error(3).line_column("ab\n"), (2, 1));
        assert_eq!(error(2).line_column("ab"), (1, 3));
        // An offset into another, longer input is the end of this one.
        assert_eq!(error(9).line_column("ab"), (1, 3));
    }

    #[test]
    fn should_count_a_column_in_characters() {
        assert_eq!(error(5).line_column("é—😀\né x"), (1, 3));
        assert_eq!(error(13).line_column("é—😀\né x"), (2, 3));
    }

    #[test]
    fn should_fail_with_the_furthest_failure() {
        let start = Cursor::new("a b");
        let token = &Expected::Token(";");
        let rule = &Expected::Rule("a rule");

        assert_eq!(
            start.error(token),
            Error {
                offset: 0,
                expected: token
            }
        );

        // A failure further into the input than the cursor is kept.
        let further = Error {
            offset: 2,
            expected: rule,
        };
        assert_eq!(start.carry(further).error(token), further);

        // At the offset of the cursor, what it expects replaces a token, but
        // not a rule.
        let here = Error {
            offset: 0,
            expected: &Expected::Identifier,
        };
        assert_eq!(start.carry(here).error(token).expected(), *token);
        let here = Error {
            offset: 0,
            expected: rule,
        };
        assert_eq!(start.carry(here).error(token).expected(), *rule);

        // A failure behind the cursor is replaced.
        let after = start.advance_to("b");
        assert_eq!(
            after.carry(here).error(token),
            Error {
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
        let at_start = Error {
            offset: 10,
            expected: token,
        };
        assert_eq!(
            start.rule(at_start, rule),
            Error {
                offset: 10,
                expected: rule
            }
        );

        let inside = Error {
            offset: 12,
            expected: token,
        };
        assert_eq!(start.rule(inside, rule), inside);
    }

    #[test]
    fn should_prefer_the_first_alternative_at_one_offset() {
        let cursor = Cursor::new("");
        let first = Error {
            offset: 1,
            expected: &Expected::Token("a"),
        };
        let second = Error {
            offset: 1,
            expected: &Expected::Token("b"),
        };
        let rule = Error {
            offset: 1,
            expected: &Expected::Rule("a rule"),
        };
        let further = Error {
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
