extern crate weedle;

use std::fs;
use std::io::Read;

use weedle::*;

fn read_file(path: &str) -> String {
    let mut file = fs::File::open(path).unwrap();
    let mut file_content = String::new();
    file.read_to_string(&mut file_content).unwrap();
    file_content
}

#[test]
pub fn should_parse_dom_webidl() {
    let content = read_file("./tests/defs/dom.webidl");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 62);
}

#[test]
fn should_parse_html_webidl() {
    let content = read_file("./tests/defs/html.webidl");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 325);
}

#[test]
fn should_parse_mediacapture_streams_webidl() {
    let content = read_file("./tests/defs/mediacapture-streams.webidl");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 37);
}

#[test]
fn should_parse_streams_webidl() {
    let content = read_file("./tests/defs/streams.webidl");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 37);
}

#[test]
fn should_parse_webgpu_webidl() {
    let content = read_file("./tests/defs/webgpu.webidl");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 201);
}

#[test]
fn interface_constructor() {
    let content = read_file("./tests/defs/interface-constructor.webidl");
    let mut parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 1);

    let definition = parsed.pop().unwrap();

    match definition {
        Definition::Interface(mut interface) => {
            assert!(interface.attributes.is_none());
            assert_eq!(interface.interface, term!(interface));
            assert_eq!(interface.identifier.0, "InterfaceWithConstructor");
            assert_eq!(interface.inheritance, None);

            assert_eq!(interface.members.body.len(), 1);

            let body = interface.members.body.pop().unwrap();

            match body {
                interface::InterfaceMember::Constructor(constructor) => {
                    let mut attributes = constructor.attributes.unwrap().body.list;
                    assert_eq!(attributes.len(), 1);
                    let attribute = attributes.pop().unwrap();

                    match attribute {
                        attribute::ExtendedAttribute::NoArgs(attribute) => {
                            assert_eq!((attribute.0).0, "Throws");
                        }
                        _ => unreachable!(),
                    }

                    let mut args = constructor.args.body.list;
                    assert_eq!(args.len(), 1);
                    let arg = args.pop().unwrap();

                    match arg {
                        argument::Argument::Single(arg) => {
                            assert!(arg.attributes.is_none());
                            assert!(arg.optional.is_none());
                            assert!(arg.type_.attributes.is_none());

                            match arg.type_.type_ {
                                types::Type::Single(types::SingleType::NonAny(
                                    types::NonAnyType::Integer(_),
                                )) => {}
                                _ => unreachable!(),
                            }
                        }
                        _ => unreachable!(),
                    };

                    assert_eq!(constructor.constructor, term::Constructor);
                }
                _ => unreachable!(),
            }
        }
        _ => unreachable!(),
    }
}

#[test]
fn should_return_err_on_trailing_input() {
    let err = weedle::parse("interface A {}; junk").unwrap_err();
    // `junk` could begin `junk includes B;`, so the end of the input is the
    // furthest failure.
    assert_eq!(
        (err.offset(), err.expected()),
        (20, Expected::Token("includes"))
    );
}

#[test]
fn should_return_err_on_unparseable_definition() {
    let content = "
        interface A {};
        interface B { not valid; };
        interface C {};
    ";
    let err = weedle::parse(content).unwrap_err();
    // `not valid` reads as the type and the name of an operation.
    assert!(content[err.offset()..].starts_with("; };"));
    assert_eq!(err.expected(), Expected::Token("("));
    assert_eq!((err.line(), err.column()), (3, 32));
}

#[test]
fn should_parse_whitespace_and_comments_alone() {
    assert!(weedle::parse("  \n").unwrap().is_empty());
    assert!(weedle::parse("// a comment\n/* another */\n")
        .unwrap()
        .is_empty());
}

#[test]
fn should_parse_line_comment_that_ends_the_input() {
    assert_eq!(
        weedle::parse("interface A {}; // a comment").unwrap().len(),
        1
    );
    assert!(weedle::parse("// a comment").unwrap().is_empty());
}

// https://github.com/wasm-bindgen/weedle/issues/53
#[test]
fn should_parse_webgpu_webidl_with_carriage_returns() {
    let content = read_file("./tests/defs/webgpu.webidl").replace('\n', "\r\n");
    let parsed = weedle::parse(&content).unwrap();

    assert_eq!(parsed.len(), 201);
}

// https://github.com/wasm-bindgen/weedle/issues/38
#[test]
fn should_parse_extended_attribute_with_string_list() {
    let parsed = weedle::parse(
        r#"
        [Attribute=("hello", "there")]
        interface Test {
        };
    "#,
    )
    .unwrap();

    assert_eq!(parsed.len(), 1);
}
