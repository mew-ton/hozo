//! `Requirement.CONFIG_REQ19` のケース。

use super::*;

pub(super) fn config_req19(t: &mut Suite) {
    let read = |content: &str, codes: usize| -> TranspilerOptions {
        let got = load(content);
        let want = vec![("CFG_REQ3", PATH); codes];
        assert_diagnostics(&got.diagnostics, &want);
        got.options
    };
    t.case("鍵と、その値が、options になる", || {
        assert_eq!(
            read(
                "[options.rust]\ncrate = \"c\"\n[options.go]\n[options.Zed]\nlist = [1, \"a\"]\n",
                0
            ),
            valued(&[
                ("Zed", json!({"list": [1, "a"]})),
                ("go", json!({})),
                ("rust", json!({"crate": "c"})),
            ])
        );
    });
    t.case(
        "options がなければ、空。設定のファイルがないときと、TOML として読めないときも",
        || {
            assert_eq!(read("", 0), tables(&[]));
            assert_eq!(load_file(None).options, tables(&[]));
            assert_eq!(read("[options.go]\n[hozo\n", 1), tables(&[]));
        },
    );
    t.case(
        "options がテーブルでなければ、診断 CFG_REQ3 一つで、空",
        || {
            assert_eq!(read("options = 1\n", 1), tables(&[]));
            assert_eq!(read("options = [\"go\"]\n", 1), tables(&[]));
        },
    );
    t.case(
        "値がテーブルでない鍵は、鍵ごとに、診断 CFG_REQ3。その鍵は、入れない",
        || {
            assert_eq!(
                read(
                    "[options]\ngo = 1\nrust = { crate = \"c\" }\nts = \"x\"\n",
                    2
                ),
                valued(&[("rust", json!({"crate": "c"}))])
            );
        },
    );
    t.case("値の中に、JSON に写せない値（日時、inf、nan）がある鍵は、鍵ごとに、診断 CFG_REQ3。その鍵は、入れない", || {
            assert_eq!(
                read("[options.go]\nwhen = 1979-05-27\n[options.rust]\ndeep = { list = [{ at = 1979-05-27 }] }\n[options.ts]\nx = 1\n[options.a]\nx = inf\n[options.b]\nx = [nan]\n", 4),
                valued(&[("ts", json!({"x": 1}))])
            );
        });
}
