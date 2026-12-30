use super::*;

pub(super) type Got<T> = Result<T, Error>;
pub(super) type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

pub(super) fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
pub(super) fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

/// オプション: 名前ごとに、値。
pub(super) fn valued(each: &[(&str, serde_json::Value)]) -> TranspilerOptions {
    let table = |value: &serde_json::Value| {
        Options(value.as_object().unwrap().clone().into_iter().collect())
    };
    let each = each.iter();
    TranspilerOptions(
        each.map(|(name, value)| (name.to_string(), table(value)))
            .collect(),
    )
}

/// オプション: 名前ごとに、空のテーブル。
pub(super) fn tables(names: &[&str]) -> TranspilerOptions {
    let each = names.iter();
    TranspilerOptions(
        each.map(|name| (name.to_string(), Options(Default::default())))
            .collect(),
    )
}

pub(super) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

pub(super) fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// トランスパイラ: 名前と、`requires`。`language` は `go`、`seams`、`interprets`、`unsupported` は、空。
pub(super) fn transpiler(name: &str, requires: &[&str]) -> Transpiler {
    Transpiler {
        name: name.to_string(),
        requires: strings(requires),
        language: "go".to_string(),
        seams: vec![],
        interprets: vec![],
        unsupported: vec![],
        language_options: None,
    }
}

/// トランスパイラ: `seams`、`interprets`、`unsupported` が、引数のもの。
pub(super) fn declaring(
    name: &str,
    seams: &[&str],
    interprets: &[&str],
    unsupported: &[&str],
) -> Transpiler {
    Transpiler {
        seams: strings(seams),
        interprets: strings(interprets),
        unsupported: strings(unsupported),
        ..transpiler(name, &[])
    }
}

/// 単位 `unit` と、その対象のファイル `files`。対応しないデコレータは、ない。
pub(super) fn scoped(unit: Unit, files: &[&str]) -> Scoped {
    Scoped {
        target: Target {
            unit,
            unsupported: vec![],
            base: None,
        },
        files: strings(files),
    }
}

/// 7 番目の単位: `in` が `globs`、`namespace` が `namespace`。
pub(super) fn scoping(namespace: &str, globs: &[&str]) -> Unit {
    Unit {
        namespace: namespace.to_string(),
        scope: strings(globs),
        ..unit(7, &["go"])
    }
}

/// トランスパイラ: `language` が `language`。
pub(super) fn speaking(name: &str, language: &str) -> Transpiler {
    Transpiler {
        language: language.to_string(),
        ..transpiler(name, &[])
    }
}

/// トランスパイラ: `requires` は `go`、`seams` が `seams`。
pub(super) fn seaming(name: &str, seams: &[&str]) -> Transpiler {
    Transpiler {
        seams: strings(seams),
        ..transpiler(name, &["go"])
    }
}

/// 単位: `index` 番目、`namespace` は `a`、`out` は `gen/<index>`、`[emit.options]` は、ない。
pub(super) fn unit(index: i64, transpilers: &[&str]) -> Unit {
    Unit {
        index,
        namespace: "a".to_string(),
        transpilers: strings(transpilers),
        out: format!("gen/{index}"),
        options: tables(&[]),
        scope: vec![],
        rejected: vec![],
    }
}

/// 単位: 7 番目で、`out` が `out`。
pub(super) fn placed(out: &str) -> Unit {
    Unit {
        out: out.to_string(),
        ..unit(7, &["go"])
    }
}

/// 単位: 7 番目で、`[emit.options.<名前>]` が `options`。
pub(super) fn optioned(transpilers: &[&str], options: &[&str]) -> Unit {
    Unit {
        options: tables(options),
        ..unit(7, transpilers)
    }
}

/// 単位を照らした材料: `certain` のほかは、空。
pub(super) fn material(unit: Unit, certain: Vec<Transpiler>) -> Resolved {
    Resolved {
        unit,
        unprovided: vec![],
        contested: vec![],
        certain,
        unlisted: vec![],
        ambiguous: vec![],
        uninstalled: vec![],
        bases: vec![],
    }
}

/// メッセージが、空でなく、`parts` のどれも含むことを確かめる。
pub(super) fn containing(parts: &'static [&'static str]) -> Then<String> {
    then(move |got: &Got<String>| {
        let message = value(got);
        assert!(!message.is_empty(), "the message is empty");
        for part in parts {
            assert!(message.contains(part), "no {part:?} in {message:?}");
        }
    })
}

/// 入っているプラグイン `plugins/<name>`: 配る語彙のファイルと、提供するトランスパイラ。
pub(super) fn plugin(name: &str, vocabulary: &[&str], transpilers: Vec<Transpiler>) -> Manifest {
    Manifest {
        plugin: name.to_string(),
        name: name.to_string(),
        protocol: None,
        dir: format!("plugins/{name}"),
        vocabulary: strings(vocabulary),
        transpilers,
        wasm: None,
        reads: vec![],
        contracts: vec![],
        coverage: false,
    }
}

/// `plugin` に、`written` が書く `wasm` を足したもの。
pub(super) fn running(plugin: Manifest) -> Manifest {
    Manifest {
        wasm: Some("plugin.wasm".to_string()),
        ..plugin
    }
}

pub(super) fn http() -> Manifest {
    plugin("http", &["spec/http.hozo"], vec![])
}

pub(super) fn valid() -> Manifest {
    plugin("valid", &["spec/valid.hozo"], vec![])
}

pub(super) fn go() -> Manifest {
    plugin("go", &[], vec![transpiler("go", &[])])
}

pub(super) fn go_http_server() -> Manifest {
    plugin(
        "go-http-server",
        &[],
        vec![transpiler("go-http-server", &["go", "go-valid", "http"])],
    )
}

pub(super) fn go_valid() -> Manifest {
    plugin(
        "go-valid",
        &[],
        vec![transpiler("go-valid", &["go", "valid"])],
    )
}

pub(super) fn installed() -> Vec<Manifest> {
    vec![http(), valid(), go(), go_http_server(), go_valid()]
}

/// プラグインの名前。返った順。
pub(super) fn names(plugins: &[Manifest]) -> Vec<&str> {
    plugins.iter().map(|p| p.plugin.as_str()).collect()
}

/// ファイルのパス。返った順。
pub(super) fn paths(files: &[SourceFile]) -> Vec<&str> {
    files.iter().map(|f| f.path.as_str()).collect()
}

/// 語彙のファイル: 場所、パス、挙げたマニフェストのパス。
pub(super) fn vocabulary_file(location: &str, path: &str, manifest: &str) -> VocabularyFile {
    VocabularyFile {
        location: location.to_string(),
        path: path.to_string(),
        manifest: manifest.to_string(),
    }
}

/// プラグイン `plugins/<plugin>` が配る、語彙のファイル `spec/<plugin>.hozo`。
pub(super) fn supplied(plugin: &str) -> VocabularyFile {
    vocabulary_file(
        &format!("plugins/{plugin}/spec/{plugin}.hozo"),
        &format!("hozo:plugin/{plugin}/spec/{plugin}.hozo"),
        &format!("plugins/{plugin}/hozo-plugin.toml"),
    )
}

pub(super) fn not_empty() -> Then<String> {
    then(|got: &Got<String>| assert!(!value(got).is_empty(), "the message is empty"))
}

pub(super) struct Cases;
