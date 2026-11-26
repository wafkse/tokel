tokel::stream! { const _: u128 = [< a >]:hash[[]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[unknown as u128]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a as]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a as f64]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a as usize]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a as u128 unexpected]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a(16) as u128]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a(32) as u128]]; }
tokel::stream! { const _: u128 = [< a >]:hash[[fnv1a(64 128) as become]]; }

fn main() {}
