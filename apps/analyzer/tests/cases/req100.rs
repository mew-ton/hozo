//! `Requirement.ANALYZER_REQ100` のケース。

use super::*;

pub(super) fn analyzer_req100(t: &mut Suite) {
    let found = |content: &str| {
        let subjects = marked(content).into_iter();
        subjects
            .filter(|(code, _)| code == "MATCH_REQ6" || code == "MATCH_REQ7")
            .collect::<Vec<_>>()
    };
    t.case(
            "標準の分類の対象が、絞り込んだ型なら、絞り込む前の型で見る",
            || {
                assert_eq!(found("namespace a {\n  classify C of string? { P; Q; }\n  classify L of string[] { X; Y; }\n  fn f(x: string? on C.P, xs: string[] on L.X) {\n    match (x by nullable) { None => none; Some => none; }\n    match (xs by list) { Empty => none; HasItems => none; }\n    match (x by list) { Empty => none; HasItems => none; }\n    match (xs by nullable) { None => none; Some => none; }\n  }\n}\n"), marks(&[("MATCH_REQ7", "x"), ("MATCH_REQ7", "xs")]));
            },
        );
    t.case(
            "対象が、受けた例外なら、例外の分類でない分類（標準の分類も）は MATCH_REQ7。位置は、分類の名前。例外の分類は、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Kind) { A => note(); B => note(); }\n      match (e by list) { Empty => note(); HasItems => note(); }\n      match (e by Failure) { Soft => note(); Rest => note(); }\n    }\n    try {\n      send();\n    } catch (e by Session) {\n      In => note();\n      Out => note();\n    }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Kind"),
                    ("MATCH_REQ7", "list"),
                    ("MATCH_REQ7", "Session"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "例外の分類は、対象が、受けた例外でない `match`（対象を書かないものも）なら MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Failure) { Soft => note(); Rest => note(); }\n    match (by Failure) { Soft => note(); Rest => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Failure"),
                    ("MATCH_REQ7", "Failure"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "状態の分類に、対象を書いた `match` は MATCH_REQ7 で、位置は、対象。対象を書かなければ、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Session) { In => note(); Out => note(); }\n    match (token by Session) { In => note(); Out => note(); }\n    match (by Session) { In => note(); Out => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "m"),
                    ("MATCH_REQ7", "token"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "値の分類、op の分類、標準の分類に、対象を書かない `match` は MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f() {\n    match (by Kind) { A => note(); B => note(); }\n    match (by Found) { Hit => note(); Miss => note(); }\n    match (by list) { Empty => note(); HasItems => note(); }\n    match (by nullable) { None => note(); Some => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Kind"),
                    ("MATCH_REQ7", "Found"),
                    ("MATCH_REQ7", "list"),
                    ("MATCH_REQ7", "nullable"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "標準の分類 `list` の対象の型が、並びでなければ MATCH_REQ7。`nullable` の対象の型が、省略できる型でなければ MATCH_REQ7。位置は、対象。状態、引数、値で、同じ。`none` は、省略できる型として扱う",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M, ms: M[], maybe: M?) {\n    match (rows by list) { Empty => note(); HasItems => note(); }\n    match (ms by list) { Empty => note(); HasItems => note(); }\n    match (token by nullable) { None => note(); Some => note(); }\n    match (maybe by nullable) { None => note(); Some => note(); }\n    match (none by nullable) { None => note(); Some => note(); }\n    match (token by list) { Empty => note(); HasItems => note(); }\n    match (title by list) { Empty => note(); HasItems => note(); }\n    match (m by list) { Empty => note(); HasItems => note(); }\n    match (none by list) { Empty => note(); HasItems => note(); }\n    match (rows by nullable) { None => note(); Some => note(); }\n    match (title by nullable) { None => note(); Some => note(); }\n    match (1 by nullable) { None => note(); Some => note(); }\n    match (m.id by nullable) { None => note(); Some => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "token"),
                    ("MATCH_REQ7", "title"),
                    ("MATCH_REQ7", "m"),
                    ("MATCH_REQ7", "none"),
                    ("MATCH_REQ7", "rows"),
                    ("MATCH_REQ7", "title"),
                    ("MATCH_REQ7", "1"),
                    ("MATCH_REQ7", "m.id"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "値の分類と、op の分類の対象が、分類の対象の型に当てはまらなければ MATCH_REQ6。位置は、対象。当てはまる対象（絞り込んだ型も）は、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn other(): N?;\n  fn f(m: M, n: N, s: string, narrowed: M on Kind.A) {\n    val got = find();\n    val missed = other();\n    match (m by Kind) { A => note(); B => note(); }\n    match (narrowed by Kind) { A => note(); B => note(); }\n    match (got by Found) { Hit => note(); Miss => note(); }\n    match (m by Found) { Hit => note(); Miss => note(); }\n    match (n by Kind) { A => note(); B => note(); }\n    match (s by Kind) { A => note(); B => note(); }\n    match (got by Kind) { A => note(); B => note(); }\n    match (missed by Found) { Hit => note(); Miss => note(); }\n    match (s by Found) { Hit => note(); Miss => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ6", "n"),
                    ("MATCH_REQ6", "s"),
                    ("MATCH_REQ6", "got"),
                    ("MATCH_REQ6", "missed"),
                    ("MATCH_REQ6", "s"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "対象の型が `never` の分類は、どの `match` でも MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Empty) { A => note(); }\n    match (by Empty) { A => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Empty"),
                    ("MATCH_REQ7", "Empty"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "代わりの名前の分類と、型の決まらない対象は、診断にしない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Nope) { A => note(); }\n    match (gone by Kind) { A => note(); B => note(); }\n    match (gone by list) { Empty => note(); HasItems => note(); }\n  }\n}\n";
                let wants = marks(&[
                ]);
                assert_eq!(found(content), wants);
            },
        );
}
