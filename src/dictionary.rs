use crate::attribute::ExtendedAttributeList;
use crate::common::{Default, Identifier};
use crate::types::{AttributedType, Type};

/// Parses dictionary members
pub type DictionaryMembers<'a> = Vec<DictionaryMember<'a>>;

// Only the type of a required member takes extended attributes of its own.
macro_rules! member_type {
    ($i:expr, $required:expr) => {
        if $required.is_some() {
            weedle!($i, AttributedType<'a>)
        } else {
            map!($i, weedle!(Type<'a>), |type_| AttributedType {
                attributes: None,
                type_
            })
        }
    };
}

ast_types! {
    /// Parses a dictionary member, `[attributes]? required attributedtype identifier;`
    /// or `[attributes]? type identifier ( = default )?;`
    ///
    /// `attributes` are those of the member, before `required`. Those of the
    /// type of a required member, after `required`, are `type_.attributes`.
    #[rule("a dictionary member")]
    struct DictionaryMember<'a> {
        attributes: Option<ExtendedAttributeList<'a>>,
        required: Option<term!(required)>,
        type_: AttributedType<'a> = member_type!(required),
        identifier: Identifier<'a>,
        default: Option<Default<'a>> = map!(
            cond!(required.is_none(), weedle!(Option<Default<'a>>)),
            |default| default.unwrap_or(None)
        ),
        semi_colon: term!(;),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::attribute::ExtendedAttribute;
    use crate::Parse;

    test!(should_parse_dictionary_member { "required long num;" =>
        "";
        DictionaryMember;
        attributes.is_none();
        required.is_some();
        identifier.0 == "num";
        default.is_none();
    });

    test!(should_parse_required_with_type_ext_attrs { "required [EnforceRange] unsigned long num;" =>
        "";
        DictionaryMember;
        attributes.is_none();
        required.is_some();
        type_.attributes.is_some();
        identifier.0 == "num";
        default.is_none();
    });

    test!(should_parse_member_attrs_before_required { "[EnforceRange] required unsigned long num;" =>
        "";
        DictionaryMember;
        attributes.is_some();
        required.is_some();
        type_.attributes.is_none();
        identifier.0 == "num";
        default.is_none();
    });

    #[test]
    fn should_parse_member_attrs_and_type_ext_attrs() {
        fn names<'a>(attributes: &Option<ExtendedAttributeList<'a>>) -> Vec<&'a str> {
            let list = &attributes.as_ref().unwrap().body.list;
            list.iter()
                .map(|attribute| match attribute {
                    ExtendedAttribute::NoArgs(attribute) => (attribute.0).0,
                    _ => unreachable!(),
                })
                .collect()
        }

        let (rem, member) = DictionaryMember::parse("[A] required [B] long num;").unwrap();
        assert_eq!(rem, "");
        assert_eq!(names(&member.attributes), ["A"]);
        assert_eq!(names(&member.type_.attributes), ["B"]);
    }

    test!(err should_not_parse_type_ext_attrs_of_optional_member { "[A] [B] long num;" =>
        DictionaryMember
    });

    test!(err should_not_parse_default_of_required_member { "required long num = 5;" =>
        DictionaryMember
    });

    test!(should_parse_optional_member { "long num;" =>
        "";
        DictionaryMember;
        attributes.is_none();
        required.is_none();
        identifier.0 == "num";
        default.is_none();
    });

    test!(should_parse_optional_member_with_default { "long num = 5;" =>
        "";
        DictionaryMember;
        attributes.is_none();
        required.is_none();
        identifier.0 == "num";
        default.is_some();
    });

    test!(should_parse_optional_member_with_attrs { "[Clamp] long num;" =>
        "";
        DictionaryMember;
        attributes.is_some();
        required.is_none();
        type_.attributes.is_none();
        identifier.0 == "num";
        default.is_none();
    });
}
