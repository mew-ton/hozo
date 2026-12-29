//! `Requirement.CLI_REQ20` のケース。

use super::*;

pub(super) fn cli_req20(t: &mut Suite) {
    /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、`hozoc <args>` を走らせる。
    fn emit(p: &Project, files: &[&[(&str, &str)]], args: &[&str]) -> Outcome {
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers = vec![answered(order, files)];
        p.run_whole(args)
    }
    const COUNT: &str = "0 errors, 0 warnings\n";
    const BOTH: &[&[(&str, &str)]] = &[&[("gen/a/x.go", "1")], &[("gen/b/y.go", "2")]];
    let unknown = |names: &str| {
        format!("hozoc: 名前空間 {names} も、その子孫も、hozo.toml のどの単位の対象でもない（仕様にない名前空間も同じ）\n")
    };
    t.case(
            "引数の名前空間の出力だけを、書いて消す。ほかの出力の置き場は、記録も読まない。プラグインには、すべての出力を頼む",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", "[\"gen/a/old.go\"]")
                    .file("gen/b/old.go", "old")
                    .file("gen/b/.hozoc-outputs.json", "[\"gen/b/old.go\"]");
                let got = emit(&p, BOTH, &["build", "b"]);
                got.assert_passed(&format!("{COUNT}written: gen/b/y.go\nremoved: gen/b/old.go\n"));
                assert!(!p.root.join("gen/a/x.go").exists());
                assert!(p.root.join("gen/a/old.go").exists());
                assert_eq!(got.asked[0].2[0].request.outputs.len(), 2);
            },
        );
    t.case(
        "引数は、いくつも書ける。引数の子孫の名前空間の出力も、選ぶ",
        || {
            let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
            p.file(
                "sub.hozo",
                "namespace a.sub {\n  /** m */\n  export model M { x: string; }\n}\n",
            );
            let files: &[&[(&str, &str)]] = &[
                &[("gen/a/x.go", "1")],
                &[("gen/a/sub/z.go", "3")],
                &[("gen/b/y.go", "2")],
            ];
            let got = emit(&p, files, &["build", "a"]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/sub/z.go\nwritten: gen/a/x.go\n"
            ));
            let got = emit(&p, files, &["build", "b", "a.sub"]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/sub/z.go\nwritten: gen/b/y.go\n"
            ));
        },
    );
    t.case(
            "出力を選ばない引数があれば、UnknownNamespace（64）。names は、書いた順。ファイルに、触れない",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                for args in [&["build", "y", "a", "x"][..], &["build", "--no-emit", "y", "a", "x"], &["build", "--dry-run", "y", "a", "x"]] {
                    emit(&p, BOTH, args).assert_failed(64, &unknown("y、x"));
                }
                assert!(!p.root.join("gen").exists());
            },
        );
    t.case(
            "名前の前が同じだけの名前空間と、単位の対象でない名前空間は、選ばない。対象の名前空間の上の名前は、選ぶ",
            || {
                let p = emitting(&[("a.sub", "gen/sub"), ("b", "gen/b")]);
                p.file("sub.hozo", "namespace a.sub {\n  /** m */\n  export model M { x: string; }\n}\n");
                let files: &[&[(&str, &str)]] = &[&[("gen/sub/z.go", "3")], &[("gen/b/y.go", "2")]];
                emit(&p, files, &["build", "a.su"]).assert_failed(64, &unknown("a.su"));
                emit(&p, files, &["build", "bb"]).assert_failed(64, &unknown("bb"));
                p.file("c.hozo", "namespace c {\n  /** m */\n  export model M { x: string; }\n}\n");
                emit(&p, files, &["build", "c"]).assert_failed(64, &unknown("c"));
                let got = emit(&p, files, &["build", "a"]);
                got.assert_passed(&format!("{COUNT}written: gen/sub/z.go\n"));
            },
        );
    t.case("仕様の誤りが、先（CheckFailed）", || {
        let p = emitting(&[("a", "gen/a")]);
        p.file("a.hozo", "namespace a {\n  model M { x: Nope; }\n}\n");
        assert_eq!(p.run_whole(&["build", "x"]).code, 1);
    });
    t.case("単位の in のせいで出力でない名前空間だけを選ぶ引数は、何も書かない", || {
            let p = emitting(&[("b", "gen/b")]);
            let scoped = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\nin = [\"b.hozo\"]\n";
            let unit = "\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\n";
            p.file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{scoped}{unit}"));
            let got = emit(&p, &[&[("gen/b/y.go", "2")]], &["build", "a"]);
            got.assert_passed(COUNT);
            assert!(!p.root.join("gen").exists());
        });
}
