//! `Requirement.CONFIG_REQ32` のケース。

use super::*;

pub(super) fn config_req32(t: &mut Suite) {
    const A: &str = "a.hozo";
    const B: &str = "b.hozo";
    t.case(
            "使う宣言の名前空間を、同じベースで出力する単位がなければ、診断 CFG_REQ15。メッセージは、単位、使う宣言、名前空間、ベースを含む",
            || {
                let all = [declared("a", A, &["b.M"]), declared("b", B, &[])];
                let got = housed(&[housing(3, "a", "go", &[A, B])], &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                for part in ["3 番目", "\"a\"", "b.M", "\"b\"", "go"] {
                    assert!(got[0].contains(part), "{part}: {got:?}");
                }
            },
        );
    t.case(
            "同じベースの単位が、その名前空間か、最も近い祖先を出力していれば、診断にしない。ベースが違えば、診断",
            || {
                let all = [declared("a", A, &["b.c.M"]), declared("b.c", B, &[])];
                let user = housing(1, "a", "go", &[A, B]);
                let same = [user.clone(), housing(2, "b", "go", &[A, B])];
                assert_eq!(housed(&same, &all, &[]), Vec::<String>::new());
                let exact = [user.clone(), housing(2, "b.c", "go", &[A, B])];
                assert_eq!(housed(&exact, &all, &[]), Vec::<String>::new());
                let other = [user.clone(), housing(2, "b", "rust", &[A, B])];
                assert_eq!(housed(&other, &all, &[]).len(), 1);
            },
        );
    t.case(
            "より近い祖先を namespace に書いた単位があれば、遠い祖先の単位は、その名前空間を出力しない。近い単位のベースが、決まらなくても",
            || {
                let all = [declared("a", A, &["b.c.M"]), declared("b.c", B, &[])];
                let user = housing(1, "a", "go", &[A, B]);
                let far = housing(2, "b", "go", &[A, B]);
                let near = [user.clone(), far.clone(), housing(3, "b.c", "rust", &[A, B])];
                assert_eq!(housed(&near, &all, &[]).len(), 1);
                let unsettled = [user, far, scoped(scoping(3, "b.c", &[]), &[A, B])];
                assert_eq!(housed(&unsettled, &all, &[]).len(), 1);
            },
        );
    t.case(
            "対象のファイルに、宣言のない名前空間は、出力しない: 置き場にならず、その宣言の使う宣言も、確かめない",
            || {
                let all = [declared("a", A, &["b.M"]), declared("b", B, &["c.N"])];
                let units = [housing(1, "a", "go", &[A]), housing(2, "b", "go", &[A])];
                let got = housed(&units, &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("1 番目"), "{got:?}");
            },
        );
    t.case(
        "ベースが、ちょうど一つに決まらない単位は、確かめず、置き場にもならない",
        || {
            let all = [declared("a", A, &["b.M"]), declared("b", B, &["a.N"])];
            let unsettled = scoped(scoping(2, "b", &[]), &[A, B]);
            let got = housed(&[housing(1, "a", "go", &[A, B]), unsettled], &all, &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert!(got[0].contains("1 番目"), "{got:?}");
        },
    );
    t.case(
        "op は、単位の対象のファイルにあるものだけを数える。ほかの宣言は、ファイルによらない",
        || {
            let op = as_op(declared("a", B, &["b.M"]));
            let all = [declared("a", A, &[]), op.clone(), declared("b", B, &[])];
            assert_eq!(
                housed(&[housing(1, "a", "go", &[A])], &all, &[]),
                Vec::<String>::new()
            );
            assert_eq!(
                housed(&[housing(1, "a", "go", &[A, B])], &all, &[]).len(),
                1
            );
            let model = Declared { op: false, ..op };
            let all = [declared("a", A, &[]), model, declared("b", B, &[])];
            assert_eq!(housed(&[housing(1, "a", "go", &[A])], &all, &[]).len(), 1);
        },
    );
    t.case(
        "診断は、単位と、足りない名前空間の組ごとに、一つ。並びは、単位の順、使う宣言の順",
        || {
            let all = [
                declared("a", A, &["c.N", "b.M", "c.O"]),
                declared("a.sub", A, &["b.P"]),
                declared("z", A, &["b.M"]),
            ];
            let units = [housing(1, "z", "go", &[A]), housing(2, "a", "go", &[A])];
            let got = housed(&units, &all, &[]);
            assert_eq!(got.len(), 3, "{got:?}");
            assert!(
                got[0].contains("1 番目") && got[0].contains("b.M"),
                "{got:?}"
            );
            assert!(
                got[1].contains("2 番目") && got[1].contains("c.N"),
                "{got:?}"
            );
            assert!(
                got[2].contains("2 番目") && got[2].contains("b.M"),
                "{got:?}"
            );
        },
    );
    t.case(
        "グローバルの名前空間は、どの単位も、出力しない: グローバルの名前空間の宣言を使えば、診断",
        || {
            let all = [declared("a", A, &["Top"]), declared("", A, &["a.M"])];
            let got = housed(&[housing(1, "a", "go", &[A])], &all, &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert!(
                got[0].contains("Top") && got[0].contains("グローバル"),
                "{got:?}"
            );
        },
    );
    t.case(
            "読む側の宣言の置き場は、語彙の持ち主の置き場でもよい。別のプロジェクトの置き場は、数えない",
            || {
                let all = [declared("a", A, &["http.Status"])];
                let units = [housing(1, "a", "go", &[A])];
                let owner = abroad(None, None, &[("http", "go")]);
                assert_eq!(housed(&units, &all, &[owner]), Vec::<String>::new());
                let wrong = abroad(None, None, &[("http", "rust"), ("web", "go")]);
                assert_eq!(housed(&units, &all, &[wrong]).len(), 1);
                let project = abroad(Some(0), Some("../other"), &[("http", "go")]);
                assert_eq!(housed(&units, &all, &[project]).len(), 1);
            },
        );
    t.case(
            "別のプロジェクトの宣言の置き場は、そのプロジェクトの置き場だけ。メッセージは、そのディレクトリを含む",
            || {
                let all = [
                    from_project(declared("a", A, &["b.M"]), 1),
                    declared("b", B, &[]),
                ];
                let units = [housing(1, "a", "go", &[A, B]), housing(2, "b", "go", &[A, B])];
                let zero = abroad(Some(0), Some("../zero"), &[("b", "go")]);
                let one = |homes: &[(&str, &str)]| abroad(Some(1), Some("../one"), homes);
                assert_eq!(housed(&units, &all, &[zero.clone(), one(&[("b", "go")])]), Vec::<String>::new());
                let got = housed(&units, &all, &[zero, one(&[("b", "rust")]), abroad(None, None, &[("b", "go")])]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("../one") && got[0].contains("b.M"), "{got:?}");
            },
        );
    t.case(
            "op units は、使える単位ごとに、ちょうど一つに決まったベースを返す。決まらない単位には、ない",
            || {
                let all = vec![
                    unit(1, &["go", "go-x"]),
                    unit(2, &["go", "go-b"]),
                    unit(3, &["go-x"]),
                    unit(4, &["ts"]),
                    unit(5, &["go", "nowhere"]),
                ];
                let got = units(&with_units(all.clone()), &[standard()]);
                assert_eq!(usable(&got), all);
                let bases: Vec<Option<&str>> = got.targets.iter().map(|each| each.base.as_deref()).collect();
                assert_eq!(bases, vec![Some("go"), None, None, Some("ts"), None]);
            },
        );
    t.case(
            "op homes は、ベースの決まった単位が出力する名前空間と、そのベース。単位の順で、同じ組は、一度だけ",
            || {
                let all = [declared("b.z", A, &[]), declared("a", A, &[]), declared("b.c", B, &[]), declared("b.d.e", B, &[]), declared("a", B, &[]), declared("", A, &[])];
                let units = vec![
                    housing(1, "b", "go", &[A, B]),
                    housing(1, "b.d", "go", &[A, B]),
                    housing(2, "a", "go", &[A]),
                    housing(3, "a", "go", &[B]),
                    housing(4, "a", "rust", &[B]),
                    scoped(scoping(5, "b", &[]), &[A, B]),
                ];
                let got = hozo_config::ops().homes(&units, &all.to_vec());
                let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
                let pairs: Vec<(&str, &str)> = got.iter().map(|home| (home.namespace.as_str(), home.base.as_str())).collect();
                assert_eq!(pairs, vec![("b.z", "go"), ("b.c", "go"), ("b.d.e", "go"), ("a", "go"), ("a", "rust")]);
            },
        );
    t.case(
            "別のプロジェクトの宣言の診断は、単位と、プロジェクトと、名前空間の組ごとに、一つ。op の数え方は、読む側の宣言と同じ",
            || {
                let mut user = declared("a", A, &["b.M", "b.N", "b.M", "c.O"]);
                for (used, project) in user.uses.iter_mut().zip([0, 0, 1, 0]) {
                    used.project = Some(project);
                }
                let places = [abroad(Some(0), Some("../zero"), &[]), abroad(Some(1), Some("../one"), &[])];
                let units = [housing(1, "a", "go", &[A])];
                let got = housed(&units, &[user.clone()], &places);
                assert_eq!(got.len(), 3, "{got:?}");
                assert!(got[0].contains("../zero") && got[0].contains("b.M"), "{got:?}");
                assert!(got[1].contains("../one") && got[1].contains("b.M"), "{got:?}");
                assert!(got[2].contains("../zero") && got[2].contains("c.O"), "{got:?}");
                let elsewhere = Declared { file: B.to_string(), ..as_op(user) };
                let all = [declared("a", A, &[]), elsewhere];
                assert_eq!(housed(&units, &all, &places), Vec::<String>::new());
            },
        );
    t.case(
            "プロジェクトの Abroad がなければ、そのプロジェクトの宣言は、確かめない。語彙の持ち主の Abroad の dir は、メッセージに使わない",
            || {
                let units = [housing(1, "a", "go", &[A])];
                let foreign = from_project(declared("a", A, &["b.M"]), 2);
                let other = abroad(Some(0), Some("../zero"), &[]);
                assert_eq!(housed(&units, &[foreign], &[other]), Vec::<String>::new());
                let owner = abroad(None, Some("plugins/http"), &[]);
                let got = housed(&units, &[declared("a", A, &["b.M"])], &[owner]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(!got[0].contains("plugins/http"), "{got:?}");
            },
        );
    t.case(
        "同じ名前空間でも、読む側の宣言と、別のプロジェクトの宣言は、別々に確かめる",
        || {
            let mut user = declared("a", A, &["b.M", "b.N"]);
            user.uses[1].project = Some(0);
            let got = housed(
                &[housing(1, "a", "go", &[A])],
                &[user],
                &[abroad(Some(0), Some("../zero"), &[])],
            );
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(
                !got[0].contains("../zero") && got[1].contains("../zero"),
                "{got:?}"
            );
        },
    );
}
