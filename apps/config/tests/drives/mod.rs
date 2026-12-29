//! Windows のドライブで始まるパスと、`\` で始まるパスは、どの OS でも、絶対パス（`Requirement.CONFIG_REQ2`）。

use hozo_common::generated::Diagnostic;
use hozo_config::generated::Unit;
use hozo_runtime::testing::Suite;

use crate::loading::{assert_diagnostics, load, strings, PATH};

/// `sources`、`imports`、`plugin_dirs` の、絶対パスの要素は、要素ごとに、CFG_REQ3 で、使わない。
pub fn keys(t: &mut Suite) {
    t.case("sources の、ドライブと \\ で始まる glob は、CFG_REQ3 で、sources に入れない", || {
        let got = load("[hozo]\nsources = [\"a.hozo\", \"C:/x/*.hozo\", \"c:\\\\x\", \"\\\\\\\\srv\\\\s\"]\n");
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 3]);
        assert_eq!(got.sources, strings(&["a.hozo"]));
    });
    t.case("imports と plugin_dirs の、ドライブで始まる要素は、CFG_REQ3 で、使わない", || {
        let got = load("[hozo]\nsources = []\nimports = [\"D:/s/*.hozo\", \"b.hozo\"]\nplugin_dirs = [\"p\", \"D:/p\"]\n");
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 2]);
        assert_eq!((got.imports, got.plugin_dirs), (strings(&["b.hozo"]), strings(&["p"])));
    });
    t.case(
        "ドライブに見えない綴り（英字が二つ、: が二番目でない）は、相対パス",
        || {
            let got = load("[hozo]\nsources = [\"ab:/x.hozo\", \"a/c:.hozo\"]\n");
            assert_diagnostics(&got.diagnostics, &[]);
        },
    );
}

/// 単位の `in` の、ドライブで始まる glob は、CFG_REQ3 で、その単位の `in` を拒否する。
pub fn scope(t: &mut Suite) {
    t.case("in の、ドライブで始まる glob は、CFG_REQ3。その単位の rejected は、in", || {
        let got = load("[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [\"C:/spec/*.hozo\"]\n");
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
        let named = |d: &Diagnostic| d.message.contains("C:/spec/*.hozo");
        assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1);
        assert_eq!(got.units[0].rejected, strings(&["in"]));
    });
}

/// 単位の `out` が、ドライブで始まれば、ルートの下のディレクトリでない。
pub fn out(t: &mut Suite, units: &dyn Fn(Vec<Unit>) -> Vec<Diagnostic>, unit: Unit) {
    t.case(
        "out が、ドライブか \\ で始まる単位は、CFG_REQ3 で、使わない",
        || {
            let placed = |out: &str| Unit {
                out: out.to_string(),
                ..unit.clone()
            };
            let got = units(vec![placed("C:/gen"), placed("\\gen")]);
            assert_diagnostics(&got, &[("CFG_REQ3", PATH); 2]);
        },
    );
}
