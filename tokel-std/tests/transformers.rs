use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::quote;
use tokel_engine::prelude::{Expand, Session, TokelStream};

fn expand(input: TokenStream) -> TokenStream {
    let mut session = Session::new();

    assert!(tokel_std::register(session.registry_mut()).is_ok());

    let stream = syn::parse2::<TokelStream>(input).expect("test input should parse");

    stream
        .expand(&mut session)
        .expect("test input should expand")
}

fn assert_streams_eq(actual: TokenStream, expected: TokenStream) {
    assert_eq!(actual.to_string(), expected.to_string());
}

#[test]
fn iteration_transformers_compose() {
    let actual = expand(quote! {
        [< a b c >]:reverse:intersperse[[,]]
    });
    let expected = quote! { c, b, a };

    assert_streams_eq(actual, expected);
}

#[test]
fn string_transformers_compose() {
    let actual = expand(quote! {
        [< hello _ world >]:concatenate:case[[pascal]]
    });
    let expected = quote! { HelloWorld };

    assert_streams_eq(actual, expected);
}

#[test]
fn structural_transformers_compose() {
    let actual = expand(quote! {
        [< (a) [b] {c} >]:flatten:encapsulate[[()]]
    });
    let expected = quote! { (a b c) };

    assert_streams_eq(actual, expected);
}

#[test]
fn state_is_scoped_to_one_session() {
    let actual = expand(quote! {
        [< >]:enumerate [< >]:enumerate
    });
    let expected = quote! { 0 1 };

    assert_streams_eq(actual, expected);
}

#[test]
fn standard_registration_rejects_collisions() {
    let mut session = Session::new();

    assert!(tokel_std::register(session.registry_mut()).is_ok());

    assert!(tokel_std::register(session.registry_mut()).is_err());
}

fn assert_hashes(actual: TokenStream, values: &[u128], suffix: &str) {
    let literals: Vec<syn::LitInt> = actual
        .into_iter()
        .map(|tree| syn::parse2(tree.into()).expect("hash must emit an integer literal"))
        .collect();

    assert_eq!(literals.len(), values.len());

    for (literal, &value) in literals.iter().zip(values) {
        assert_eq!(
            literal.base10_parse::<u128>().expect("valid hash value"),
            value
        );
        assert_eq!(literal.suffix(), suffix);
    }
}

#[test]
fn fnv1a_matches_rfc_9923_vectors() {
    // The string vectors in RFC 9923 section 8.3 include non-UTF-8 input.
    let input = quote! { "" "a" "foobar" b"Hello!\x01\xFF\xED" };

    assert_hashes(
        expand(quote! { [< #input >]:hash[[fnv1a as u32]] }),
        &[0x811c_9dc5, 0xe40c_292c, 0xbf9c_f968, 0xfd9d_3881],
        "u32",
    );
    assert_hashes(
        expand(quote! { [< #input >]:hash[[fnv1a(64) as u64]] }),
        &[
            0xcbf2_9ce4_8422_2325,
            0xaf63_dc4c_8601_ec8c,
            0x8594_4171_f739_67e8,
            0xbd51_ea70_94ee_6fa1,
        ],
        "u64",
    );
    assert_hashes(
        expand(quote! { [< #input >]:hash[[fnv1a as u128]] }),
        &[
            0x6c62_272e_07bb_0142_62b8_2175_6295_c58d,
            0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964,
            0x343e_1662_793c_64bf_6f0d_3597_ba44_6f18,
            0x7420_2c60_0b05_1c16_5b1a_cafe_d10d_1419,
        ],
        "u128",
    );
}

#[test]
fn hash_become_omits_the_suffix_at_each_width() {
    assert_hashes(
        expand(quote! {
            [< "a" >]:hash[[fnv1a(32) as become]]
            [< "a" >]:hash[[fnv1a(64) as become]]
            [< "a" >]:hash[[fnv1a(128) as become]]
            [< "a" >]:hash[[fnv1a as become]]
        }),
        &[
            0xe40c_292c,
            0xaf63_dc4c_8601_ec8c,
            0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964,
            0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964,
        ],
        "",
    );
}

#[test]
fn hash_uses_identifier_text_and_decoded_string_bytes() {
    let input = quote! {
        [< hello "hello" "h\x65llo" r##"hello"## b"hello" br##"hello"##
           café "caf\u{e9}" r#type "r#type" >]:hash[[fnv1a as u64]]
    };
    let hello = 11_831_194_018_420_276_491;
    let cafe = 5_253_592_154_431_032_713;
    let raw_ident = 2_809_666_931_770_505_682;

    assert_hashes(
        expand(input),
        &[
            hello, hello, hello, hello, hello, hello, cafe, cafe, raw_ident, raw_ident,
        ],
        "u64",
    );
}

#[test]
fn hash_uses_integer_token_text() {
    assert_hashes(
        expand(quote! {
            [< 255 255_u32 0xff 0b11111111 2_55
               340282366920938463463374607431768211456 >]:hash[[fnv1a as u64]]
        }),
        &[
            6_930_387_919_869_768_303,
            2_142_803_943_940_413_954,
            12_070_359_463_384_591_037,
            10_243_832_932_579_454_687,
            6_330_097_399_491_588_044,
            13_682_268_681_854_245_155,
        ],
        "u64",
    );
}

#[test]
fn hash_uses_float_token_text() {
    assert_hashes(
        expand(quote! {
            [< 1.5 1.50 15e-1 1.5_f32 1.5_f64 1.5E+0 1e400 1f32 >]:hash[[fnv1a as u64]]
        }),
        &[
            5_007_220_036_841_904_057,
            4_746_189_211_803_188_683,
            9_746_495_890_457_335_932,
            17_058_076_457_878_524_893,
            17_053_286_985_226_983_902,
            9_296_995_393_277_349_831,
            12_784_169_909_629_463_237,
            6_657_828_710_541_707_599,
        ],
        "u64",
    );
}

#[test]
fn hash_preserves_groups_punctuation_and_unsupported_literals() {
    let invisible = Group::new(Delimiter::None, quote! { world });
    let actual = expand(quote! {
        outside [< ({ [hello :: #invisible, -255, 'x', b'x', c"x"] }) >]:hash[[fnv1a as u64]]
    });
    let mut output = actual.clone().into_iter();

    assert!(matches!(output.next(), Some(TokenTree::Ident(ident)) if ident == "outside"));

    for delimiter in [Delimiter::Parenthesis, Delimiter::Brace, Delimiter::Bracket] {
        let Some(TokenTree::Group(group)) = output.next() else {
            panic!("expected {delimiter:?} group");
        };

        assert_eq!(group.delimiter(), delimiter);
        assert!(output.next().is_none());
        output = group.stream().into_iter();
    }

    let Some(TokenTree::Group(invisible)) = output.nth(3) else {
        panic!("expected invisible group");
    };

    assert_eq!(invisible.delimiter(), Delimiter::None);
    assert_hashes(invisible.stream(), &[5_717_881_983_045_765_875], "u64");

    assert_streams_eq(
        actual,
        quote! {
            outside ({ [11831194018420276491u64 :: 5717881983045765875u64,
                        -6930387919869768303u64, 'x', b'x', c"x"] })
        },
    );
}

#[test]
fn hash_composes_and_is_deterministic_across_sessions() {
    let input = quote! {
        [< hello world >]:hash[[fnv1a as u64]]
        [< hello world >]:concatenate:hash[[fnv1a as u64]]
        [< "hello" "world" >]:concatenate:hash[[fnv1a as u64]]
        [< >]:hash[[fnv1a as u64]]
    };
    let first = expand(input.clone());
    let second = expand(input);

    assert_streams_eq(first.clone(), second);
    assert_hashes(
        first,
        &[
            11_831_194_018_420_276_491,
            5_717_881_983_045_765_875,
            1_214_055_856_804_091_265,
            1_214_055_856_804_091_265,
        ],
        "u64",
    );
}
