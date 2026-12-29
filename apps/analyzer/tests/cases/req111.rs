//! `Requirement.ANALYZER_REQ111` のケース。

use super::*;

pub(super) fn analyzer_req111(t: &mut Suite) {
    t.case(
            "引数、`val`、`for` の変数、`catch` の名前: 値の位置、値を入れる文と集める文の左、`throw`。指す先は、宣言した字句",
            || {
                let source = "model M { id: string; }\nexception E;\nclassify R of any exception { Gone: any exception as E; Rest: any exception as else; }\nfn g(m: M): M;\nfn f(m: M, xs: M[]) {\n  val a, b: M?;\n  val all: list<M>;\n  a = m;\n  for (val x of xs) { all collect g(x); }\n  val i = m.id;\n  try { g(b ?? m); } catch (e) {\n    match (e by R) { Gone => g(m); else => throw e; };\n  }\n}\n";
                assert_eq!(
                    local_references(source),
                    [
                        "8:3 a -> a@6:7",
                        "8:7 m -> m@5:6",
                        "9:17 xs -> xs@5:12",
                        "9:23 all -> all@7:7",
                        "9:37 x -> x@9:12",
                        "10:11 m -> m@5:6",
                        "11:11 b -> b@6:10",
                        "11:16 m -> m@5:6",
                        "12:12 e -> e@11:29",
                        "12:32 m -> m@5:6",
                        "12:50 e -> e@11:29",
                    ]
                );
            },
        );
    t.case(
            "同じ名前を、内側で宣言し直すことは、ない: 見えなくなった名前と、包む相手を受ける引数は、参照にならない。呼び出しの名前は、なる",
            || {
                let source = "model M { id: string; }\nfn g(m: M): M;\nfn f(m: M, xs: M[]) {\n  for (val x of xs) { g(x); }\n  g(x);\n  m(m);\n}\ndecorator fn d(next: fn, n: int) { val k = n; next(); }\nexception E(m: M): M { return m; }\n";
                assert_eq!(
                    local_references(source),
                    [
                        "4:17 xs -> xs@3:12",
                        "4:25 x -> x@4:12",
                        "6:3 m -> m@3:6",
                        "6:5 m -> m@3:6",
                        "8:44 n -> n@8:26",
                        "9:31 m -> m@9:13",
                    ]
                );
            },
        );
}
