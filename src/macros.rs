// The parsers of the parts of a token, over the text at the cursor. Which of
// them fails isn't reported: `lex!` reports the token.

pub(crate) type Lexed<'a, O> = Result<(&'a str, O), ()>;

#[inline]
pub(crate) fn tag<'a>(input: &'a str, tag: &str) -> Lexed<'a, &'a str> {
    match input.strip_prefix(tag) {
        Some(rest) => Ok((rest, &input[..tag.len()])),
        None => Err(()),
    }
}

#[inline]
pub(crate) fn take_while(input: &str, matches: impl Fn(char) -> bool) -> Lexed<'_, &str> {
    let end = input
        .char_indices()
        .find(|&(_, c)| !matches(c))
        .map_or(input.len(), |(end, _)| end);
    Ok((&input[end..], &input[..end]))
}

#[inline]
pub(crate) fn take_while1(input: &str, matches: impl Fn(char) -> bool) -> Lexed<'_, &str> {
    match take_while(input, matches) {
        Ok((_, "")) => Err(()),
        taken => taken,
    }
}

#[inline]
pub(crate) fn one_of<'a>(input: &'a str, set: &str) -> Lexed<'a, char> {
    let mut chars = input.chars();
    match chars.next() {
        Some(c) if set.chars().any(|of| of == c) => Ok((chars.as_str(), c)),
        _ => Err(()),
    }
}

#[inline]
pub(crate) fn char(input: &str, c: char) -> Lexed<'_, char> {
    match input.strip_prefix(c) {
        Some(rest) => Ok((rest, c)),
        None => Err(()),
    }
}

macro_rules! tag {
    ($i:expr, $tag: expr) => {
        $crate::macros::tag($i, $tag)
    };
}

macro_rules! take_while {
    ($i:expr, $f:expr) => {
        $crate::macros::take_while($i, $f)
    };
}

macro_rules! take_while1 {
    ($i:expr, $f:expr) => {
        $crate::macros::take_while1($i, $f)
    };
}

macro_rules! one_of {
    ($i:expr, $inp: expr) => {
        $crate::macros::one_of($i, $inp)
    };
}

macro_rules! char {
    ($i:expr, $c: expr) => {
        $crate::macros::char($i, $c)
    };
}

macro_rules! recognize {
    ($i:expr, $submac:ident!( $($args:tt)* )) => {
        match $submac!($i, $($args)*) {
            Ok((i, _)) => Ok((i, &$i[..$i.len() - i.len()])),
            Err(e) => Err(e),
        }
    };
}

/// A token: `$submac` over the text at the cursor, with the whitespace and
/// the comments around it. It fails as a whole, where it starts, for want of
/// `$expected`.
macro_rules! lex {
    ($i:expr, $expected:expr, $submac:ident!( $($args:tt)* )) => {{
        let start = $i.skip_whitespace();
        let text = start.rest();
        let token: ::std::result::Result<_, ()> = $submac!(text, $($args)*);
        match token {
            Ok((rest, o)) => Ok((start.advance_to(rest).skip_whitespace(), o)),
            Err(_) => Err(start.fail(&$expected)),
        }
    }};
}

// The combinators, each a `match` on the results of its sub-parsers. An
// error is the furthest failure so far, so one that parsing goes on from is
// carried forward by the input of what is parsed next.

macro_rules! do_parse {
    ($i:expr, ( $o:expr )) => {
        Ok(($i, $o))
    };
    ($i:expr, $field:ident : $submac:ident!( $($args:tt)* ) >> $($rest:tt)*) => {
        match $submac!($i, $($args)*) {
            Err(e) => Err(e),
            Ok((i, $field)) => do_parse!(i, $($rest)*),
        }
    };
    ($i:expr, $submac:ident!( $($args:tt)* ) >> $($rest:tt)*) => {
        match $submac!($i, $($args)*) {
            Err(e) => Err(e),
            Ok((i, _)) => do_parse!(i, $($rest)*),
        }
    };
}

macro_rules! alt {
    ($i:expr, $submac:ident!( $($args:tt)* ) $(=> { $gen:expr })? $(| $($rest:tt)+)?) => {
        match $submac!($i, $($args)*) {
            Ok((i, o)) => Ok((i, alt!(@gen o $(, $gen)?))),
            Err(e) => alt!(@failed $i, e $(, $($rest)+)?),
        }
    };
    (@gen $o:expr) => {
        $o
    };
    (@gen $o:expr, $gen:expr) => {
        $gen($o)
    };
    // The alternatives after one that failed with `$e`, which is the error
    // of them all where none is left.
    (@failed $i:expr, $e:expr) => {
        Err($e)
    };
    (@failed
        $i:expr, $e:expr,
        $submac:ident!( $($args:tt)* ) $(=> { $gen:expr })? $(| $($rest:tt)+)?
    ) => {{
        let first = $e;
        let i = $crate::error::Backtrack::carry($i, first);
        match $submac!(i, $($args)*) {
            Ok((i, o)) => Ok((i, alt!(@gen o $(, $gen)?))),
            Err(e) => {
                let e = $crate::error::Backtrack::either(i, first, e);
                alt!(@failed $i, e $(, $($rest)+)?)
            }
        }
    }};
}

macro_rules! opt {
    ($i:expr, $submac:ident!( $($args:tt)* )) => {
        match $submac!($i, $($args)*) {
            Ok((i, o)) => Ok((i, Some(o))),
            Err(e) => Ok(($crate::error::Backtrack::carry($i, e), None)),
        }
    };
}

macro_rules! cond {
    ($i:expr, $cond:expr, $submac:ident!( $($args:tt)* )) => {
        if $cond {
            match $submac!($i, $($args)*) {
                Ok((i, o)) => Ok((i, Some(o))),
                Err(e) => Err(e),
            }
        } else {
            Ok(($i, None))
        }
    };
}

macro_rules! map {
    ($i:expr, $submac:ident!( $($args:tt)* ), $g:expr) => {
        match $submac!($i, $($args)*) {
            // `Result::map` gives a closure `$g` the type of its argument.
            Ok((i, o)) => Ok(o).map($g).map(|o| (i, o)),
            Err(e) => Err(e),
        }
    };
}

macro_rules! terminated {
    ($i:expr, $submac:ident!( $($args:tt)* ), $submac2:ident!( $($args2:tt)* )) => {
        do_parse!($i, o: $submac!($($args)*) >> $submac2!($($args2)*) >> (o))
    };
}

macro_rules! many0 {
    ($i:expr, $submac:ident!( $($args:tt)* )) => {{
        let mut i = $i;
        let mut acc = Vec::with_capacity(4);
        loop {
            match $submac!(i, $($args)*) {
                Err(e) => break Ok(($crate::error::Backtrack::carry(i, e), acc)),
                Ok((i1, o)) => {
                    // A parser that consumes nothing would loop forever.
                    if i1.offset() == i.offset() {
                        break Err(i1.stuck());
                    }
                    i = i1;
                    acc.push(o);
                }
            }
        }
    }};
}

macro_rules! separated_list {
    ($i:expr, $sep:ident!( $($sep_args:tt)* ), $submac:ident!( $($args:tt)* )) => {
        match $submac!($i, $($args)*) {
            Err(e) => Ok(($crate::error::Backtrack::carry($i, e), Vec::new())),
            Ok((i, o)) => {
                separated_list!(@rest $i, i, o, $sep!($($sep_args)*), $submac!($($args)*))
            }
        }
    };
    // The rest of a list whose first element `$o` left `$i` of `$start`. A
    // first element or a separator that consumes nothing is an error.
    (@rest
        $start:expr, $i:expr, $o:expr,
        $sep:ident!( $($sep_args:tt)* ), $submac:ident!( $($args:tt)* )
    ) => {{
        let mut i = $i;
        let mut res = Vec::new();
        if i.offset() == $start.offset() {
            Err(i.stuck())
        } else {
            res.push($o);
            loop {
                match $sep!(i, $($sep_args)*) {
                    Err(e) => break Ok(($crate::error::Backtrack::carry(i, e), res)),
                    Ok((i1, _)) => {
                        if i1.offset() == i.offset() {
                            break Err(i1.stuck());
                        }
                        match $submac!(i1, $($args)*) {
                            // The separator of an element that fails is left unparsed.
                            Err(e) => break Ok(($crate::error::Backtrack::carry(i, e), res)),
                            Ok((i2, o)) => {
                                if i2.offset() == i.offset() {
                                    break Err(i2.stuck());
                                }
                                res.push(o);
                                i = i2;
                            }
                        }
                    }
                }
            }
        }
    }};
}

macro_rules! separated_nonempty_list {
    ($i:expr, $sep:ident!( $($sep_args:tt)* ), $submac:ident!( $($args:tt)* )) => {
        match $submac!($i, $($args)*) {
            Err(e) => Err(e),
            Ok((i, o)) => {
                separated_list!(@rest $i, i, o, $sep!($($sep_args)*), $submac!($($args)*))
            }
        }
    };
}

macro_rules! parser {
    ($submac:ident!( $($args:tt)* )) => {
        fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
            $submac!(input, $($args)*)
        }
    };
}

macro_rules! weedle {
    ($i:expr, $t:ty) => {
        <$t as $crate::Parse<'a>>::parse_at($i)
    };
}

/// The parser `$parsed` of input `$i` as the grammar rule it is named, if it
/// is: nothing of a named rule found, the rule is what was expected.
macro_rules! rule {
    ([], $i:expr, $parsed:expr) => {
        $parsed
    };
    ([$rule:literal], $i:expr, $parsed:expr) => {
        match $parsed {
            Ok(o) => Ok(o),
            Err(e) => Err($i.rule(e, &$crate::Expected::Rule($rule))),
        }
    };
}

macro_rules! ast_types {
    (@extract_type struct $name:ident<'a> $($rest:tt)*) => ($name<'a>);
    (@extract_type struct $name:ident $($rest:tt)*) => ($name);
    (@extract_type enum $name:ident<'a> $($rest:tt)*) => ($name<'a>);
    (@extract_type enum $name:ident $($rest:tt)*) => ($name);

    () => ();

    // An item named as a grammar rule, which is what is expected where
    // nothing of it is found.
    (
        $(#[doc = $doc:literal])*
        #[rule($rule:literal)]
        $(#[$attr:meta])*
        struct $name:ident<'a> {
            $($fields:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_struct! {
            @launch_pad
            $(#[doc = $doc])*
            $(#[$attr])*
            $name
            [ 'a ]
            [ ]
            [ $rule ]
            { $($fields)* }
        }
        ast_types!($($rest)*);
    );
    (
        $(#[doc = $doc:literal])*
        #[rule($rule:literal)]
        $(#[$attr:meta])*
        enum $name:ident<'a> {
            $($variants:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_enum! {
            @launch_pad
            $(#[doc = $doc])*
            $(#[$attr])*
            $name
            [ 'a ]
            [ $rule ]
            { $($variants)* }
        }
        ast_types!($($rest)*);
    );

    (
        $(#[$attr:meta])*
        struct $name:ident<'a> {
            $($fields:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [ 'a ]
            [ ]
            [ ]
            { $($fields)* }
        }
        ast_types!($($rest)*);
    );
    (
        $(#[$attr:meta])*
        struct $name:ident<$($generics:ident),+> where [$($bounds:tt)+] {
            $($fields:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [$($generics)+]
            [$($bounds)+]
            [ ]
            { $($fields)* }
        }
        ast_types!($($rest)*);
    );
    (
        $(#[$attr:meta])*
        struct $name:ident {
            $($fields:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [ ]
            [ ]
            [ ]
            { $($fields)* }
        }
        ast_types!($($rest)*);
    );

    (
        $(#[$attr:meta])*
        struct $name:ident<'a> (
            $($fields:tt)*
        )
        $($rest:tt)*
    ) => (
        __ast_tuple_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [ 'a ]
            ( $($fields)* )
        }
        ast_types!($($rest)*);
    );
    (
        $(#[$attr:meta])*
        struct $name:ident (
            $($fields:tt)*
        )
        $($rest:tt)*
    ) => (
        __ast_tuple_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [ ]
            ( $($fields)* )
        }
        ast_types!($($rest)*);
    );

    (
        $(#[$attr:meta])*
        enum $name:ident<'a> {
            $($variants:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_enum! {
            @launch_pad
            $(#[$attr])*
            $name
            [ 'a ]
            [ ]
            { $($variants)* }
        }
        ast_types!($($rest)*);
    );
    (
        $(#[$attr:meta])*
        enum $name:ident {
            $($variants:tt)*
        }
        $($rest:tt)*
    ) => (
        __ast_enum! {
            @launch_pad
            $(#[$attr])*
            $name
            [ ]
            [ ]
            { $($variants)* }
        }
        ast_types!($($rest)*);
    );
}

macro_rules! __ast_tuple_struct {
    (@launch_pad
        $(#[$attr:meta])*
        $name:ident
        [ $($maybe_a:tt)* ]
        ( $inner:ty = $submac:ident!( $($args:tt)* ), )
    ) => (
        $(#[$attr])*
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub struct $name<$($maybe_a)*>(pub $inner);

        impl<'a> $crate::Parse<'a> for $name<$($maybe_a)*> {
            fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
                match $submac!(input, $($args)*) {
                    Err(e) => Err(e),
                    Ok((i, inner)) => Ok((i, $name(inner))),
                }
            }
        }
    );
    (@launch_pad
        $(#[$attr:meta])*
        $name:ident
        [ $($maybe_a:tt)* ]
        ( $inner:ty, )
    ) => (
        __ast_tuple_struct! {
            @launch_pad
            $(#[$attr])*
            $name
            [ $($maybe_a)* ]
            ( $inner = weedle!($inner), )
        }
    );
}

macro_rules! __ast_struct {
    (@build_struct_decl
        {
            $(#[$attr:meta])*
            $name:ident
            [ $($generics:tt)* ]
            $($field:ident : $type:ty)*
        }
        { }
    ) => {
        $(#[$attr])*
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub struct $name<$($generics)*> {
            $(pub $field : $type,)*
        }
    };
    (@build_struct_decl
        { $($prev:tt)* }
        { $field:ident : $type:ty, $($rest:tt)* }
    ) => (
        __ast_struct! {
            @build_struct_decl
            { $($prev)* $field : $type }
            { $($rest)* }
        }
    );
    (@build_struct_decl
        { $($prev:tt)* }
        { $field:ident : $type:ty = $submac:ident!( $($args:tt)* ), $($rest:tt)* }
    ) => (
        __ast_struct! {
            @build_struct_decl
            { $($prev)* $field : $type }
            { $($rest)* }
        }
    );
    (@build_struct_decl
        { $($prev:tt)* }
        { $field:ident : $type:ty = marker, $($rest:tt)* }
    ) => (
        __ast_struct! {
            @build_struct_decl
            { $($prev)* $field : $type }
            { $($rest)* }
        }
    );

    (@build_parser
        { $i:expr, $($field:ident)* }
        { }
    ) => ({
        Ok(($i, Self { $($field,)* }))
    });
    (@build_parser
        { $i:expr, $($prev:tt)* }
        { $field:ident : $type:ty = $submac:ident!( $($args:tt)* ), $($rest:tt)* }
    ) => ({
        match $submac!($i, $($args)*) {
            Err(e) => Err(e),
            Ok((i, $field)) => {
                __ast_struct! {
                    @build_parser
                    { i, $($prev)* $field }
                    { $($rest)* }
                }
            },
        }
    });
    (@build_parser
        { $($prev:tt)* }
        { $field:ident : $type:ty = marker, $($rest:tt)* }
    ) => ({
        let $field = ::std::default::Default::default();
        __ast_struct! {
            @build_parser
            { $($prev)* $field }
            { $($rest)* }
        }
    });
    (@build_parser
        { $($prev:tt)* }
        { $field:ident : $type:ty, $($rest:tt)* }
    ) => (
        __ast_struct! {
            @build_parser
            { $($prev)* }
            { $field : $type = weedle!($type), $($rest)* }
        }
    );

    (
        @launch_pad
        $(#[$attr:meta])*
        $name:ident
        [ ]
        [ ]
        [ $($rule:literal)? ]
        { $($fields:tt)* }
    ) => {
        __ast_struct! {
            @build_struct_decl
            {
                $(#[$attr])*
                $name
                [ ]
            }
            { $($fields)* }
        }

        impl<'a> $crate::Parse<'a> for $name {
            fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
                rule!([$($rule)?], input, __ast_struct! {
                    @build_parser
                    { input, }
                    { $($fields)* }
                })
            }
        }
    };
    (
        @launch_pad
        $(#[$attr:meta])*
        $name:ident
        [ 'a ]
        [ ]
        [ $($rule:literal)? ]
        { $($fields:tt)* }
    ) => {
        __ast_struct! {
            @build_struct_decl
            {
                $(#[$attr])*
                $name
                [ 'a ]
            }
            { $($fields)* }
        }

        impl<'a> $crate::Parse<'a> for $name<'a> {
            fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
                rule!([$($rule)?], input, __ast_struct! {
                    @build_parser
                    { input, }
                    { $($fields)* }
                })
            }
        }
    };
    (
        @launch_pad
        $(#[$attr:meta])*
        $name:ident
        [$($generics:ident)+]
        [$($bounds:tt)+]
        [ $($rule:literal)? ]
        { $($fields:tt)* }
    ) => {
        __ast_struct! {
            @build_struct_decl
            {
                $(#[$attr])*
                $name
                [$($generics),+]
            }
            { $($fields)* }
        }

        impl<'a, $($generics),+> $crate::Parse<'a> for $name<$($generics),+> where $($bounds)+ {
            fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
                rule!([$($rule)?], input, __ast_struct! {
                    @build_parser
                    { input, }
                    { $($fields)* }
                })
            }
        }
    };
}

macro_rules! __ast_enum {
    (@build_enum_decl
        {
            $(#[$attr:meta])*
            $name:ident
            [ $($maybe_a:tt)* ]
            $($variant:ident($member:ty))*
        }
        { }
    ) => (
        $(#[$attr])*
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub enum $name<$($maybe_a)*> {
            $($variant($member),)*
        }
    );
    (@build_enum_decl
        { $($prev:tt)* }
        { $variant:ident($member:ty), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_enum_decl
            { $($prev)* $variant($member) }
            { $($rest)* }
        }
    );
    (@build_enum_decl
        { $($prev:tt)* }
        { $(#[$attr:meta])* $variant:ident( $($member:tt)* ), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_enum_decl
            { $($prev)* $variant(ast_types! { @extract_type $($member)* }) }
            { $($rest)* }
        }
    );

    (@build_sub_types { }) => ();
    (@build_sub_types
        { $variant:ident($member:ty), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_sub_types
            { $($rest)* }
        }
    );
    (@build_sub_types
        { $(#[$attr:meta])* $variant:ident( $($member:tt)* ), $($rest:tt)* }
    ) => (
        ast_types! {
            $(#[$attr])*
            $($member)*
        }
        __ast_enum! {
            @build_sub_types
            { $($rest)* }
        }
    );


    (@build_conversions $name:ident [ $($maybe_a:tt)* ] { }) => ();
    (@build_conversions
        $name:ident
        [ $($maybe_a:tt)* ]
        { $variant:ident($member:ty), $($rest:tt)* }
    ) => (
        impl<$($maybe_a)*> From<$member> for $name<$($maybe_a)*> {
            fn from(x: $member) -> Self {
                $name::$variant(x)
            }
        }
        __ast_enum! {
            @build_conversions
            $name
            [ $($maybe_a)* ]
            { $($rest)* }
        }
    );
    (@build_conversions
        $name:ident
        [ $($maybe_a:tt)* ]
        { $(#[$attr:meta])* $variant:ident( $($member:tt)* ), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_conversions
            $name
            [ $($maybe_a)* ]
            { $variant(ast_types! { @extract_type $($member)* }), $($rest)* }
        }
    );

    (@build_parse
        { $name:ident [ $($maybe_a:tt)* ] [ $($rule:literal)? ] $($member:ty)* }
        { }
    ) => (
        impl<'a> $crate::Parse<'a> for $name<$($maybe_a)*> {
            fn parse_at(input: $crate::Cursor<'a>) -> $crate::Result<($crate::Cursor<'a>, Self), $crate::Failure> {
                rule!([$($rule)?], input, alt!(input,
                    $(weedle!($member) => {From::from})|*
                ))
            }
        }
    );
    (@build_parse
        { $($prev:tt)* }
        { $variant:ident($member:ty), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_parse
            { $($prev)* $member }
            { $($rest)* }
        }
    );
    (@build_parse
        { $($prev:tt)* }
        { $(#[$attr:meta])* $variant:ident( $($member:tt)* ), $($rest:tt)* }
    ) => (
        __ast_enum! {
            @build_parse
            { $($prev)* ast_types! { @extract_type $($member)* } }
            { $($rest)* }
        }
    );

    (@launch_pad
        $(#[$attr:meta])*
        $name:ident
        [ $($maybe_a:tt)* ]
        [ $($rule:literal)? ]
        { $($variants:tt)* }
    ) => (
        __ast_enum! {
            @build_enum_decl
            { $(#[$attr])* $name [ $($maybe_a)* ] }
            { $($variants)* }
        }

        __ast_enum! {
            @build_sub_types
            { $($variants)* }
        }

        __ast_enum! {
            @build_conversions
            $name
            [ $($maybe_a)* ]
            { $($variants)* }
        }

        __ast_enum! {
            @build_parse
            { $name [ $($maybe_a)* ] [ $($rule)? ] }
            { $($variants)* }
        }
    );
}

#[cfg(test)]
macro_rules! test {
    (@arg $parsed:ident) => {};
    (@arg $parsed:ident $($lhs:tt).+ == $rhs:expr; $($rest:tt)*) => {
        assert_eq!($parsed.$($lhs).+, $rhs);
        test!(@arg $parsed $($rest)*);
    };
    (@arg $parsed:ident $($lhs:tt).+(); $($rest:tt)*) => {
        assert!($parsed.$($lhs).+());
        test!(@arg $parsed $($rest)*);
    };
    (@arg $parsed:ident $($lhs:tt).+() == $rhs:expr; $($rest:tt)*) => {
        assert_eq!($parsed.$($lhs).+(), $rhs);
        test!(@arg $parsed $($rest)*);
    };
    (err $name:ident { $raw:expr => $typ:ty }) => {
        #[test]
        fn $name() {
            <$typ>::parse($raw).unwrap_err();
        }
    };
    ($name:ident { $raw:expr => $rem:expr; $typ:ty => $val:expr }) => {
        #[test]
        fn $name() {
            let (rem, parsed) = <$typ>::parse($raw).unwrap();
            assert_eq!(rem, $rem);
            assert_eq!(parsed, $val);
        }
    };
    ($name:ident { $raw:expr => $rem:expr; $typ:ty; $($body:tt)* }) => {
        #[test]
        fn $name() {
            let (_rem, _parsed) = <$typ>::parse($raw).unwrap();
            assert_eq!(_rem, $rem);
            test!(@arg _parsed $($body)*);
        }
    };
}

#[cfg(test)]
macro_rules! test_variants {
    ($struct_:ident { $( $variant:ident == $value:expr ),* $(,)* }) => {
        #[allow(non_snake_case)]
        mod $struct_ {
            $(
                mod $variant {
                    use $crate::types::*;
                    #[test]
                    fn should_parse() {
                        let (rem, parsed) = $struct_::parse($value).unwrap();
                        assert_eq!(rem, "");
                        match parsed {
                            $struct_::$variant(_) => {},
                            _ => { panic!("Failed to parse"); }
                        }
                    }
                }
            )*
        }
    };
}
