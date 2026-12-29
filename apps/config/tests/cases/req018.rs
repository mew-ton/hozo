//! `Requirement.CONFIG_REQ18` のケース。

use super::*;

pub(super) fn config_req18(t: &mut Suite) {
    drives::scope(t);
    let read = |content: &str, codes: usize| -> Vec<Unit> {
        let got = load(content);
        let want = vec![("CFG_REQ3", PATH); codes];
        assert_diagnostics(&got.diagnostics, &want);
        got.units
    };
    let rejected = |content: &str, codes: usize| -> Vec<Vec<String>> {
        read(content, codes)
            .into_iter()
            .map(|unit| unit.rejected)
            .collect()
    };
    t.case("単位が、書いた順に並ぶ", || {
            let content = "[[emit]]\nnamespace = \"b\"\ntranspilers = [\"rust\", \"go\"]\nout = \"./gen/b/\"\nin = [\"spec/*.hozo\"]\n[emit.options.zeta]\n[emit.options.alpha]\nx = 1\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\n";
            assert_eq!(
                read(content, 0),
                vec![
                    Unit {
                        index: 1,
                        namespace: "b".to_string(),
                        transpilers: strings(&["rust", "go"]),
                        out: "./gen/b/".to_string(),
                        options: valued(&[("alpha", json!({"x": 1})), ("zeta", json!({}))]),
                        scope: strings(&["spec/*.hozo"]),
                        rejected: vec![],
                    },
                    Unit {
                        index: 2,
                        namespace: "a".to_string(),
                        transpilers: strings(&["go"]),
                        out: "gen/a".to_string(),
                        options: tables(&[]),
                        scope: vec![],
                        rejected: vec![],
                    },
                ]
            );
        });
    t.case(
        "鍵のない単位は、文字列は、空の文字列、並びは、空",
        || {
            assert_eq!(read("[[emit]]\n", 0), vec![bare(1)]);
        },
    );
    t.case("emit がなければ、空", || {
        assert_eq!(read("", 0), vec![]);
        assert_eq!(read("[hozo]\nsources = [\"a.hozo\"]\n", 0), vec![]);
        assert_eq!(read("emit = []\n", 0), vec![]);
    });
    t.case(
        "インラインのテーブルの配列も、読む",
        || {
            let got = read("emit = [{ namespace = \"a\" }, { namespace = \"b\" }]\n", 0);
            let numbered: Vec<(i64, &str)> = got
                .iter()
                .map(|unit| (unit.index, unit.namespace.as_str()))
                .collect();
            assert_eq!(numbered, vec![(1, "a"), (2, "b")]);
        },
    );
    t.case(
        "emit が、テーブルの配列でなければ、診断 CFG_REQ3 一つで、空",
        || {
            for content in [
                "emit = 3\n",
                "emit = \"go\"\n",
                "[emit]\ntranspilers = [\"go\"]\n",
                "emit = [1, 2]\n",
                "emit = [{ namespace = \"a\" }, 1]\n",
            ] {
                assert_eq!(read(content, 1), vec![], "content: {content:?}");
            }
        },
    );
    t.case(
            "in の / で始まる glob は、glob ごとに、診断 CFG_REQ3。その単位の rejected は、in が一つで、scope は、空",
            || {
                let good = "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/2\"\nin = [\"spec/*.hozo\"]\n";
                let bad = "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/1\"\nin = [\"spec/*.hozo\", \"/abs/*.hozo\", \"/b\"]\n";
                let units = read(&format!("{bad}\n{good}"), 2);
                let read_in: Vec<(Vec<String>, Vec<String>)> =
                    units.into_iter().map(|unit| (unit.rejected, unit.scope)).collect();
                assert_eq!(
                    read_in,
                    vec![(strings(&["in"]), vec![]), (vec![], strings(&["spec/*.hozo"]))]
                );
                let got = load(&format!("{good}\n{bad}"));
                for written in ["\"/abs/*.hozo\"", "\"/b\""] {
                    let named = |d: &Diagnostic| d.message.contains(written) && d.message.contains("2 番目");
                    assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1, "{written}: {got:?}");
                }
                // 文字列の配列でない in は、型の診断だけ
                assert_eq!(rejected("[[emit]]\nin = [\"/abs/*.hozo\", 1]\n", 1), vec![strings(&["in"])]);
            },
        );
    t.case(
            "値の型が違う鍵は、鍵ごとに、診断 CFG_REQ3。鍵の名前が、rejected に入り、値は、鍵がないときと同じ",
            || {
                for (content, key) in [
                    ("[[emit]]\nnamespace = [3]\n", "namespace"),
                    ("[[emit]]\nout = 1\n", "out"),
                    ("[[emit]]\ntranspilers = 5\n", "transpilers"),
                    ("[[emit]]\ntranspilers = \"go\"\n", "transpilers"),
                    ("[[emit]]\ntranspilers = [\"a\", 1]\n", "transpilers"),
                    ("[[emit]]\nin = \"spec/*.hozo\"\n", "in"),
                    ("[[emit]]\nin = [1]\n", "in"),
                    ("[[emit]]\noptions = 1\n", "options"),
                    ("[[emit]]\n[emit.options]\ngo = 1\n[emit.options.rust]\n", "options"),
                ] {
                    let want = Unit { rejected: strings(&[key]), ..bare(1) };
                    assert_eq!(read(content, 1), vec![want], "content: {content:?}");
                }
                assert_eq!(
                    rejected("[[emit]]\ntranspilers = 3\nout = 2\nnamespace = 1\n", 3),
                    vec![strings(&["namespace", "out", "transpilers"])]
                );
            },
        );
    t.case(
        "知らない鍵は、鍵ごとに、診断 CFG_REQ3。鍵の名前が、rejected に入り、読めた鍵は、そのまま",
        || {
            let named = Unit {
                namespace: "a".to_string(),
                rejected: strings(&["color"]),
                ..bare(1)
            };
            assert_eq!(
                read("[[emit]]\nnamespace = \"a\"\ncolor = \"blue\"\n", 1),
                vec![named]
            );
            assert_eq!(
                rejected("[[emit]]\nsources = \"x\"\ncolor = \"blue\"\n", 2),
                vec![strings(&["color", "sources"])]
            );
        },
    );
    t.case("options の中に、JSON に写せない値（日時、inf、nan）があれば、値の型が違う: 入れ子のテーブルと、配列の中も", || {
            for content in [
                "[[emit]]\n[emit.options.go]\nwhen = 1979-05-27\n",
                "[[emit]]\n[emit.options.go]\nnested = { at = 1979-05-27T07:32:00Z }\n",
                "[[emit]]\n[emit.options.go]\nlist = [1, [07:32:00]]\n",
                "[[emit]]\n[emit.options.go]\nx = -inf\n",
                "[[emit]]\n[emit.options.go]\nx = { y = nan }\n",
                "[[emit]]\n[emit.options.go]\nwhen = 1979-05-27\n[emit.options.rust]\nwhen = 1979-05-27\n",
            ] {
                assert_eq!(rejected(content, 1), vec![strings(&["options"])], "content: {content:?}");
            }
        });
    t.case("拒否した鍵のある単位も、書いた順に並ぶ。番号は、1 から", || {
            let got = read("[[emit]]\nout = 1\n[[emit]]\nnamespace = \"b\"\n[[emit]]\ncolor = 1\n[[emit]]\nnamespace = \"d\"\n", 2);
            let numbered: Vec<(i64, &str, usize)> =
                got.iter().map(|unit| (unit.index, unit.namespace.as_str(), unit.rejected.len())).collect();
            assert_eq!(numbered, vec![(1, "", 1), (2, "b", 0), (3, "", 1), (4, "d", 0)]);
        });
    t.case("in は、書いた順に、scope になる。空の配列は、空", || {
            let got = read(
                "[[emit]]\nin = [\"spec/*.hozo\", \"more/*.hozo\", \"spec/*.hozo\"]\n[[emit]]\nin = []\n",
                0,
            );
            let scopes: Vec<Vec<String>> = got.into_iter().map(|unit| unit.scope).collect();
            assert_eq!(
                scopes,
                vec![strings(&["spec/*.hozo", "more/*.hozo", "spec/*.hozo"]), vec![]]
            );
        });
    t.case(
        "設定のファイルがないときと、TOML として読めないときは、空",
        || {
            assert_eq!(load_file(None).units, vec![]);
            assert_eq!(read("[[emit]]\nnamespace = \"a\"\n[hozo\n", 1), vec![]);
        },
    );
    t.case(
        "鍵 hozo が、テーブルでなくても、単位は、読む",
        || {
            assert_eq!(read("hozo = 1\n[[emit]]\nnamespace = \"a\"\n", 1).len(), 1);
        },
    );
}
