use super::*;

/// 状態の分類のアームは、`as` の型が、state の型と等しければ、部分集合の口の答えによらず、絞り込みを持たない。
#[test]
fn equal_state_types_are_not_narrowed() {
    let content = |as_: &str| {
        format!("model M {{ }}\nmodel N {{ }}\nstate one: single<M>;\nclassify K of one {{ A: one as {as_}; B; }}\nfn nothing(): void;\nfn f(): void {{\n  match (by K) {{ A => nothing(); else => nothing(); }};\n}}\n")
    };
    let narrowed = |as_: &str| {
        let program = Analyzer
            .built(&Disjoint, &names(&content(as_), ""))
            .expect("a program");
        format!("{program:?}").contains("Narrowing {")
    };
    assert!(!narrowed("M"));
    assert!(narrowed("N"));
}

/// 口が誤りを返したら、段の葉は、それより後ろの単位の判定を、求めない。
#[test]
fn judging_stops_at_a_judge_error() {
    let judges = Judges::failing();
    let _ = Analyzer.headed(&judges, &scoped("model A { }\nmodel B { }\n"));
    assert_eq!(judges.seen().len(), 1);
}

/// 説明のコメントも、単位: 段 1 は、名前空間の説明のコメントと頭の、二つの判定を求める。
#[test]
fn comments_are_units() {
    assert_eq!(scope_codes("/** a */\nnamespace a { }\n").len(), 2);
    assert_eq!(head_codes("/** a */\nmodel M { }\n").len(), 2);
}
