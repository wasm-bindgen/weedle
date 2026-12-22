/// The input past the whitespace and the comments it starts with.
pub(crate) fn sp(input: &str) -> &str {
    let bytes = input.as_bytes();
    let mut at = 0;
    loop {
        match bytes.get(at) {
            Some(b'\t' | b'\n' | b'\r' | b' ') => at += 1,
            Some(b'/') => {
                let comment = &input[at..];
                let len = if comment.starts_with("//") {
                    // A line comment ends with its line, or with the input.
                    Some(comment.find('\n').map_or(comment.len(), |end| end + 1))
                } else if let Some(text) = comment.strip_prefix("/*") {
                    text.find("*/").map(|end| end + 4)
                } else {
                    None
                };
                match len {
                    Some(len) => at += len,
                    // A block comment left open is no comment.
                    None => break,
                }
            }
            _ => break,
        }
    }
    // Only ASCII was skipped, so `at` is on a character boundary.
    &input[at..]
}

#[cfg(test)]
mod test {
    use super::sp;

    #[test]
    fn should_skip_whitespace_and_comments() {
        assert_eq!(sp(" \t\r\n// a\n/* b\n */ /**/x /* c */"), "x /* c */");
        assert_eq!(sp("x"), "x");
        assert_eq!(sp(""), "");
    }

    #[test]
    fn should_skip_line_comment_that_ends_the_input() {
        assert_eq!(sp("// a"), "");
        assert_eq!(sp(" //"), "");
    }

    #[test]
    fn should_not_skip_block_comment_left_open() {
        assert_eq!(sp(" /* a"), "/* a");
        assert_eq!(sp("/*/"), "/*/");
    }

    #[test]
    fn should_not_skip_slash() {
        assert_eq!(sp(" / /"), "/ /");
        assert_eq!(sp("/"), "/");
    }
}
