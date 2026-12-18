//! 制約の検証インターフェースと組み込み検証関数（RUST_REQ4・RUSTVALID_REQ6）。

use std::fmt;
use std::sync::OnceLock;

/// 制約違反（`path` は値までの経路、`constraint` は `min`・`max`・`length`・`count`・`pattern`・`format`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub path: String,
    pub constraint: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.constraint)
        } else {
            write!(f, "{}: {}", self.path, self.constraint)
        }
    }
}

/// 制約違反の一覧（検証順、空にならない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub violations: Vec<Violation>,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("validation failed: ")?;
        for (i, v) in self.violations.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{v}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationError {}

/// 制約を検証する trait（既定実装は制約なしとして `Ok(())`）。
pub trait Validate {
    fn validate(&self) -> Result<(), ValidationError> {
        Ok(())
    }
}

/// 再帰型で `Box` に包んだ値も同一式で検証するための転送実装。
impl<T: Validate + ?Sized> Validate for Box<T> {
    fn validate(&self) -> Result<(), ValidationError> {
        (**self).validate()
    }
}

pub fn push(violations: &mut Vec<Violation>, path: &str, constraint: &str) {
    violations.push(Violation {
        path: path.to_owned(),
        constraint: constraint.to_owned(),
    });
}

/// `result` が `Err` なら各違反の経路に `path` を前置して追加する。
pub fn append(violations: &mut Vec<Violation>, path: &str, result: Result<(), ValidationError>) {
    let Err(e) = result else { return };
    for v in e.violations {
        let path = match (path.is_empty(), v.path.is_empty()) {
            (_, true) => path.to_owned(),
            (true, false) => v.path,
            (false, false) => format!("{path}.{}", v.path),
        };
        violations.push(Violation {
            path,
            constraint: v.constraint,
        });
    }
}

pub fn finish(violations: Vec<Violation>) -> Result<(), ValidationError> {
    if violations.is_empty() {
        Ok(())
    } else {
        Err(ValidationError { violations })
    }
}

pub fn chars(v: &str) -> i64 {
    i64::try_from(v.chars().count()).unwrap_or(i64::MAX)
}

pub fn count<T>(v: &[T]) -> i64 {
    i64::try_from(v.len()).unwrap_or(i64::MAX)
}

/// 形式 `name`（`email`・`uri`・`uuid`・`date-time`）に適合するか（VALID_REQ2。未知の形式は偽）。
pub fn check_format(name: &str, v: &str) -> bool {
    match name {
        "email" => is_email(v),
        "uri" => is_uri(v),
        "uuid" => is_uuid(v),
        "date-time" => is_date_time(v),
        _ => false,
    }
}

/// RFC 5322 dot-atom（64 文字以内）+ 2 ラベル以上のドメイン。
fn is_email(v: &str) -> bool {
    let Some((local, domain)) = v.rsplit_once('@') else {
        return false;
    };
    local.len() <= 64 && is_dot_atom(local) && is_hostname(domain)
}

/// RFC 5322 dot-atom-text。
fn is_dot_atom(s: &str) -> bool {
    !s.is_empty()
        && s.split('.').all(|atom| {
            !atom.is_empty()
                && atom
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~".contains(&c))
        })
}

/// 2 ラベル以上のホスト名（各 63 文字以内、全体 253 文字以内）。
fn is_hostname(s: &str) -> bool {
    if s.is_empty() || s.len() > 253 || !s.contains('.') {
        return false;
    }
    s.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    })
}

/// RFC 3986 の絶対 URI（ASCII 可視文字のみ）。
fn is_uri(v: &str) -> bool {
    if !v.bytes().all(|c| c.is_ascii_graphic()) {
        return false;
    }
    let Some((scheme, _)) = v.split_once(':') else {
        return false;
    };
    let mut bytes = scheme.bytes();
    bytes.next().is_some_and(|c| c.is_ascii_alphabetic()) && bytes.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
}

/// RFC 4122 形式（8-4-4-4-12 の 16 進）。
fn is_uuid(v: &str) -> bool {
    v.len() == 36
        && v.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// RFC 3339 date-time（小文字 `t`/`z`・閏秒 `60` 許容、タイムゾーン必須）。
fn is_date_time(v: &str) -> bool {
    let b = v.as_bytes();
    let num = |from: usize, len: usize| -> Option<u32> {
        let digits = b.get(from..from + len)?;
        digits
            .iter()
            .try_fold(0, |n, &c| c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0')))
    };
    let at = |i: usize, c: u8| b.get(i).is_some_and(|x| x.eq_ignore_ascii_case(&c));
    let (Some(year), Some(month), Some(day)) = (num(0, 4), num(5, 2), num(8, 2)) else {
        return false;
    };
    if !at(4, b'-') || !at(7, b'-') || !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return false;
    }
    let (Some(hour), Some(minute), Some(second)) = (num(11, 2), num(14, 2), num(17, 2)) else {
        return false;
    };
    if !at(10, b'T') || !at(13, b':') || !at(16, b':') || hour > 23 || minute > 59 || second > 60 {
        return false;
    }
    let mut i = 19;
    if at(i, b'.') {
        let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        i += 1 + digits;
    }
    if at(i, b'Z') {
        return i + 1 == b.len();
    }
    if !(at(i, b'+') || at(i, b'-')) || !at(i + 3, b':') || i + 6 != b.len() {
        return false;
    }
    matches!((num(i + 1, 2), num(i + 4, 2)), (Some(h), Some(m)) if h <= 23 && m <= 59)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// 初回 [`Pattern::is_match`] 時に一度だけコンパイルする正規表現（`regex` クレート文法）。
pub struct Pattern {
    source: &'static str,
    regex: OnceLock<regex::Regex>,
}

impl Pattern {
    pub const fn new(source: &'static str) -> Pattern {
        Pattern {
            source,
            regex: OnceLock::new(),
        }
    }

    /// `v` に部分一致するか。`regex` 既定上限（10 MiB・木深さ 250）を超える式では panic する（RUSTVALID_REQ5）。
    pub fn is_match(&self, v: &str) -> bool {
        self.regex
            .get_or_init(|| regex::Regex::new(self.source).unwrap_or_else(|e| panic!("正規表現 {:?} を作れない: {e}", self.source)))
            .is_match(v)
    }
}

impl fmt::Debug for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Pattern").field(&self.source).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Positive(i64);

    impl Validate for Positive {
        fn validate(&self) -> Result<(), ValidationError> {
            let mut violations = Vec::new();
            if self.0 < 1 {
                push(&mut violations, "", "min");
            }
            finish(violations)
        }
    }

    #[test]
    fn violations_display_and_paths() {
        let mut violations = Vec::new();
        append(&mut violations, "a", Positive(1).validate());
        assert!(violations.is_empty());
        append(&mut violations, "a", Positive(0).validate());
        append(&mut violations, "", Positive(0).validate());
        append(
            &mut violations,
            "b[0]",
            Err(ValidationError {
                violations: vec![Violation {
                    path: "c".into(),
                    constraint: "length".into(),
                }],
            }),
        );
        push(&mut violations, "d", "count");
        let e = finish(violations).unwrap_err();
        let got: Vec<String> = e.violations.iter().map(ToString::to_string).collect();
        assert_eq!(got, ["a: min", "min", "b[0].c: length", "d: count"]);
        assert_eq!(e.to_string(), "validation failed: a: min; min; b[0].c: length; d: count");
        assert_eq!(finish(Vec::new()), Ok(()));
        assert_eq!(Box::new(Positive(0)).validate().unwrap_err().violations.len(), 1);
    }

    // 確かめるものを持たない型の impl は、中身を書かず、既定のメソッドが Ok(()) を返す（RUST_REQ4）
    struct Unchecked;

    impl Validate for Unchecked {}

    #[test]
    fn validate_defaults_to_ok() {
        assert_eq!(Unchecked.validate(), Ok(()));
        assert_eq!(Box::new(Unchecked).validate(), Ok(()));
    }

    #[test]
    fn counts() {
        assert_eq!(chars(""), 0);
        assert_eq!(chars("あいう"), 3);
        assert_eq!(chars("e\u{301}"), 2);
        assert_eq!(count::<u8>(&[]), 0);
        assert_eq!(count(&[1, 2, 3]), 3);
    }

    #[test]
    fn formats() {
        for (name, ok, bad) in [
            (
                "email",
                &["a@example.com", "a.b+c@x.y", "!#$%&'*+-/=?^_`{|}~@a-b.c1"][..],
                &[
                    "nobody",
                    "@x.y",
                    "a@",
                    "a@x",
                    ".a@x.y",
                    "a.@x.y",
                    "a..b@x.y",
                    "\"a b\"@x.y",
                    "a@[1.2.3.4]",
                    "a@-x.y",
                    "a@x-.y",
                    "a@x..y",
                    "あ@x.y",
                    "a@x_y.z",
                ][..],
            ),
            (
                "uri",
                &["https://example.com/a", "mailto:a@b", "x:", "a+b.c-d:/p?q#f", "http://a/%zz"][..],
                &["/relative", "1http://a", "http://a b", "http://a/\u{e9}", "", ":x", "ht_tp://a"][..],
            ),
            (
                "uuid",
                &["123e4567-e89b-12d3-a456-426614174000", "123E4567-E89B-12D3-A456-426614174000"][..],
                &[
                    "123",
                    "123e4567e89b12d3a456426614174000",
                    "123e4567-e89b-12d3-a456-42661417400g",
                    "123e4567-e89b-12d3-a456_426614174000",
                ][..],
            ),
            (
                "date-time",
                &[
                    "2024-01-02T03:04:05Z",
                    "2024-01-02t03:04:05z",
                    "2024-01-02T03:04:05.123456789+09:00",
                    "2024-02-29T23:59:60-23:59",
                    "2000-02-29T00:00:00Z",
                ][..],
                &[
                    "2024-01-02",
                    "2024-01-02T03:04:05",
                    "2024-01-02 03:04:05Z",
                    "2023-02-29T00:00:00Z",
                    "1900-02-29T00:00:00Z",
                    "2024-04-31T00:00:00Z",
                    "2024-13-01T00:00:00Z",
                    "2024-01-02T24:00:00Z",
                    "2024-01-02T03:60:00Z",
                    "2024-01-02T03:04:61Z",
                    "2024-01-02T03:04:05.Z",
                    "2024-01-02T03:04:05,5Z",
                    "2024-01-02T03:04:05+24:00",
                    "2024-01-02T03:04:05+09:60",
                    "2024-01-02T03:04:05+0900",
                    "2024-01-02T03:04:05Zx",
                    "2024-1-02T03:04:05Z",
                ][..],
            ),
        ] {
            for v in ok {
                assert!(check_format(name, v), "{name}: {v}");
            }
            for v in bad {
                assert!(!check_format(name, v), "{name}: {v}");
            }
        }
        assert!(!check_format("ipv4", "1.2.3.4"));
    }

    #[test]
    fn pattern() {
        static DIGITS: Pattern = Pattern::new("^[0-9]+$");
        assert!(DIGITS.is_match("123"));
        assert!(!DIGITS.is_match("12a"));
        assert!(Pattern::new("b").is_match("abc"));
        assert_eq!(format!("{DIGITS:?}"), "Pattern(\"^[0-9]+$\")");
    }

    #[test]
    #[should_panic(expected = "正規表現")]
    fn pattern_panics_on_bad_regex() {
        Pattern::new("(").is_match("");
    }

    // クレート regex が作れない大きさの正規表現（作った後の大きさの上限は、regex の既定の 10 MiB）は、初めて使うときに、
    // 正規表現を名指しして、パニックする（RUSTVALID_REQ5）
    #[test]
    #[should_panic(expected = r#"正規表現 "(?:[\\x{80}-\\x{10FFFF}]{1000}){1000}" を作れない: Compiled regex exceeds size limit"#)]
    fn a_pattern_over_the_size_limit_panics_on_first_use() {
        static TOO_LARGE: Pattern = Pattern::new(r"(?:[\x{80}-\x{10FFFF}]{1000}){1000}");
        let _ = TOO_LARGE.is_match("");
    }

    // 木の入れ子が、regex の既定の上限（250）より深い正規表現も、同じく、初めて使うときに、パニックする。一文字を、括弧 250 段で
    // 包んだものは、作れ、251 段では、作れない。括弧のほか、連接と繰り返しも、段に数える: 二文字を、括弧 250 段で包んだものと、
    // 二文字を、括弧と繰り返し `(?:…)*` の 125 段で包んだものは、作れない
    #[test]
    fn a_pattern_nested_deeper_than_the_limit_panics_on_first_use() {
        let nested = |open: &str, depth: usize, inner: &str, close: &str| -> &'static str {
            Box::leak(format!("{}{inner}{}", open.repeat(depth), close.repeat(depth)).into_boxed_str())
        };
        assert!(Pattern::new(nested("(?:", 250, "a", ")")).is_match("a"));
        for too_deep in [
            nested("(?:", 251, "a", ")"),
            nested("(?:", 250, "ab", ")"),
            nested("(?:", 125, "ab", ")*"),
        ] {
            let panicked = std::panic::catch_unwind(|| Pattern::new(too_deep).is_match("a"));
            let message = *panicked.unwrap_err().downcast::<String>().unwrap();
            assert!(message.starts_with("正規表現 \"(?:(?:"), "{message}");
            assert!(message.contains("を作れない: "), "{message}");
            assert!(message.contains("exceed the maximum number of nested"), "{message}");
        }
    }
}
