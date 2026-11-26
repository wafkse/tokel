//! Element-wise FNV-1a hashing during expansion.
//!
//! The argument is `fnv1a[(width)] as output`, where `(width)` is optional
//! and accepts `32`, `64`, or `128`. A `u32`, `u64`, or `u128` output
//! selects the corresponding FNV-1a variant and literal suffix. An explicit
//! width must match a typed output. The `become` output omits the suffix and
//! uses the explicit width or defaults to 128 bits. Rust infers the type of
//! the resulting literal independently, and the inferred type must fit its value.
//!
//! Each identifier contributes the UTF-8 bytes of its token text, including
//! the `r#` prefix for raw identifiers. String literals contribute decoded
//! UTF-8 bytes, and byte string literals contribute their decoded bytes.
//! Integer and floating-point literals contribute the UTF-8 bytes of their
//! token text, including radix prefixes, separators, exponents, and suffixes.
//! Numeric inputs therefore have no range or precision checks.
//!
//! Each supported token starts a fresh hash and produces a literal at its
//! source span. Groups are processed recursively with their delimiter kind
//! and group span. Punctuation, including a leading minus, and unsupported
//! literals such as character, byte, and C string literals are passed through.
//!
//! Use [`concatenate`](crate::string::Concatenate) before `hash` to hash
//! adjacent identifiers or adjacent string literals as a joined value.
//! For example, `[< "hello" "world" >]:concatenate:hash[[fnv1a as u64]]`
//! hashes the bytes of `helloworld` once.
//!
//! FNV-1a is non-cryptographic and distinct inputs can collide.
//!
//! An invalid algorithm, width, or output, a conflicting width and output
//! type, or extra argument tokens produces a parse error.

use proc_macro2::{Group, Literal, Span, TokenStream, TokenTree};
use syn::{
    Error, Ident, Lit, LitInt, Token,
    ext::IdentExt,
    parenthesized,
    parse::{Nothing, Parse, ParseStream},
};
use tokel_engine::prelude::{Pass, Registry, Transformer};

/// A transformer that emits hashes as integer literals.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash;

/// The hashing operation and literal form selected by the transformer argument.
#[derive(Debug, Clone, Copy)]
// NOTE(invariant): None.
pub struct HashArgument {
    /// The algorithm applied to the decoded bytes of every supported token.
    algorithm: Algorithm,

    /// The output width used for hashing and to select the typed suffix.
    width: Width,

    /// The literal form emitted for every supported input token.
    suffix: Suffix,
}

/// The algorithm selected for hashing.
#[derive(Debug, Clone, Copy)]
enum Algorithm {
    /// The FNV-1a algorithm from RFC 9923.
    Fnv1a,
}

/// The supported hash output widths.
#[derive(Debug, Clone, Copy)]
enum Width {
    /// The 32-bit variant.
    Bits32,

    /// The 64-bit variant.
    Bits64,

    /// The 128-bit variant.
    Bits128,
}

/// The presence of an integer type suffix on the emitted literal.
#[derive(Debug, Clone, Copy)]
enum Suffix {
    /// The unsigned integer type corresponding to the FNV-1a width.
    Typed,

    /// The unsuffixed form for Rust type inference.
    Inferred,
}

/// A hash value carried at the width produced by its algorithm.
enum Digest {
    /// A 32-bit hash.
    Bits32(u32),

    /// A 64-bit hash.
    Bits64(u64),

    /// A 128-bit hash.
    Bits128(u128),
}

impl Parse for HashArgument {
    #[inline]
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let (algorithm, algorithm_span) = input.call(Algorithm::parse)?;

        let (explicit, algorithm_end) = if input.peek(syn::token::Paren) {
            let content;
            let parens = parenthesized!(content in input);

            let width = content.parse::<Width>()?;
            let algorithm_end = parens.span.close();

            (Some(width), algorithm_end)
        } else {
            (None, algorithm_span)
        };

        let as_token = input.parse::<Token![as]>().map_err(|error| {
            if input.is_empty() {
                Error::new(algorithm_end, "expected `as` after the hash algorithm")
            } else {
                error
            }
        })?;

        let (width, suffix) = if input.peek(Token![become]) {
            input.parse::<Token![become]>()?;

            let width = explicit.unwrap_or(Width::Bits128);

            (width, Suffix::Inferred)
        } else {
            let (output, span) = Width::typed(input, as_token.span)?;

            match (explicit, output) {
                (None, width)
                | (Some(Width::Bits32), width @ Width::Bits32)
                | (Some(Width::Bits64), width @ Width::Bits64)
                | (Some(Width::Bits128), width @ Width::Bits128) => Ok((width, Suffix::Typed)),
                (Some(_), _) => Err(Error::new(
                    span,
                    "hash output type must match the explicit FNV-1a width",
                )),
            }?
        };

        input.parse::<Nothing>()?;

        Ok(Self {
            algorithm,
            width,
            suffix,
        })
    }
}

impl Algorithm {
    /// Parse an algorithm name and capture its span for argument diagnostics.
    fn parse(input: ParseStream) -> syn::Result<(Self, Span)> {
        let name = input.call(Ident::parse_any).map_err(|error| {
            let span = error.span();

            Error::new(span, "expected hash algorithm `fnv1a`")
        })?;
        let span = name.span();

        if name == "fnv1a" {
            Ok((Self::Fnv1a, span))
        } else {
            Err(Error::new(
                span,
                "unsupported hash algorithm, expected `fnv1a`",
            ))
        }
    }

    /// Compute the digest using the selected algorithm and output width.
    #[inline]
    const fn hash(self, width: Width, bytes: &[u8]) -> Digest {
        match self {
            Self::Fnv1a => match width {
                Width::Bits32 => {
                    let value = fnv1a::hash32(bytes);

                    Digest::Bits32(value)
                }
                Width::Bits64 => {
                    let value = fnv1a::hash64(bytes);

                    Digest::Bits64(value)
                }
                Width::Bits128 => {
                    let value = fnv1a::hash128(bytes);

                    Digest::Bits128(value)
                }
            },
        }
    }
}

impl Width {
    /// Parse a suffixed output and keep its token span for width diagnostics.
    fn typed(input: ParseStream, as_span: Span) -> syn::Result<(Self, Span)> {
        let name = input.call(Ident::parse_any).map_err(|error| {
            let span = if input.is_empty() {
                as_span
            } else {
                error.span()
            };

            Error::new(
                span,
                "expected hash output `u32`, `u64`, `u128`, or `become`",
            )
        })?;
        let span = name.span();

        match name.to_string().as_str() {
            "u32" => Ok((Self::Bits32, span)),
            "u64" => Ok((Self::Bits64, span)),
            "u128" => Ok((Self::Bits128, span)),
            _ => Err(Error::new(
                span,
                "unsupported hash output, expected `u32`, `u64`, `u128`, or `become`",
            )),
        }
    }
}

impl Parse for Width {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let width = input.parse::<LitInt>()?;

        input.parse::<Nothing>()?;

        match width.to_string().as_str() {
            "32" => Ok(Self::Bits32),
            "64" => Ok(Self::Bits64),
            "128" => Ok(Self::Bits128),
            _ => Err(Error::new(
                width.span(),
                "unsupported hash width, expected `32`, `64`, or `128`",
            )),
        }
    }
}

impl Digest {
    /// Format the digest as an integer literal with the selected suffix policy.
    fn literal(self, suffix: Suffix) -> Literal {
        match (self, suffix) {
            (Self::Bits32(value), Suffix::Typed) => Literal::u32_suffixed(value),
            (Self::Bits32(value), Suffix::Inferred) => Literal::u32_unsuffixed(value),
            (Self::Bits64(value), Suffix::Typed) => Literal::u64_suffixed(value),
            (Self::Bits64(value), Suffix::Inferred) => Literal::u64_unsuffixed(value),
            (Self::Bits128(value), Suffix::Typed) => Literal::u128_suffixed(value),
            (Self::Bits128(value), Suffix::Inferred) => Literal::u128_unsuffixed(value),
        }
    }
}

impl HashArgument {
    /// Hash the token bytes and emit the result at the input span.
    fn literal(self, bytes: &[u8], span: Span) -> TokenTree {
        let Self {
            algorithm,
            width,
            suffix,
        } = self;

        let digest = algorithm.hash(width, bytes);
        let mut literal = digest.literal(suffix);

        literal.set_span(span);

        TokenTree::Literal(literal)
    }

    /// Process each token at its existing group depth.
    fn apply(self, input: TokenStream) -> TokenStream {
        input
            .into_iter()
            .map(|tree| match tree {
                TokenTree::Ident(ident) => {
                    let text = ident.to_string();
                    let bytes = text.as_bytes();
                    let span = ident.span();

                    self.literal(bytes, span)
                }
                TokenTree::Literal(literal) => {
                    let span = literal.span();

                    match Lit::new(literal.clone()) {
                        Lit::Str(string) => {
                            let text = string.value();
                            let bytes = text.as_bytes();

                            self.literal(bytes, span)
                        }
                        Lit::ByteStr(string) => {
                            let bytes = string.value();

                            self.literal(&bytes, span)
                        }
                        Lit::Int(_) | Lit::Float(_) => {
                            let text = literal.to_string();
                            let bytes = text.as_bytes();

                            self.literal(bytes, span)
                        }
                        _ => TokenTree::Literal(literal),
                    }
                }
                TokenTree::Group(group) => {
                    let delimiter = group.delimiter();
                    let stream = self.apply(group.stream());
                    let span = group.span();

                    let mut transformed = Group::new(delimiter, stream);

                    transformed.set_span(span);

                    TokenTree::Group(transformed)
                }
                TokenTree::Punct(_) => tree,
            })
            .collect()
    }
}

impl Pass for Hash {
    type Argument = HashArgument;

    #[inline]
    fn through(
        &mut self,
        input: TokenStream,
        argument: Self::Argument,
    ) -> syn::Result<TokenStream> {
        Ok(argument.apply(input))
    }
}

/// Register the `hash` transformer.
///
/// # Errors
///
/// Returns the transformer if its name is already registered.
#[inline]
pub fn register(registry: &mut Registry) -> Result<(), Box<dyn Transformer>> {
    registry
        .try_insert("hash", Hash)
        .map_err(Box::new)
        .map_err(|transformer| transformer as Box<dyn Transformer>)?;

    Ok(())
}

mod fnv1a {
    //! The byte-oriented FNV-1a functions defined by RFC 9923.

    /// The offset basis for FNV-1a-32.
    const OFFSET_BASIS_32: u32 = 0x811c_9dc5;

    /// The prime for FNV-1a-32.
    const PRIME_32: u32 = 0x0100_0193;

    /// The offset basis for FNV-1a-64.
    const OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;

    /// The prime for FNV-1a-64.
    const PRIME_64: u64 = 0x0000_0100_0000_01b3;

    /// The offset basis for FNV-1a-128.
    const OFFSET_BASIS_128: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;

    /// The prime for FNV-1a-128.
    const PRIME_128: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

    /// Compute the FNV-1a-32 hash of the input bytes.
    #[inline]
    pub const fn hash32(mut bytes: &[u8]) -> u32 {
        let mut hash = OFFSET_BASIS_32;

        while let Some((&byte, rest)) = bytes.split_first() {
            hash = (hash ^ byte as u32).wrapping_mul(PRIME_32);
            bytes = rest;
        }

        hash
    }

    /// Compute the FNV-1a-64 hash of the input bytes.
    #[inline]
    pub const fn hash64(mut bytes: &[u8]) -> u64 {
        let mut hash = OFFSET_BASIS_64;

        while let Some((&byte, rest)) = bytes.split_first() {
            hash = (hash ^ byte as u64).wrapping_mul(PRIME_64);
            bytes = rest;
        }

        hash
    }

    /// Compute the FNV-1a-128 hash of the input bytes.
    #[inline]
    pub const fn hash128(mut bytes: &[u8]) -> u128 {
        let mut hash = OFFSET_BASIS_128;

        while let Some((&byte, rest)) = bytes.split_first() {
            hash = (hash ^ byte as u128).wrapping_mul(PRIME_128);
            bytes = rest;
        }

        hash
    }
}
