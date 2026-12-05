//! サンプル shop-server の、Rust のクレートのルート。人が書く（`rust` は、出力先より上の `mod` の宣言を、出さない:
//! `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ2` の「mod.rs」）。`hozo.toml` の `[options.rust]` の `source_dir` が、
//! このファイルのあるディレクトリ。

#[rustfmt::skip]
pub mod store;
#[rustfmt::skip]
pub mod type_;
