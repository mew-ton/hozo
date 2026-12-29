//! `Requirement.CLI_REQ19` のケース。

use super::*;

pub(super) fn cli_req19(t: &mut Suite) {
    /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、`hozoc build` を走らせる。
    fn emit(p: &Project, files: &[&[(&str, &str)]]) -> Outcome {
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers = vec![answered(order, files)];
        p.emit_whole()
    }
    fn read(p: &Project, path: &str) -> Option<String> {
        fs::read_to_string(p.root.join(path)).ok()
    }
    const COUNT: &str = "0 errors, 0 warnings\n";
    t.case(
            "返ったファイルを書き、置き場ごとに、記録を残す。written は、パスの辞書順で、記録は、入らない",
            || {
                let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
                let got = emit(&p, &[&[("gen/b/z.go", "1"), ("gen/b/in/y.go", "2")], &[("gen/a/x.go", "3")]]);
                got.assert_passed(&format!(
                    "{COUNT}written: gen/a/x.go\nwritten: gen/b/in/y.go\nwritten: gen/b/z.go\n"
                ));
                assert_eq!(read(&p, "gen/b/z.go").as_deref(), Some("1"));
                assert_eq!(read(&p, "gen/b/in/y.go").as_deref(), Some("2"));
                assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("3"));
                assert_eq!(
                    read(&p, "gen/b/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/b/in/y.go\",\n  \"gen/b/z.go\"\n]\n")
                );
                assert_eq!(
                    read(&p, "gen/a/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/a/x.go\"\n]\n")
                );
            },
        );
    t.case(
            "前の記録にあって、今は書かないファイルを消す。空になったディレクトリも、置き場の下の範囲で消す。removed は、written の後ろ",
            || {
                let p = emitting(&[("a", "gen/a")]);
                emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/in/deep/y.go", "2"), ("gen/a/kept/z.go", "3")]]);
                p.file("gen/a/kept/mine.txt", "手で置いた");
                let got = emit(&p, &[&[("gen/a/x.go", "1")]]);
                got.assert_passed(&format!(
                    "{COUNT}written: gen/a/x.go\nremoved: gen/a/in/deep/y.go\nremoved: gen/a/kept/z.go\n"
                ));
                assert!(!p.root.join("gen/a/in").exists());
                assert_eq!(read(&p, "gen/a/kept/z.go"), None);
                assert_eq!(read(&p, "gen/a/kept/mine.txt").as_deref(), Some("手で置いた"));
                assert_eq!(
                    read(&p, "gen/a/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/a/x.go\"\n]\n")
                );
            },
        );
    t.case(
        "ファイルが一つもない置き場は、記録を作らず、前の記録を消す。置き場そのものは、消さない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            let got = emit(&p, &[&[]]);
            got.assert_passed(COUNT);
            assert!(!p.root.join("gen").exists());
            emit(&p, &[&[("gen/a/in/x.go", "1")]]);
            let got = emit(&p, &[&[]]);
            got.assert_passed(&format!("{COUNT}removed: gen/a/in/x.go\n"));
            let left: Vec<_> = fs::read_dir(p.root.join("gen/a")).unwrap().collect();
            assert!(left.is_empty(), "{left:?}");
        },
    );
    t.case(
            "記録のパスのうち、置き場の下にないものと、ファイルのないものは、消さず、removed にも出さない。畳んでから比べる",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                p.file("gen/b/x.go", "b")
                    .file("gen/ab/x.go", "ab")
                    .file("../out.go", "out")
                    .file("gen/a/old.go", "old")
                    .file(
                        "gen/a/.hozoc-outputs.json",
                        &format!(
                            "[\"gen/b/x.go\", \"gen/ab/x.go\", \"../out.go\", \"{}\", \"gen/a/gone.go\", \"gen/a\", \"gen/a/./old.go\"]",
                            p.outside("out.go")
                        ),
                    );
                let got = emit(&p, &[&[("gen/a/x.go", "1")], &[]]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\nremoved: gen/a/old.go\n"));
                assert_eq!(read(&p, "gen/b/x.go").as_deref(), Some("b"));
                assert_eq!(read(&p, "gen/ab/x.go").as_deref(), Some("ab"));
                assert_eq!(read(&p, "../out.go").as_deref(), Some("out"));
                assert!(p.root.join("gen/a").is_dir());
            },
        );
    t.case(
        "文字列の JSON の配列でない記録は、ないものとして扱う",
        || {
            for broken in ["{", "[1]", "{\"a\": \"gen/a/old.go\"}"] {
                let p = emitting(&[("a", "gen/a")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", broken);
                let got = emit(&p, &[&[("gen/a/x.go", "1")]]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\n"));
                assert_eq!(read(&p, "gen/a/old.go").as_deref(), Some("old"), "{broken}");
            }
        },
    );
    t.case(
        "中身が同じファイルは、書き直さない（written には、入る）。違えば、書き直す",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/y.go", "2")]]);
            let long_ago =
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
            let stamp = |path: &str| {
                let file = fs::File::options()
                    .write(true)
                    .open(p.root.join(path))
                    .unwrap();
                file.set_modified(long_ago).unwrap();
            };
            let modified =
                |path: &str| fs::metadata(p.root.join(path)).unwrap().modified().unwrap();
            for path in ["gen/a/x.go", "gen/a/y.go", "gen/a/.hozoc-outputs.json"] {
                stamp(path);
            }
            let got = emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/y.go", "changed")]]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/x.go\nwritten: gen/a/y.go\n"
            ));
            assert_eq!(modified("gen/a/x.go"), long_ago);
            assert_eq!(modified("gen/a/.hozoc-outputs.json"), long_ago);
            assert_ne!(modified("gen/a/y.go"), long_ago);
            assert_eq!(read(&p, "gen/a/y.go").as_deref(), Some("changed"));
        },
    );
    t.case(
        "例外で終わる実行は、ファイルに触れない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1")]]);
            let got = emit(&p, &[&[("gen/elsewhere/y.go", "2")]]);
            assert_eq!(got.code, 70, "{got:?}");
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
            assert!(!p.root.join("gen/elsewhere").exists());
            p.file("a.hozo", "namespace a {\n  model M { x: Nope; }\n}\n");
            let got = p.emit_whole();
            assert_eq!(got.code, 1, "{got:?}");
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
        },
    );
    t.case(
        "--no-emit は、前に書いたファイルにも、触れない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1")]]);
            let order = &p.build_whole().asked[0].2[0];
            p.asked.borrow_mut().answers = vec![answered(order, &[&[("gen/a/y.go", "2")]])];
            p.build_whole().assert_passed(COUNT);
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
            assert_eq!(read(&p, "gen/a/y.go"), None);
        },
    );
}
