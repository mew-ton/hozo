//! `Requirement.ANALYZER_REQ102` のケース。

use super::*;

pub(super) fn analyzer_req102(t: &mut Suite) {
    const OTHER: &str = "namespace b {\n  export model Item { id: string; }\n  model Secret { id: string; }\n  export union Shape { Dot: { x: int; }; Named: Item; }\n  state items: list<Item>;\n  effect fn save(item: Item): effects items.post;\n  fn helper(item: Item): Item;\n  export fn keep(item: Item): Item {\n    save(item);\n    return helper(item);\n  }\n  state mark: single<boolean>;\n  bind mark to b.*;\n}\n";
    let other = |direct: bool| -> Vec<Other<'static>> {
        vec![("other", direct, &[("other/b.hozo", OTHER)])]
    };
    t.case(
            "direct のプロジェクトの、export の宣言は、名前で書ける: 診断も、読めないプロジェクトも、ない",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.keep(item);\n  }\n  model Box { shape: b.Shape; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
            "export でない宣言を指す名前は RES_REQ1: 宣言の木の名前も、配線の本体の、呼ぶ op の名前も。位置は、その名前",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.helper(item);\n  }\n  model Box { secret: b.Secret; item: b.Item; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "b.Secret"), ("RES_REQ1", "b.helper")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
            "同じ名前空間に書いた、修飾しない名前でも、export でない宣言は RES_REQ1。export を書けない種類の宣言（状態、効果）も",
            || {
                let own = "namespace b {\n  model Box { secret: Secret; item: Item; }\n  read fn all(): Item[] reads items;\n  fn g(item: Item) {\n    save(item);\n    items.post(item);\n  }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[
                        ("RES_REQ1", "Secret"),
                        ("RES_REQ1", "items"),
                        ("RES_REQ1", "save"),
                        ("RES_REQ1", "items.post"),
                    ])
                );
                let reader = op_named(&got.program, "b", "b.g");
                assert_eq!(reader.inferred.effects, vec![], "{reader:?}");
            },
        );
    t.case(
            "見えない宣言を指す名前は、RES_REQ1 だけ: 位置が受け付けない種類の宣言でも、その先を辿っても、ほかの診断にならない",
            || {
                let own = "namespace a {\n  model Box { wrong: b.helper; deep: b.Secret.x.y; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "b.helper"), ("RES_REQ1", "b.Secret.x.y")])
                );
            },
        );
    t.case(
            "デコレータの適用と、throws の節に書いた名前も、見えない宣言なら RES_REQ1",
            || {
                let marked: &[(&str, &str)] = &[(
                    "c/c.hozo",
                    "namespace c {\n  decorator fn hidden();\n  export decorator fn shown();\n  exception Quiet;\n  export exception Loud;\n}\n",
                )];
                let own = "namespace a {\n  @c.hidden\n  @c.shown\n  fn f(): throws c.Quiet, c.Loud;\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, marked)]);
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "c.hidden"), ("RES_REQ1", "c.Quiet")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
        "語彙のファイルに書いた名前も、見えない宣言を指せば RES_REQ1",
        || {
            const WORDS: &str = "hozo:plugin/v/v.hozo";
            let supplied = "namespace v {\n  model Word { item: b.Item; secret: b.Secret; }\n}\n";
            let got = analyzed_across(
                &[(PATH, "namespace a {}\n")],
                &[(WORDS, supplied)],
                &other(true),
            );
            assert_eq!(
                spotted(WORDS, supplied, &got.diagnostics),
                marks(&[("RES_REQ1", "b.Secret")])
            );
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
        "direct が偽のプロジェクトの宣言は、export でも RES_REQ1",
        || {
            let own = "namespace a {\n  model Box { item: b.Item; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(false));
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ1", "b.Item")])
            );
        },
    );
    t.case(
        "別のプロジェクトのファイルに書いた名前は、そのプロジェクトの、export でない宣言を指せる",
        || {
            let got = analyzed_across(&[(PATH, "namespace a {}\n")], &[], &other(true));
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "仕様の宣言が、別のプロジェクトの宣言と、同じスコープの、同じ名前なら RES_REQ6。export かによらない",
            || {
                let own = "namespace b {\n  model Item { id: string; }\n  model Secret { id: string; }\n  model Fresh { id: string; }\n}\nnamespace c {\n  model Item { id: string; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ6", "Item"), ("RES_REQ6", "Secret")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
        "仕様の宣言が、別のプロジェクトの宣言と、大文字と小文字と `_` だけが違う名前なら RES_REQ11",
        || {
            let own =
                "namespace b {\n  model item { id: string; }\n  model Sec_ret { id: string; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(true));
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ11", "item"), ("RES_REQ11", "Sec_ret")])
            );
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "別のプロジェクトの宣言の先を辿る名前も、宣言が見えるときだけ、書ける",
            || {
                let own = "namespace a {\n  model Box { m: c.M on c.K.A; }\n}\n";
                let cased: &[(&str, &str)] = &[(
                    "c/c.hozo",
                    "namespace c {\n  export model M { id: string; }\n  export classify K of M { A; B; }\n}\n",
                )];
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, cased)]);
                assert_eq!(got.diagnostics, vec![]);
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", false, cased)]);
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "c.M"), ("RES_REQ1", "c.K.A")])
                );
            },
        );
    t.case(
        "direct が偽のプロジェクトの op は、配線の本体から、呼べない: RES_REQ1",
        || {
            let own = "namespace a {\n  fn f(item: string) {\n    c.note(item);\n  }\n}\n";
            let noted: &[(&str, &str)] = &[(
                "c/c.hozo",
                "namespace c {\n  export fn note(item: string);\n}\n",
            )];
            let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, noted)]);
            assert_eq!(got.diagnostics, vec![]);
            let got = analyzed_across(&[(PATH, own)], &[], &[("c", false, noted)]);
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ1", "c.note")])
            );
        },
    );
    t.case(
            "別のプロジェクトの、核の型の名前の宣言、語彙の名前空間のブロック、似た名前の宣言（前のプロジェクトの宣言とも）は、そのプロジェクトを、読めないものにする",
            || {
                let core: &[(&str, &str)] = &[("p/p.hozo", "namespace p {\n  model string { id: int; }\n}\n")];
                let block: &[(&str, &str)] = &[("q/q.hozo", "namespace w {\n  model Mine { id: string; }\n}\n")];
                let alike: &[(&str, &str)] = &[("r/r.hozo", "namespace r {\n  model Item { id: string; }\n  model item { id: string; }\n}\n")];
                let fine: &[(&str, &str)] = &[("s/s.hozo", "namespace s {\n  model Item { id: string; }\n}\n")];
                let twin: &[(&str, &str)] = &[("t/t.hozo", "namespace s {\n  model it_em { id: string; }\n}\n")];
                let projects = [
                    ("p", true, core),
                    ("q", true, block),
                    ("r", true, alike),
                    ("s", true, fine),
                    ("t", true, twin),
                ];
                let vocabulary = [("hozo:plugin/w/w.hozo", "namespace w {\n  model Word { id: string; }\n}\n")];
                let got = analyzed_across(&[(PATH, "namespace a {}\n")], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(
                    got.unreadable,
                    vec!["p".to_string(), "q".to_string(), "r".to_string(), "t".to_string()]
                );
            },
        );
    t.case(
            "別のプロジェクトのファイルを指す診断は、返さず、そのプロジェクトを、読めないものにする。並びは、渡した順",
            || {
                let broken: &[(&str, &str)] = &[("z/z.hozo", "namespace z {\n  export model Z { id: Nowhere; }\n}\n")];
                let clean: &[(&str, &str)] = &[("m/m.hozo", "namespace m {\n  export model M { id: string; }\n}\n")];
                let unread: &[(&str, &str)] = &[("a/a.hozo", "namespace q {\n  export model {\n}\n")];
                let projects = [("z", true, broken), ("m", true, clean), ("a", false, unread)];
                let own = "namespace a {\n  model Box { m: m.M; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, vec!["z".to_string(), "a".to_string()]);
            },
        );
    t.case(
            "別のプロジェクトの宣言が、語彙か、前のプロジェクトの宣言と、同じ名前なら、そのプロジェクトは、読めない",
            || {
                let first: &[(&str, &str)] = &[("p/p.hozo", "namespace s {\n  model Same { id: string; }\n}\n")];
                let second: &[(&str, &str)] = &[("q/q.hozo", "namespace s {\n  model Same { id: string; }\n}\n")];
                let worded: &[(&str, &str)] = &[("r/r.hozo", "model Word { id: string; }\n")];
                let projects = [("p", true, first), ("q", true, second), ("r", true, worded)];
                let vocabulary = [("hozo:plugin/w/w.hozo", "model Word { id: string; }\n")];
                let got = analyzed_across(&[(PATH, "namespace a {}\n")], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, vec!["q".to_string(), "r".to_string()]);
            },
        );
    t.case(
        "宣言の頭か、配線の本体が読めない、別のプロジェクトも、読めないものにする",
        || {
            let head: &[(&str, &str)] = &[("h/h.hozo", "namespace h {\n  scalar ;\n}\n")];
            let body: &[(&str, &str)] = &[(
                "w/w.hozo",
                "namespace w {\n  fn f() {\n    val = ;\n  }\n}\n",
            )];
            let fine: &[(&str, &str)] = &[("s/s.hozo", "namespace s {\n  fn f() {\n  }\n}\n")];
            let projects = [("h", true, head), ("s", true, fine), ("w", true, body)];
            let got = analyzed_across(&[(PATH, "namespace a {}\n")], &[], &projects);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(got.unreadable, vec!["h".to_string(), "w".to_string()]);
        },
    );
    t.case(
        "読む側の誤りは、別のプロジェクトを、読めないものにしない",
        || {
            let own = "namespace a {\n  model Box { item: Nowhere; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(true));
            assert_eq!(codes(&got.diagnostics), vec!["RES_REQ1"]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "IR の projects は、渡した並びで、namespaces は、空。別のプロジェクトの宣言は、export でないものも、IR に入り、project は、その添字。仕様と語彙の宣言は、持たない",
            || {
                let more: &[(&str, &str)] = &[(
                    "more/c.hozo",
                    "namespace c {\n  export model Extra { id: string; }\n  union Hidden { P: { x: int; }; Q: Extra; }\n}\n",
                )];
                let projects = [("more", false, more), ("other", true, &[("other/b.hozo", OTHER)][..])];
                let own = "namespace a {\n  model Box { item: b.Item; }\n}\nnamespace b {\n  model Mine { id: string; }\n}\n";
                let vocabulary = [("hozo:plugin/v/v.hozo", "namespace v {\n  model Word { id: string; }\n}\n")];
                let got = analyzed_across(&[(PATH, own)], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                let listed: Vec<(&str, bool)> = got
                    .program
                    .projects
                    .iter()
                    .map(|project| (project.dir.as_str(), project.direct))
                    .collect();
                assert_eq!(listed, vec![("more", false), ("other", true)]);
                let configured = got.program.projects.iter();
                assert!(configured.clone().all(|project| project.namespaces.0.is_empty()));
                assert_eq!(decl_projects(&got.program, "a"), vec![("a.Box", None)]);
                assert_eq!(decl_projects(&got.program, "v"), vec![("v.Word", None)]);
                assert_eq!(
                    decl_projects(&got.program, "c"),
                    vec![
                        ("c.Extra", Some(0)),
                        ("c.Hidden", Some(0)),
                        ("c.Hidden.P", Some(0)),
                    ]
                );
                assert_eq!(
                    decl_projects(&got.program, "b"),
                    vec![
                        ("b.Mine", None),
                        ("b.Item", Some(1)),
                        ("b.Secret", Some(1)),
                        ("b.Shape", Some(1)),
                        ("b.Shape.Dot", Some(1)),
                        ("b.items", Some(1)),
                        ("b.save", Some(1)),
                        ("b.helper", Some(1)),
                        ("b.keep", Some(1)),
                        ("b.mark", Some(1)),
                    ]
                );
            },
        );
    t.case(
            "別のプロジェクトの op は、仕様の op と同じに、求めた署名と、配線の本体を持つ。bind は、IR に入れない",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.keep(item);\n  }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                let keep = op_named(&got.program, "b", "b.keep");
                assert!(keep.body.is_some(), "{keep:?}");
                assert!(keep.exported);
                let reader = op_named(&got.program, "a", "a.f");
                assert!(reader.body.is_some(), "{reader:?}");
                assert_eq!(reader.inferred.effects, keep.inferred.effects);
                assert!(!keep.inferred.effects.is_empty(), "{keep:?}");
                assert_eq!(got.program.binds, vec![]);
            },
        );
    t.case(
        "別のプロジェクトを渡さなければ、projects は、空で、どの宣言も、project を持たない",
        || {
            let own = "namespace a {\n  model Box { id: string; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &[]);
            assert_eq!(got.program.projects.len(), 0);
            assert_eq!(decl_projects(&got.program, "a"), vec![("a.Box", None)]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
}
