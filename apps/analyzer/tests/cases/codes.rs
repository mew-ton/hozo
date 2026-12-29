//! 診断のコードと、名前の代わりの印。

/// 渡すファイルのパス。
pub(super) const PATH: &str = "spec/a.hozo";

/// 同じスコープの、同じ名前の宣言のコード。
pub(super) const DUP: &str = "RES_REQ6";

/// 核の型と形の名前を持つ、型と分類の宣言のコード。
pub(super) const CORE: &str = "RES_REQ7";

/// 語彙の宣言どうしの、同じスコープの、同じ名前の宣言のコード。
pub(super) const VOC: &str = "NS_REQ3";

/// 語彙のファイルの、診断に書くパス。
/// 語彙の名前空間に、仕様が書いたブロックの診断のコード（`Requirement.ANALYZER_REQ18`）。
pub(super) const CLAIM: &str = "RES_REQ8";
/// 辿れない要素の診断のコード（`Requirement.ANALYZER_REQ82`）。
pub(super) const REACH: &str = "RES_REQ3";
/// 似た名前の宣言の診断のコード（`Requirement.ANALYZER_REQ19`）。
pub(super) const ALIKE: &str = "RES_REQ11";
/// 指す宣言が見つからない名前の診断のコード（`Requirement.ANALYZER_REQ21`）。
pub(super) const MISSING: &str = "RES_REQ1";
/// 名前空間でも、宣言でもある所を通る名前の診断のコード（`Requirement.ANALYZER_REQ22`）。
pub(super) const AMBIGUOUS: &str = "RES_REQ2";
/// 書いた位置が受け付けない種類の宣言を指す名前の診断のコード（`Requirement.ANALYZER_REQ25`）。
pub(super) const REJECTED: &str = "RES_REQ4";
/// 宣言の中の、相手と重なる名前の診断のコード（`Requirement.ANALYZER_REQ20`）。
pub(super) const RIVAL: &str = "RES_REQ12";
pub(super) const HTTP: &str = "hozo:plugin/http/spec/http.hozo";
pub(super) const WEB: &str = "hozo:plugin/web/spec/web.hozo";

/// 核の型と形の名前（`plugins/language/spec/grammar.hozo`「予約語」の 14 語）。
pub(super) const CORE_NAMES: [&str; 14] = [
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 順序の違反と、読めない字句のコード。
pub(super) const SYN: &str = "SYN_REQ3";
/// 範囲を超えるリテラルのコード。
pub(super) const LIT: &str = "LIT_REQ1";

/// scalar の `extends` の先の誤りの診断のコード（`Requirement.ANALYZER_REQ29`）。
pub(super) const BASE: &str = "TYPE_REQ9";
/// 指す宣言が一つに決まらない名前の代わり（`plugins/language/spec/ir-spec.hozo` の `IRSpec.Missing`）。
pub(super) const MISSING_SCALAR: &str = "$missing:scalar";
pub(super) const MISSING_TYPE: &str = "$missing:type";
pub(super) const MISSING_MODEL: &str = "$missing:model";
pub(super) const MISSING_STATE: &str = "$missing:state";
pub(super) const MISSING_EXCEPTION: &str = "$missing:exception";
pub(super) const MISSING_MEMBER: &str = "$missing:member";
pub(super) const MISSING_DECL: &str = "$missing:decl";

/// model の継承の誤りの診断のコード（`Requirement.ANALYZER_REQ31`）。
pub(super) const INHERIT: &str = "TYPE_REQ10";
/// インデックスのキーの型の誤りの診断のコード（`Requirement.ANALYZER_REQ32`）。
pub(super) const KEY: &str = "TYPE_REQ11";
/// 元の model にある名前のフィールドの診断のコード（`Requirement.ANALYZER_REQ33`）。
pub(super) const ADDED: &str = "TYPE_REQ13";

/// `override` で変えられない型の診断のコード（`Requirement.ANALYZER_REQ37`）。
pub(super) const CHANGE: &str = "TYPE_REQ14";
/// `override` の形の誤りの診断のコード（`Requirement.ANALYZER_REQ38`）。
pub(super) const SHAPE: &str = "TYPE_REQ15";
/// 値を、有限に作れない宣言の循環の診断のコード（`Requirement.ANALYZER_REQ39`）。
pub(super) const FINITE: &str = "TYPE_REQ18";
pub(super) const NARROWED_CYCLE: &str = "TYPE_REQ25";
/// `Requirement.ANALYZER_REQ65`
pub(super) const NARROWING: &str = "TYPE_REQ12";
/// model への参照でない exception の形の診断のコード（`Requirement.ANALYZER_REQ42`）。
pub(super) const SHAPED: &str = "TYPE_REQ21";
/// `Requirement.ANALYZER_REQ54`
pub(super) const RESULT: &str = "TYPE_REQ17";
/// `Requirement.ANALYZER_REQ57`
pub(super) const TRANSITION: &str = "STATE_REQ4";
pub(super) const MISSING_CLASSIFY: &str = "$missing:classify";
pub(super) const MISSING_READ: &str = "$missing:read";
pub(super) const MISSING_EFFECT: &str = "$missing:effect";
pub(super) const MISSING_FN: &str = "$missing:fn";
pub(super) const MISSING_DECORATOR: &str = "$missing:decorator";
/// `Requirement.ANALYZER_REQ44` の診断のコード
pub(super) const SUBJECT: &str = "CLS_REQ3";
/// `Requirement.ANALYZER_REQ45` の診断のコード
pub(super) const VALUELESS: &str = "CLS_REQ4";
/// `Requirement.ANALYZER_REQ46` の診断のコード
pub(super) const STRAY: &str = "CLS_REQ5";
pub(super) const REST: &str = "CLS_REQ7";
pub(super) const NONE_CASE: &str = "CLS_REQ8";
pub(super) const NARROWED: &str = "CLS_REQ6";
pub(super) const UNDIVIDED: &str = "CLS_REQ11";
pub(super) const OVERLAP: &str = "CLS_REQ12";
/// union のメンバーの誤りの診断のコード（`Requirement.ANALYZER_REQ35`）。
pub(super) const MEMBER: &str = "UNION_REQ1";
/// 等しいリテラルの型のアームの診断のコード（`Requirement.ANALYZER_REQ36`）。
pub(super) const LITERAL: &str = "UNION_REQ2";
