//! 入力 ambient の出力のクレートのルート（`plugins/rust/internal/rustbase` の `runFixtures` が、生成したコードのクレートに置く）。人が書く。
//! モジュール `ambient` に、ambient の型を、名前空間の FQN のセグメントごとのモジュールで書く（`plugins/rust/spec/rust.hozo` の
//! `Requirement.RUST_REQ4`（型）の「ambient の型」）。

pub mod html;
pub mod page;

pub mod ambient {
    pub mod html {
        /// 文書の要素。中身は、設計の外が決める: ここでは、タグの名前。
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Element(pub String);

        /// リンクの要素。中身は、行き先。
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct AnchorElement(pub String);

        impl From<AnchorElement> for Element {
            fn from(link: AnchorElement) -> Element {
                Element(format!("a href={}", link.0))
            }
        }
    }

    pub mod page {
        /// 頁の中のリンク。
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Link(pub String);

        impl From<Link> for crate::ambient::html::AnchorElement {
            fn from(link: Link) -> crate::ambient::html::AnchorElement {
                crate::ambient::html::AnchorElement(link.0)
            }
        }
    }
}
