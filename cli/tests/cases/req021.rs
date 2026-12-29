//! `Requirement.CLI_REQ21` のケース。

use super::*;

pub(super) fn cli_req21(t: &mut Suite) {
    const COUNT: &str = "0 errors, 0 warnings\n";
    t.case(
            "--dry-run は、選んだ出力のファイルのパスを、辞書順に written に入れ、ファイルに、触れない。記録は、読まない",
            || {
                let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", "[\"gen/a/old.go\"]");
                let order = &p.build_whole().asked[0].2[0];
                let files: &[&[(&str, &str)]] = &[&[("gen/b/z.go", "1"), ("gen/b/y.go", "2")], &[("gen/a/x.go", "3")]];
                p.asked.borrow_mut().answers = vec![answered(order, files)];
                let got = p.run_whole(&["build", "--dry-run"]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\nwritten: gen/b/y.go\nwritten: gen/b/z.go\n"));
                assert!(!p.root.join("gen/b").exists());
                assert!(!p.root.join("gen/a/x.go").exists());
                assert!(p.root.join("gen/a/old.go").exists());
                let got = p.run_whole(&["build", "--dry-run", "b"]);
                got.assert_passed(&format!("{COUNT}written: gen/b/y.go\nwritten: gen/b/z.go\n"));
                p.run_whole(&["build", "--dry-run", "--no-emit"]).assert_passed(COUNT);
            },
        );
}
