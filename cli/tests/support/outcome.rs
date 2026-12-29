use super::*;

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

/// 一度の実行の結果: 終了コード、標準出力、標準エラー、解析が呼ばれるたびに受け取った、仕様のファイルの並び（`parsed`）と、
/// 語彙のファイルの並び（`vocabulary`）と、別のプロジェクトの並び（`projects`）、リンターが呼ばれるたびに受け取った、IR と、
/// 上限と、規則の重さの設定（`linted`）。
#[derive(Debug)]
pub(crate) struct Outcome {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) parsed: Vec<Vec<SourceFile>>,
    pub(crate) vocabulary: Vec<Vec<SourceFile>>,
    pub(crate) projects: Vec<Vec<ProjectFiles>>,
    pub(crate) linted: Vec<(Program, Limits, Vec<Setting>, Emitting)>,
    /// プラグインの実行が呼ばれるたびに受け取った、プラグイン、仕様、送る `emit`、読んだファイルのパス。
    pub(crate) asked: Vec<Sent>,
    /// `hozo.plugin_host.covered` が呼ばれるたびに受け取ったもの。
    pub(crate) queried: Vec<Vec<Query>>,
}

/// プラグインの実行のにせものが返すもの（スレッドをまたいで渡せる形）。
#[derive(Clone)]
pub(crate) struct Answers {
    pub(crate) asked: Asked,
    pub(crate) crashed: Option<Crashed>,
    pub(crate) malformed: Option<MalformedOutput>,
    pub(crate) covered: Covered,
    pub(crate) uncovered: Option<Crashed>,
}

impl Answers {
    pub(crate) fn host(&self) -> HozoPluginHostOpsFake {
        let host = HozoPluginHostOpsFake::default();
        match (self.crashed.clone(), self.malformed.clone()) {
            (Some(crashed), _) => host.ask.throws(crashed),
            (_, Some(malformed)) => host.ask.throws(malformed),
            _ => host.ask.returns(self.asked.clone()),
        }
        match self.uncovered.clone() {
            Some(crashed) => host.covered.throws(crashed),
            None => host.covered.returns(self.covered.clone()),
        }
        host
    }
}

/// `ask` が、門を通るプラグインの実行。
pub(crate) struct Gated(pub(crate) HozoPluginHostOpsFake, pub(crate) Arc<Gate>);

impl HozoPluginHostOps for Gated {
    fn covered(&self, queries: &Vec<Query>) -> Result<Covered, hozo_runtime::Error> {
        self.0.covered(queries)
    }

    fn ask(
        &self,
        plugins: &Vec<Plugin>,
        spec: &Spec,
        orders: &Vec<Order>,
        files: &Vec<String>,
    ) -> Result<Asked, hozo_runtime::Error> {
        self.1.enter();
        self.0.ask(plugins, spec, orders, files)
    }
}

/// 型 `Nope` が見つからない（`RES_REQ1`。1 行目の、始まりは、前に、UTF-8 で 48 バイト、UTF-16 で 46 文字）仕様。
pub(crate) const BROKEN_SPEC: &str = "namespace a { /** あ */ model M { /** i */ id: Nope; } }\n";

/// 誤りのない仕様。
pub(crate) const SOUND_SPEC: &str = "namespace a { /** あ */ model M { /** i */ id: string; } }\n";

/// 単位（名前空間と `out`）を並べた設定と、トランスパイラ `go` のプラグイン `golang` と、名前空間 `a`、`b` の仕様のファイル。
pub(crate) fn emitting(units: &[(&str, &str)]) -> Project {
    let unit = |(namespace, out): &(&str, &str)| {
        format!(
            "\n[[emit]]\nnamespace = \"{namespace}\"\ntranspilers = [\"go\"]\nout = \"{out}\"\n"
        )
    };
    let units: Vec<String> = units.iter().map(unit).collect();
    let p = Project::new();
    p.file(
        "hozo.toml",
        &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{}", units.concat()),
    )
    .manifest("plugins/golang/hozo-plugin.toml", GO)
    .file("plugins/golang/spec/v.hozo", "namespace go {}\n")
    .file(
        "a.hozo",
        "namespace a {\n  /** m */\n  export model M { x: string; }\n}\n",
    )
    .file(
        "b.hozo",
        "namespace b {\n  /** m */\n  export model M { x: string; }\n}\n",
    );
    p
}

/// `order` への応答: 出力ごとに、トランスパイラ `go` が、`files`（`path` と `content`）を返した。
pub(crate) fn answered(order: &Order, files: &[&[(&str, &str)]]) -> Answer {
    let result = |files: &&[(&str, &str)]| OutputResult {
        results: vec![TranspilerResult {
            files: files
                .iter()
                .map(|(path, content)| File {
                    path: path.to_string(),
                    content: content.to_string(),
                })
                .collect(),
            warnings: vec![],
            errors: None,
        }],
    };
    Answer {
        order: order.clone(),
        response: EmitResponse {
            outputs: files.iter().map(result).collect(),
        },
    }
}

pub(crate) fn no_answers() -> Asked {
    Asked {
        answers: vec![],
        diagnostics: vec![],
    }
}

impl Outcome {
    /// 解析が、ちょうど一度、パスの並び `want` のファイルで呼ばれたことを確かめる。
    pub(crate) fn assert_parsed_paths(&self, want: &[&str]) {
        assert_eq!(self.parsed.len(), 1, "parse must be called once: {self:?}");
        let got: Vec<&str> = self.parsed[0].iter().map(|f| f.path.as_str()).collect();
        assert_eq!(got, want, "{self:?}");
    }

    /// 解析が、ちょうど一度、別のプロジェクトの並び `want`（ディレクトリ、直接の相手か、ファイルのパス）で呼ばれたことを確かめる。
    pub(crate) fn assert_projects(&self, want: &[(&str, bool, &[&str])]) {
        assert_eq!(
            self.projects.len(),
            1,
            "parse must be called once: {self:?}"
        );
        let got: Vec<(&str, bool, Vec<&str>)> = self.projects[0]
            .iter()
            .map(|project| {
                let paths = project.files.iter().map(|f| f.path.as_str()).collect();
                (project.dir.as_str(), project.direct, paths)
            })
            .collect();
        let want: Vec<(&str, bool, Vec<&str>)> = want
            .iter()
            .map(|(dir, direct, paths)| (*dir, *direct, paths.to_vec()))
            .collect();
        assert_eq!(got, want, "{self:?}");
    }

    /// 解析が、ちょうど一度、語彙のファイルの並び `want`（パスと中身）で呼ばれたことを確かめる。
    pub(crate) fn assert_vocabulary(&self, want: &[(&str, &str)]) {
        assert_eq!(
            self.vocabulary.len(),
            1,
            "parse must be called once: {self:?}"
        );
        let want: Vec<SourceFile> = want
            .iter()
            .map(|(path, content)| source(path, content))
            .collect();
        assert_eq!(self.vocabulary[0], want, "{self:?}");
    }

    /// 例外 `ConfigInvalid`（終了コード 2）で、標準エラーの行が、順に、`starts` のそれぞれで始まり（メッセージは、空でない）、
    /// 最後が、件数の行 `count`。標準出力は、空。
    pub(crate) fn assert_misconfigured(&self, starts: &[&str], count: &str) {
        assert_eq!((self.code, self.stdout.as_str()), (2, ""), "{self:?}");
        let lines: Vec<&str> = self.stderr.split('\n').collect();
        assert_eq!(lines.len(), starts.len() + 2, "{self:?}");
        for (line, start) in lines.iter().zip(starts) {
            assert!(
                line.starts_with(start) && line.len() > start.len(),
                "want a line starting with {start:?}: {self:?}"
            );
        }
        assert_eq!(lines[starts.len()], count, "{self:?}");
        assert_eq!(lines[starts.len() + 1], "", "{self:?}");
    }

    /// リンターが、ちょうど一度、解析が返した IR と、上限 `limits` と、規則の重さの設定 `settings` で呼ばれたことを確かめる。
    pub(crate) fn assert_linted(&self, limits: Limits, settings: &[Setting]) {
        let got: Vec<(Program, Limits, Vec<Setting>)> = self
            .linted
            .iter()
            .map(|(program, limits, settings, _)| {
                (program.clone(), limits.clone(), settings.clone())
            })
            .collect();
        assert_eq!(
            got,
            vec![(analyzed_program(), limits, settings.to_vec())],
            "{self:?}"
        );
    }

    /// リンターが、ちょうど一度、出力の単位 `want` で呼ばれたことを確かめる。
    pub(crate) fn assert_emitting(&self, want: &Emitting) {
        let got: Vec<&Emitting> = self.linted.iter().map(|(_, _, _, all)| all).collect();
        assert_eq!(got, vec![want], "{self:?}");
    }

    /// 成功: 終了コード 0 で、標準出力が `stdout`、標準エラーは、空。
    pub(crate) fn assert_passed(&self, stdout: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (0, stdout, "")
        );
    }

    /// 例外: 終了コード `code` で、標準エラーが `stderr`、標準出力は、空。
    pub(crate) fn assert_failed(&self, code: i32, stderr: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (code, "", stderr)
        );
    }
}

/// 解析が返す IR の版。
pub(crate) fn ir_version() -> String {
    let analyzed = hozo_analyzer::ops().analyze(&vec![], &vec![], &vec![]);
    analyzed.unwrap().program.version
}

/// 解析のにせものが返す IR。版は、解析が返すもの。
pub(crate) fn analyzed_program() -> Program {
    Program {
        version: ir_version(),
        namespaces: vec![
            Namespace {
                name: "a".to_string(),
                description: None,
                decls: vec![],
            },
            Namespace {
                name: "b.deep".to_string(),
                description: None,
                decls: vec![],
            },
        ],
        binds: vec![],
        projects: vec![],
        vocabulary_owners: vec![],
    }
}

/// 既定の上限（`hozo.config.Requirement.CONFIG_REQ11`）。
pub(crate) const DEFAULT_LIMITS: Limits = Limits {
    max_bindings: 5,
    max_nesting: 3,
};

pub(crate) fn setting(key: &str, level: Level) -> Setting {
    Setting {
        key: key.to_string(),
        level,
    }
}

pub(crate) fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// 位置 `line`:`col` から、一文字の範囲。
pub(crate) fn at(line: i64, col: i64) -> Option<Range> {
    span((line, col), (line, col + 1))
}
