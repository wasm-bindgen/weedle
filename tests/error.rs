use weedle::types::SequenceType;
use weedle::{Expected, Parse};

fn error(source: &str) -> (usize, Expected) {
    let error = weedle::parse(source).unwrap_err();
    (error.offset(), error.expected())
}

#[test]
fn should_report_a_bad_member_of_an_interface() {
    assert_eq!(
        error("interface A { attribute long x; 123 };"),
        (32, Expected::Rule("an interface member"))
    );
}

#[test]
fn should_report_the_token_a_member_breaks_at() {
    assert_eq!(
        error("interface A { attribute sequence<long x; };"),
        (38, Expected::Token(">"))
    );
    assert_eq!(
        error("interface A { attribute long x };"),
        (31, Expected::Token(";"))
    );
    assert_eq!(
        error("interface A { const long x = ; };"),
        (29, Expected::Rule("a constant value"))
    );
}

#[test]
fn should_report_a_bad_argument_of_an_operation() {
    assert_eq!(
        error("interface A { undefined f(long a, 5); };"),
        (34, Expected::Rule("an argument"))
    );
    assert_eq!(
        error("interface A { undefined f(long a b); };"),
        (33, Expected::Token(")"))
    );
    assert_eq!(
        error("interface A { undefined f(optional long a = @); };"),
        (44, Expected::Rule("a default value"))
    );
    assert_eq!(
        error("interface A { undefined f(long); };"),
        (30, Expected::Identifier)
    );
}

#[test]
fn should_report_a_bad_dictionary_member() {
    assert_eq!(
        error("dictionary D { long x; 5 y; };"),
        (23, Expected::Rule("a dictionary member"))
    );
    assert_eq!(
        error("dictionary D { required 5 y; };"),
        (24, Expected::Rule("a type"))
    );
    assert_eq!(
        error("dictionary D { long x = ; };"),
        (24, Expected::Rule("a default value"))
    );
}

#[test]
fn should_report_junk_after_a_definition() {
    assert_eq!(
        error("interface A {}; 123"),
        (16, Expected::Rule("a definition"))
    );
    assert_eq!(
        error("interface A {};\n};\ninterface B {};"),
        (16, Expected::Rule("a definition"))
    );
}

#[test]
fn should_report_junk_at_the_start() {
    assert_eq!(
        error("123 interface A {};"),
        (0, Expected::Rule("a definition"))
    );
    // The offset is that of the junk, past the whitespace and the comments.
    assert_eq!(
        error("  // a comment\n  123 interface A {};"),
        (17, Expected::Rule("a definition"))
    );
}

#[test]
fn should_report_an_unterminated_definition() {
    assert_eq!(
        error("interface A { attribute long x;"),
        (31, Expected::Rule("an interface member"))
    );
    assert_eq!(error("interface A {}"), (14, Expected::Token(";")));
    assert_eq!(error("enum E {"), (8, Expected::String));
    assert_eq!(error("typedef"), (7, Expected::Rule("a type")));
}

#[test]
fn should_report_a_bad_extended_attribute() {
    assert_eq!(
        error("[Exposed=Window, 5] interface A {};"),
        (17, Expected::Rule("an extended attribute"))
    );
    assert_eq!(
        error("[Exposed=(Window,)] interface A {};"),
        (17, Expected::Identifier)
    );
}

// At one offset, what is expected next is reported, not an alternative to
// what was parsed before it: here `>`, not the second `long` of `long long`.
#[test]
fn should_report_what_is_expected_next() {
    let error = SequenceType::parse("sequence<long x").unwrap_err();
    assert_eq!(
        (error.offset(), error.expected()),
        (14, Expected::Token(">"))
    );
}

#[test]
fn should_report_an_offset_into_the_input_of_the_parser() {
    let source = "interface A { attribute 5 x; };";
    let member = &source[14..];
    let error = weedle::interface::InterfaceMember::parse(member).unwrap_err();
    assert_eq!(
        (error.offset(), error.expected()),
        (10, Expected::Rule("a type"))
    );
}

#[test]
fn should_compute_line_and_column() {
    let source = "interface A {\n    attribute long x;\n    attribute long;\n};\n";
    let error = weedle::parse(source).unwrap_err();
    assert_eq!(
        (error.offset(), error.expected()),
        (54, Expected::Identifier)
    );
    assert_eq!((error.line(), error.column()), (3, 19));
}

#[test]
fn should_count_a_column_in_characters() {
    let source = "/* é — 😀 */ 5";
    let error = weedle::parse(source).unwrap_err();
    assert_eq!(error.offset(), 18);
    assert_eq!((error.line(), error.column()), (1, 13));
}

#[test]
fn should_compute_line_and_column_with_carriage_returns() {
    let source = "interface A {\r\n    attribute long x\r\n};\r\n";
    let error = weedle::parse(source).unwrap_err();
    assert_eq!(
        (error.offset(), error.expected()),
        (37, Expected::Token(";"))
    );
    assert_eq!((error.line(), error.column()), (3, 1));
}

#[test]
fn should_display_a_code_frame() {
    let display = |source| weedle::parse(source).unwrap_err().to_string();
    assert_eq!(
        display("interface A {}"),
        "\
expected `;`
 --> 1:15
  |
1 | interface A {}
  |               ^"
    );
    assert_eq!(
        display("interface A {\n    attribute long x;\n    attribute long;\n};\n"),
        "\
expected an identifier
 --> 3:19
  |
1 | interface A {
2 |     attribute long x;
3 |     attribute long;
  |                   ^"
    );
    // The line the `;` is missing from is in the frame.
    assert_eq!(
        display("interface A {\r\n    attribute long x\r\n};\r\n"),
        "\
expected `;`
 --> 3:1
  |
1 | interface A {
2 |     attribute long x
3 | };
  | ^"
    );
    assert_eq!(
        display("enum E { 5 };"),
        "\
expected a string
 --> 1:10
  |
1 | enum E { 5 };
  |          ^"
    );
}

#[test]
fn should_frame_the_input_of_a_node() {
    let error = weedle::argument::Argument::parse("optional long = 5").unwrap_err();
    assert_eq!(
        error.to_string(),
        "\
expected an identifier
 --> 1:15
  |
1 | optional long = 5
  |               ^"
    );
}

#[test]
fn should_be_an_error() {
    let error: Box<dyn std::error::Error + Send + Sync + 'static> =
        Box::new(weedle::parse("interface").unwrap_err());
    assert_eq!(
        error.to_string(),
        "expected an identifier\n --> 1:10\n  |\n1 | interface\n  |          ^"
    );
}
