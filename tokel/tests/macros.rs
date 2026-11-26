#![cfg(feature = "derive")]

tokel::stream! {
    #[derive(Debug, PartialEq)]
    struct [< generated_type >]:case[[pascal]] {
        value: usize,
    }

    const FIRST: u32 = [< >]:enumerate;
    const SECOND: u32 = [< >]:enumerate;

    const PACKAGE: &str = [< >]:environment[["CARGO_PKG_NAME"]];
    const MAJOR: u64 = [< >]:environment[["CARGO_PKG_VERSION_MAJOR"]]:unstringify;
    const NESTED_PACKAGE: &str = [< >]:environment[[[< "CARGO_" "PKG_NAME" >]:concatenate]];

    const HELLO: u64 = [< hello >]:hash[[fnv1a as u64]];
    const SAME_HELLO: u64 = [< "hello" >]:hash[[fnv1a(64) as become]];
    const SEPARATE: (u64, u64) = ([< hello, world >]:hash[[fnv1a as u64]]);
    const JOINED: u128 = [< "hello" "world" >]:concatenate:hash[[fnv1a as u128]];
    const INFERRED: u128 = [< "helloworld" >]:hash[[fnv1a as become]];

    struct Identity<const ID: u128>;
    const HASH_IDENTITY: Identity<JOINED> = Identity::<[< helloworld >]:hash[[fnv1a as u128]]>;
}

macro_rules! captured_accessor {
    ($index:literal) => {
        tokel::stream! {
            pub fn [< captured_ $index >]:to_string:flatten:concatenate:unstringify() -> usize {
                $index
            }
        }
    };
}

captured_accessor!(31);

#[tokel::attribute(derive([< debug >]:case[[pascal]]))]
struct AttributeTarget;

#[test]
fn stream_expands_through_the_public_facade() {
    let left = GeneratedType { value: 7 };
    let right = GeneratedType { value: 7 };

    assert_eq!(left, right);
    assert_eq!((FIRST, SECOND), (0, 1));
    assert_eq!(captured_31(), 31);
}

#[test]
fn attribute_expands_its_arguments() {
    assert_eq!(format!("{AttributeTarget:?}"), "AttributeTarget");
}

#[test]
fn environment_expands_and_composes_through_the_public_facade() {
    assert_eq!(PACKAGE, env!("CARGO_PKG_NAME"));
    assert_eq!(NESTED_PACKAGE, PACKAGE);
    assert_eq!(MAJOR, 0);
}

#[test]
fn hash_expands_to_compile_time_integers_through_the_public_facade() {
    assert_eq!(HELLO, 11_831_194_018_420_276_491);
    assert_eq!(SAME_HELLO, HELLO);
    assert_eq!(SEPARATE, (HELLO, 5_717_881_983_045_765_875));
    assert_eq!(JOINED, INFERRED);

    let Identity = HASH_IDENTITY;
}
