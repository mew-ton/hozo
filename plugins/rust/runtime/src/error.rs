//! 失敗の型: 仕様の例外（[`Exception`]）と、それを運ぶ [`Error`]、op の結果の分類（[`classify`]）。

use std::any::Any;
use std::fmt;

/// 仕様の例外（`exception`）の型が、実装する。基底が、例外ごとに `impl` を出す。
///
/// 実装した型の値は、`.into()` で [`Error`] になる。
pub trait Exception: Any {
    /// 例外の FQN（`type.EmailTaken`）。
    fn fqn(&self) -> &'static str;
}

/// 生成したコードの関数が返す失敗。
///
/// 表示は、例外の FQN だけ: `Display` は、約束 language.contracts.Base.ExceptionDisplay の言う、標準の表示。`Debug` も、同じ
/// （plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4）。
/// 引数は、例外の型を取り出して（[`Error::downcast_ref`]）読む。
pub struct Error(Kind);

enum Kind {
    Exception(Box<dyn Exception>),
    Classification(ClassificationError),
    Case(CaseError),
    Unwritten(&'static str),
    Other(Box<dyn std::error::Error>),
}

impl Error {
    /// 仕様の例外でない失敗（入出力の失敗など）を包む。
    pub fn other<E: std::error::Error + 'static>(e: E) -> Error {
        Error(Kind::Other(Box::new(e)))
    }

    /// 作ったままの中身の失敗: 人が、まだ中身を書いていない関数が、呼ばれた。`fqn` は、葉の op の FQN か、`<分類の FQN>.<ケース>`。
    /// 生成したコードの、人だけが実装する trait の既定の中身が返す（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「作ったままの中身」）。
    /// 仕様の例外ではない。
    pub fn unwritten(fqn: &'static str) -> Error {
        Error(Kind::Unwritten(fqn))
    }

    /// 作ったままの中身の失敗なら、その関数の FQN（[`Error::unwritten`] に渡したもの）。
    pub fn unwritten_fqn(&self) -> Option<&'static str> {
        match &self.0 {
            Kind::Unwritten(fqn) => Some(fqn),
            _ => None,
        }
    }

    /// 仕様の例外なら、その FQN。
    pub fn fqn(&self) -> Option<&'static str> {
        match &self.0 {
            Kind::Exception(e) => Some(e.fqn()),
            _ => None,
        }
    }

    /// 仕様の例外 `E` なら、その値。
    pub fn downcast_ref<E: Exception>(&self) -> Option<&E> {
        match &self.0 {
            Kind::Exception(e) => (&**e as &dyn Any).downcast_ref::<E>(),
            _ => None,
        }
    }

    /// 分類の誤りなら、その値。
    pub fn classification(&self) -> Option<&ClassificationError> {
        match &self.0 {
            Kind::Classification(e) => Some(e),
            _ => None,
        }
    }

    /// 効果の入口の確かめの失敗なら、その値。
    pub fn case(&self) -> Option<&CaseError> {
        match &self.0 {
            Kind::Case(e) => Some(e),
            _ => None,
        }
    }

    /// [`Error::other`] で包んだ失敗なら、その値。
    pub fn source_other(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            Kind::Other(e) => Some(&**e),
            _ => None,
        }
    }
}

impl<E: Exception> From<E> for Error {
    fn from(e: E) -> Error {
        Error(Kind::Exception(Box::new(e)))
    }
}

impl From<ClassificationError> for Error {
    fn from(e: ClassificationError) -> Error {
        Error(Kind::Classification(e))
    }
}

impl From<CaseError> for Error {
    fn from(e: CaseError) -> Error {
        Error(Kind::Case(e))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Kind::Exception(e) => f.write_str(e.fqn()),
            Kind::Classification(e) => e.fmt(f),
            Kind::Case(e) => e.fmt(f),
            Kind::Unwritten(fqn) => write!(f, "{fqn}: まだ中身がない"),
            Kind::Other(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Kind::Exception(e) => write!(f, "Exception({})", e.fqn()),
            Kind::Classification(e) => e.fmt(f),
            Kind::Case(e) => e.fmt(f),
            Kind::Unwritten(fqn) => write!(f, "Unwritten({fqn})"),
            Kind::Other(e) => write!(f, "Other({e:?})"),
        }
    }
}

/// 分類の誤り: 値が、分類 `classify` のケースの、ちょうど一つに、当たらなかった。仕様の例外ではない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificationError {
    /// 分類の FQN。
    pub classify: &'static str,
    /// 当たったケースの、仕様での名前（宣言順）。空なら、どのケースにも当たらなかった。
    pub hits: Vec<&'static str>,
}

impl fmt::Display for ClassificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.hits.is_empty() {
            write!(f, "{}: どのケースにも当たらない", self.classify)
        } else {
            write!(f, "{}: 二つ以上のケースに当たる（{}）", self.classify, self.hits.join(", "))
        }
    }
}

/// 効果の入口の確かめの失敗: 絞り込んだ引数が、言ったとおりのケースになかった。仕様の例外ではない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseError {
    /// 効果の FQN。
    pub effect: &'static str,
    /// 仕様の引数名。
    pub param: &'static str,
    /// 分類の FQN。
    pub classify: &'static str,
    /// 引数の型が言ったケースの、仕様での名前。
    pub want: &'static [&'static str],
    /// 判定が返したケースの、仕様での名前。
    pub got: &'static str,
}

impl fmt::Display for CaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: 引数 {} は {} の {} のはずが、{}",
            self.effect,
            self.param,
            self.classify,
            self.want.join(" | "),
            self.got
        )
    }
}

/// 述語で決まる分類の判定。
///
/// `cases` は、ケースごとの三つ組（仕様での名前、返す値、述語の結果）。失敗した述語があれば、最初の失敗を返す。
/// なければ、真がちょうど一つなら、そのケースの値を返し、0 か、二つ以上なら、[`ClassificationError`] を返す。
pub fn classify<K, const N: usize>(classify: &'static str, cases: [(&'static str, K, Result<bool, Error>); N]) -> Result<K, Error> {
    let mut hits = Vec::new();
    let mut hit = None;
    let mut failed = None;
    for (name, case, result) in cases {
        match result {
            Ok(true) => {
                hits.push(name);
                hit = Some(case);
            }
            Ok(false) => {}
            Err(e) => {
                if failed.is_none() {
                    failed = Some(e);
                }
            }
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    match hit {
        Some(case) if hits.len() == 1 => Ok(case),
        _ => Err(ClassificationError { classify, hits }.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Secret {
        token: String,
    }

    impl Exception for Secret {
        fn fqn(&self) -> &'static str {
            "test.Secret"
        }
    }

    struct Other;

    impl Exception for Other {
        fn fqn(&self) -> &'static str {
            "test.Other"
        }
    }

    #[test]
    fn exception_shows_fqn_only() {
        let e: Error = Secret {
            token: String::from("s3cret"),
        }
        .into();
        assert_eq!(e.to_string(), "test.Secret");
        assert_eq!(format!("{e:?}"), "Exception(test.Secret)");
        assert_eq!(e.fqn(), Some("test.Secret"));
        assert_eq!(e.downcast_ref::<Secret>().map(|s| s.token.as_str()), Some("s3cret"));
        assert!(e.downcast_ref::<Other>().is_none());
    }

    #[test]
    fn other_wraps_a_failure() {
        let e = Error::other(std::io::Error::new(std::io::ErrorKind::NotFound, "no file"));
        assert_eq!(e.to_string(), "no file");
        assert_eq!(e.fqn(), None);
        assert!(e.source_other().is_some());
        assert!(e.downcast_ref::<Secret>().is_none());
    }

    #[test]
    fn classify_returns_the_only_hit() {
        let got = classify("t.C", [("A", 1, Ok(false)), ("B", 2, Ok(true))]);
        assert_eq!(got.ok(), Some(2));
    }

    #[test]
    fn classify_rejects_zero_and_two_hits() {
        let none = classify("t.C", [("A", 1, Ok(false)), ("B", 2, Ok(false))]).unwrap_err();
        assert_eq!(
            none.classification(),
            Some(&ClassificationError {
                classify: "t.C",
                hits: Vec::new()
            })
        );
        let two = classify("t.C", [("A", 1, Ok(true)), ("B", 2, Ok(true))]).unwrap_err();
        assert_eq!(two.classification().map(|e| e.hits.clone()), Some(vec!["A", "B"]));
        assert_eq!(two.to_string(), "t.C: 二つ以上のケースに当たる（A, B）");
    }

    #[test]
    fn classify_returns_the_first_failure() {
        let got = classify(
            "t.C",
            [
                ("A", 1, Ok(true)),
                ("B", 2, Err(Other.into())),
                ("C", 3, Err(Secret { token: String::new() }.into())),
            ],
        )
        .unwrap_err();
        assert_eq!(got.fqn(), Some("test.Other"));
    }

    #[test]
    fn case_error_names_the_cases() {
        let e: Error = CaseError {
            effect: "pay.capture",
            param: "payment",
            classify: "pay.Standing",
            want: &["Held"],
            got: "Pending",
        }
        .into();
        assert_eq!(e.to_string(), "pay.capture: 引数 payment は pay.Standing の Held のはずが、Pending");
        assert_eq!(e.case().map(|c| c.got), Some("Pending"));
    }
}
