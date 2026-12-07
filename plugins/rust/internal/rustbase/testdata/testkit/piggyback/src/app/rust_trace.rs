//! 相乗りのトランスパイラ rust-trace が出すはずのモジュールの代わり（人が書く。plugins/rust/internal/rustbase の runFixtures が、生成した
//! コードのクレートに足す）。基底の mod.rs が、このモジュールを宣言する（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ2 の
//! 「相乗りのファイル」）。相乗りのテストのコードは、このファイルに置き、基底のテストのモジュールを super::testkit で引く。

/// fakes は、相乗りのテストのコードが、基底のにせものを、super::testkit で引けることを、コンパイルで確かめる。
pub fn fakes() -> super::testkit::Fakes {
    super::testkit::Fakes::default()
}
