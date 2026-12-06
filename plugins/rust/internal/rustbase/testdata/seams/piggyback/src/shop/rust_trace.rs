//! 相乗りのトランスパイラ rust-trace が出すはずのモジュールの代わり（人が書く。plugins/rust/internal/rustbase の runFixtures が、生成した
//! コードのクレートに足す）。基底の mod.rs が、このモジュールを宣言する（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ2 の
//! 「相乗りのファイル」）。Seams の実装は、テスト（behavior.rs）が持つ。
