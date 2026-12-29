use super::*;

/// 見えている名前一つ。
pub(super) struct Binding {
    pub(super) name: String,
    pub(super) kind: NameKind,
    /// `val` なら、`Body.vals` の添字。
    pub(super) val: Option<usize>,
    /// 読めないか: 代入が、済んでいない。
    pub(super) unassigned: bool,
    /// 分かれ道の、一部の道だけが、値を入れたか。
    pub(super) partial: bool,
    /// 宣言を囲む `for` の数。
    pub(super) loops: usize,
}

/// 囲む `disjoint` 一つの、アームの書き込み。断るのは、辿り終えたアームの書き込みだけ。
#[derive(Default)]
pub(super) struct Rivals {
    /// 辿り終えたアームが、値を入れた名前。
    pub(super) assigned: HashSet<usize>,
    /// 辿り終えたアームが、集めた名前。
    pub(super) collected: HashSet<usize>,
    /// いまのアームが、値を入れた名前。
    pub(super) assigning: HashSet<usize>,
    /// いまのアームが、集めた名前。
    pub(super) collecting: HashSet<usize>,
}

pub(super) struct Walk<'a> {
    pub(super) program: &'a Program,
    /// 単位の名前空間。
    pub(super) namespace: &'a str,
    /// 集める文、`disjoint`、`for`、`try`、`throw` の文の中を、辿らないか。
    pub(super) shallow: bool,
    pub(super) bindings: Vec<Binding>,
    /// 見えている名前の枠（外から）。中身は、`bindings` の添字。
    pub(super) frames: Vec<Vec<usize>>,
    /// 囲む `for` ごとの、そこを抜けると、集め終わる名前（外から）。
    pub(super) loops: Vec<Vec<usize>>,
    /// 囲む分かれ道ごとの、いまの道が、代入を済ませた名前（外から）。
    pub(super) sinks: Vec<Vec<usize>>,
    pub(super) rivals: Vec<Rivals>,
    pub(super) body: Body,
}
