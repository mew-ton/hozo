use super::*;

/// 葉 `used`、`required`、`plugin`: 入っているプラグインから、選ぶ。
#[test]
fn chosen_plugins() {
    let mut s = Suite::new();
    s.case(
        "used: 単位に書いた名前がなければ、空",
        || {
            let got = Config.used(&vec![], &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "used: 比べるのは、トランスパイラの名前で、プラグインの名前では、ない",
        || {
            let plugins = vec![plugin(
                "bundle",
                &[],
                vec![transpiler("ts", &[]), transpiler("ts-http", &[])],
            )];
            assert_eq!(
                names(value(&Config.used(&strings(&["ts-http"]), &plugins))),
                vec!["bundle"]
            );
            assert_eq!(
                names(value(&Config.used(&strings(&["bundle"]), &plugins))),
                Vec::<&str>::new()
            );
        },
    );
    s.case(
        "used: 並びは、transpilers の順でなく、plugins の順。二つのトランスパイラを書いたプラグインも、一度",
        || {
            let bundle = plugin(
                "bundle",
                &[],
                vec![transpiler("ts", &[]), transpiler("ts-http", &[])],
            );
            let plugins = vec![go_valid(), bundle, go()];
            let got = Config.used(&strings(&["go", "ts-http", "ts", "go-valid"]), &plugins);
            assert_eq!(names(value(&got)), vec!["go-valid", "bundle", "go"]);
        },
    );
    s.case(
        "required: 並びは、requires の順でなく、plugins の順",
        || {
            let plugins = vec![valid(), go_http_server(), http(), go_valid(), go()];
            let got = Config.required(&strings(&["go-http-server"]), &plugins);
            assert_eq!(names(value(&got)), vec!["http", "go-valid", "go"]);
        },
    );
    s.case(
        "used: トランスパイラを提供しないプラグインは、入らない",
        || {
            let got = Config.used(&strings(&["http", "valid"]), &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "required: requires の名前のうち、入っているプラグインだけ",
        || {
            let plugins = vec![go_http_server(), http()];
            let got = Config.required(&strings(&["go-http-server"]), &plugins);
            assert_eq!(names(value(&got)), vec!["http"]);
        },
    );
    s.case(
        "required: requires の名前と比べるのは、プラグインの名前で、トランスパイラの名前では、ない",
        || {
            let bundle = || plugin("bundle", &[], vec![transpiler("ts", &[])]);
            let by_transpiler = vec![
                bundle(),
                plugin("ts-http", &[], vec![transpiler("ts-http", &["ts"])]),
            ];
            assert_eq!(
                names(value(
                    &Config.required(&strings(&["ts-http"]), &by_transpiler)
                )),
                Vec::<&str>::new()
            );
            let by_plugin = vec![
                bundle(),
                plugin("ts-http", &[], vec![transpiler("ts-http", &["bundle"])]),
            ];
            assert_eq!(
                names(value(&Config.required(&strings(&["ts-http"]), &by_plugin))),
                vec!["bundle"]
            );
        },
    );
    s.case(
        "required: 単位に書いていないトランスパイラの requires は、見ない",
        || {
            let got = Config.required(&strings(&["go"]), &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "required: どのプラグインも提供しない名前は、飛ばす",
        || {
            let got = Config.required(&strings(&["nope", "go-valid"]), &installed());
            assert_eq!(names(value(&got)), vec!["valid", "go"]);
        },
    );
    s.case("plugin: 入っていなければ、ない", || {
        assert_eq!(
            *value(&Config.plugin(&"nope".to_string(), &installed())),
            None
        );
        assert_eq!(*value(&Config.plugin(&"http".to_string(), &vec![])), None);
    });
    s.case(
        "plugin: 比べるのは、プラグインの名前で、トランスパイラの名前では、ない",
        || {
            let plugins = vec![plugin("bundle", &[], vec![transpiler("ts", &[])])];
            assert_eq!(*value(&Config.plugin(&"ts".to_string(), &plugins)), None);
        },
    );
    s.finish();
}

/// 葉 `repeated`、`distinct`、`once`、`filesOf`、`inPathOrder`、`unread`、`unmatched`。
#[test]
fn sequences() {
    let mut s = Suite::new();
    s.case("repeated: 同じ名前がなければ、空", || {
        assert_eq!(
            *value(&Config.repeated(&strings(&["a", "b", "c"]))),
            strings(&[])
        );
        assert_eq!(*value(&Config.repeated(&vec![])), strings(&[]));
    });
    s.case(
        "repeated: 大文字と小文字の違う名前は、別の名前",
        || {
            assert_eq!(
                *value(&Config.repeated(&strings(&["http", "HTTP"]))),
                strings(&[])
            );
        },
    );
    s.case(
        "repeated: 三度あれば、二つ。並びは、書いた順",
        || {
            assert_eq!(
                *value(&Config.repeated(&strings(&["a", "b", "a", "b", "a"]))),
                strings(&["a", "b", "a"])
            );
        },
    );
    s.case(
        "distinct: 同じ名前がなければ、そのまま。空は、空",
        || {
            assert_eq!(
                *value(&Config.distinct(&strings(&["c", "a", "b"]))),
                strings(&["c", "a", "b"])
            );
            assert_eq!(*value(&Config.distinct(&vec![])), strings(&[]));
        },
    );
    s.case(
        "distinct: 大文字と小文字の違う名前は、別の名前",
        || {
            assert_eq!(
                *value(&Config.distinct(&strings(&["http", "HTTP", "http"]))),
                strings(&["http", "HTTP"])
            );
        },
    );
    s.case("unread: すべて読めていれば、空", || {
        let chosen = vec![supplied("db"), supplied("http")];
        let files = vec![
            source("hozo:plugin/http/spec/http.hozo", ""),
            source("hozo:plugin/db/spec/db.hozo", ""),
        ];
        assert_eq!(*value(&Config.unread(&chosen, &files)), vec![]);
        assert_eq!(*value(&Config.unread(&vec![], &vec![])), vec![]);
    });
    s.case(
        "unread: 一つも読めていなければ、選んだ並びのまま",
        || {
            let chosen = vec![supplied("valid"), supplied("db")];
            assert_eq!(*value(&Config.unread(&chosen, &vec![])), chosen);
        },
    );
    s.case(
        "unread: 比べるのは、パスで、場所では、ない",
        || {
            let chosen = vec![supplied("http")];
            let files = vec![source("plugins/http/spec/http.hozo", "")];
            assert_eq!(*value(&Config.unread(&chosen, &files)), chosen);
        },
    );
    s.case(
        "unmatched: どの glob にも、合ったファイルがあれば、空",
        || {
            let found = vec![
                imported("a/*.hozo", &["a/x.hozo"]),
                imported("b.hozo", &["b.hozo"]),
            ];
            assert_eq!(*value(&Config.unmatched(&found)), strings(&[]));
            assert_eq!(*value(&Config.unmatched(&vec![])), strings(&[]));
        },
    );
    s.case(
        "unmatched: 同じ glob を二度渡せば、二つ。並びは、渡した順",
        || {
            let found = vec![
                imported("z.hozo", &[]),
                imported("a.hozo", &[]),
                imported("z.hozo", &[]),
            ];
            assert_eq!(
                *value(&Config.unmatched(&found)),
                strings(&["z.hozo", "a.hozo", "z.hozo"])
            );
        },
    );
    s.case(
        "once: 同じプラグインがなければ、そのまま",
        || {
            let plugins = vec![valid(), go(), http()];
            assert_eq!(*value(&Config.once(&plugins)), plugins);
            assert_eq!(*value(&Config.once(&vec![])), vec![]);
        },
    );
    s.case(
        "filesOf: 語彙を配らないプラグインは、空",
        || {
            assert_eq!(*value(&Config.files_of(&go_http_server())), vec![]);
        },
    );
    s.case(
        "inPathOrder: 比べるのは、パスで、場所では、ない",
        || {
            let files = vec![
                vocabulary_file(
                    "a/z/spec/z.hozo",
                    "hozo:plugin/z/spec/z.hozo",
                    "a/z/hozo-plugin.toml",
                ),
                vocabulary_file(
                    "z/a/spec/a.hozo",
                    "hozo:plugin/a/spec/a.hozo",
                    "z/a/hozo-plugin.toml",
                ),
            ];
            let want = vec![files[1].clone(), files[0].clone()];
            assert_eq!(*value(&Config.in_path_order(&files)), want);
        },
    );
    s.case("inPathOrder: 空の並びは、空", || {
        assert_eq!(*value(&Config.in_path_order(&vec![])), vec![]);
    });
    s.finish();
}
