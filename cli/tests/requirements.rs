//! コマンドライン `hozoc` の、要求ごとのテスト（`spec/cli.hozo` の `hozo.cli.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。コマンドを一つ走らせる関数 `hozoc::run` を、
//! 一時のディレクトリを作業ディレクトリにして、プロセスの中で呼び、名前空間 `hozo.analyzer` と `hozo.lint` の op を、基底が出した
//! にせもの（`HozoAnalyzerOpsFake`、`HozoLintOpsFake`）に替える。設定を読むのと、語彙のファイルを選ぶのは、本物（`hozo.config.load`、
//! `hozo.config.vocabulary`）。
//!
//! 期待する値は、仕様と、仕様が名指しする文書（`plugins/language/spec/diagnostics.hozo`「順序」「表示」の「text」「終了コード」、
//! `plugins/language/spec/config.hozo`「形」）から、手で書く。設定の診断のメッセージの文面は、仕様が決めていないので、その行は、
//! メッセージの前までを比べる。

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use hozo_analyzer::generated::{Analysis, ProjectFiles};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{Namespace, Program};
use hozo_ir::generated::{NamespaceConfigs, OutputView, Spec};
use hozo_ir::plugin::{
    CoverageResponse, CoveredFile, EmitResponse, File, LineRange, OutputResult, TranspilerResult,
};
use hozo_lint::generated::{Emitting, Level, Limits, Setting, Target};
use hozo_plugin_host::generated::{
    Answer, Covered, Crashed, MalformedOutput, Order, Plugin, Query, Reply,
};
use hozo_runtime::testing::Suite;
use hozoc::generated::rust_design::{run_requirements, Requirements};
use hozoc::generated::testkit::{HozoAnalyzerOpsFake, HozoLintOpsFake, HozoPluginHostOpsFake};
use hozoc::generated::{HozoAnalyzerOps, HozoPluginHostOps};

mod cases;
mod links;
use links::{file_uri, slashed, symlink};
mod live;
use live::{unframed, Gate, Live};
mod messages;
use messages::*;

/// プラグインの実行（`hozo.plugin_host.ask`）に渡ったもの。
type Sent = (Vec<Plugin>, Spec, Vec<Order>, Vec<String>);

/// プラグインの実行（`hozo.plugin_host.ask`）が返すもの。
type Asked = hozo_plugin_host::generated::Outcome;

/// 解析のにせもの: `analyze` は、言われたものを返し、`view` は、ほんもの。
struct Analyzer {
    fake: HozoAnalyzerOpsFake,
}

impl HozoAnalyzerOps for Analyzer {
    fn analyze(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
        projects: &Vec<ProjectFiles>,
    ) -> Result<Analysis, hozo_runtime::Error> {
        self.fake.analyze(files, vocabulary, projects)
    }

    fn view(
        &self,
        program: &Program,
        namespaces: &NamespaceConfigs,
        output: &hozo_analyzer::generated::Output,
    ) -> Result<OutputView, hozo_runtime::Error> {
        hozo_analyzer::ops().view(program, namespaces, output)
    }

    fn outline(
        &self,
        file: &SourceFile,
    ) -> Result<Vec<hozo_analyzer::generated::Symbol>, hozo_runtime::Error> {
        hozo_analyzer::ops().outline(file)
    }

    fn references(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
    ) -> Result<Vec<hozo_analyzer::generated::Reference>, hozo_runtime::Error> {
        hozo_analyzer::ops().references(files, vocabulary)
    }
}

/// 一時のプロジェクト: 作業ディレクトリ `root` と、その親 `top`（作業ディレクトリの外に、ファイルを置くため）。捨てるときに、消す。
struct Project {
    top: PathBuf,
    root: PathBuf,
    /// 環境変数 `HOZO_PLUGIN_PATH` の値。
    plugin_path: RefCell<Option<String>>,
    /// 解析のにせものが返す IR の版。なければ、`ir_version()`。
    version: RefCell<Option<String>>,
    /// プラグインの実行のにせものが返すもの。
    asked: RefCell<Asked>,
    /// プラグインの実行のにせものが投げる例外。あれば、`asked` は、返さない。
    crashed: RefCell<Option<Crashed>>,
    /// プラグインの実行のにせものが投げる、応答の形の例外。
    malformed: RefCell<Option<MalformedOutput>>,
    /// プラグインの実行のにせもの（`hozo.plugin_host.covered`）が返すもの。
    covered: RefCell<Covered>,
    /// `hozo.plugin_host.covered` が投げる例外。あれば、`covered` は、返さない。
    uncovered: RefCell<Option<Crashed>>,
}

impl Project {
    fn new() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("requirements-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let root = top.join("root");
        fs::create_dir_all(&root).unwrap();
        Project {
            top,
            root,
            plugin_path: RefCell::new(None),
            version: RefCell::new(None),
            asked: RefCell::new(no_answers()),
            crashed: RefCell::new(None),
            malformed: RefCell::new(None),
            covered: RefCell::new(Covered {
                answers: vec![],
                diagnostics: vec![],
            }),
            uncovered: RefCell::new(None),
        }
    }

    /// 空の `hozo.toml` を持つプロジェクト。
    fn configured() -> Project {
        let p = Project::new();
        p.file("hozo.toml", "");
        p
    }

    /// プラグインの実行のにせもの。
    fn host(&self) -> Rc<HozoPluginHostOpsFake> {
        Rc::new(self.answers().host())
    }

    fn answers(&self) -> Answers {
        Answers {
            asked: self.asked.borrow().clone(),
            crashed: self.crashed.borrow().clone(),
            malformed: self.malformed.borrow().clone(),
            covered: self.covered.borrow().clone(),
            uncovered: self.uncovered.borrow().clone(),
        }
    }

    /// 環境変数 `HOZO_PLUGIN_PATH` を、`value` にする。
    fn plugin_path(&self, value: &str) -> &Project {
        *self.plugin_path.borrow_mut() = Some(value.to_string());
        self
    }

    /// 作業ディレクトリの一つ上のディレクトリからの相対パス `path` の、絶対パス。
    fn outside(&self, path: &str) -> String {
        slashed(&self.top.join(path))
    }

    /// 作業ディレクトリからの相対パス `path` に、中身 `content` のファイルを置く（`../` で、外にも置ける）。
    fn file(&self, path: &str, content: &str) -> &Project {
        let full = self.root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
        self
    }

    /// 相対パス `path`（`<ディレクトリ>/hozo-plugin.toml`）に、マニフェストを置く: 鍵 `name`（ディレクトリの名前）、`wasm`、
    /// `protocol`（解析が返す IR の版）の後ろに、`content`。
    fn manifest(&self, path: &str, content: &str) -> &Project {
        self.manifest_speaking(path, &format!("protocol = \"{}\"\n", ir_version()), content)
    }

    /// 相対パス `path` に、マニフェストを置く: 鍵 `name`（ディレクトリの名前）、`wasm`、行 `protocol` の後ろに、`content`。
    fn manifest_speaking(&self, path: &str, protocol: &str, content: &str) -> &Project {
        let name = Path::new(path).parent().and_then(Path::file_name).unwrap();
        let name = name.to_str().unwrap();
        self.file(
            path,
            &format!("name = \"{name}\"\nwasm = \"plugin.wasm\"\n{protocol}{content}"),
        )
    }

    /// 作業ディレクトリからの相対パス `path` に、ディレクトリを作る。
    fn dir(&self, path: &str) -> &Project {
        fs::create_dir_all(self.root.join(path)).unwrap();
        self
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断を返さない。
    fn build(&self, parsed: Vec<Diagnostic>) -> Outcome {
        self.build_linted(parsed, vec![])
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断 `linted` を返す。
    fn build_linted(&self, parsed: Vec<Diagnostic>, linted: Vec<Diagnostic>) -> Outcome {
        self.run_linted(&["build", "--no-emit"], parsed, linted)
    }

    /// `hozoc build --no-emit` を、ほんものの解析（`hozo_analyzer::ops()`）と、リンター（`hozo_lint::ops()`）で走らせる。
    fn build_whole(&self) -> Outcome {
        self.run_whole(&["build", "--no-emit"])
    }

    /// `hozoc build` を、ほんものの解析と、リンターで走らせる。
    fn emit_whole(&self) -> Outcome {
        self.run_whole(&["build"])
    }

    fn run_whole(&self, args: &[&str]) -> Outcome {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let host = self.host();
        let code = hozoc::run(
            &self.root,
            hozoc::Tools::offline(hozoc::Workers {
                analyzer: Rc::new(hozo_analyzer::ops()),
                linter: Rc::new(hozo_lint::ops()),
                host: host.clone(),
            }),
            &args,
            &|name| match name {
                "HOZO_PLUGIN_PATH" => self.plugin_path.borrow().clone(),
                _ => None,
            },
            &mut stdout,
            &mut stderr,
        );
        Outcome {
            code,
            stdout: String::from_utf8(stdout).unwrap(),
            stderr: String::from_utf8(stderr).unwrap(),
            parsed: vec![],
            vocabulary: vec![],
            projects: vec![],
            linted: vec![],
            asked: host.ask.calls(),
            queried: host
                .covered
                .calls()
                .into_iter()
                .map(|(sent,)| sent)
                .collect(),
        }
    }

    /// `hozoc lsp` を、ほんものの解析と、リンターで走らせ、標準入力に `input` を渡して、閉じる。返すのは、終了コードと、
    /// 標準出力に書いたバイト列と、プラグインの実行が呼ばれた回数。
    fn serve_raw(&self, input: Vec<u8>) -> (i32, Vec<u8>, usize) {
        let mut live = self.live(Gate::open());
        live.write(input);
        let code = live.end();
        (code, live.written, live.gate.entered())
    }

    /// `hozoc lsp` を、別のスレッドで、ほんものの解析と、リンターで走らせる。プラグインの実行は、`gate` を通る。
    fn live(&self, gate: Arc<Gate>) -> Live {
        let root = self.root.clone();
        let plugin_path = self.plugin_path.borrow().clone();
        let answers = self.answers();
        let watched = gate.clone();
        live::start(gate, move |input, output| {
            let workers = move || hozoc::Workers {
                analyzer: Rc::new(hozo_analyzer::ops()),
                linter: Rc::new(hozo_lint::ops()),
                host: Rc::new(Gated(answers.host(), watched.clone())),
            };
            hozoc::run(
                &root,
                hozoc::Tools {
                    workers: workers(),
                    background: Arc::new(workers),
                    channel: hozoc::Channel { input, output },
                },
                &["lsp".to_string()],
                &|name| match name {
                    "HOZO_PLUGIN_PATH" => plugin_path.clone(),
                    _ => None,
                },
                &mut Vec::new(),
                &mut Vec::new(),
            )
        })
    }

    /// `hozoc lsp` に、本文 `bodies` を、順に送る。返すのは、書かれた本文。終了コードが 0 で、書かれたものが、
    /// `Content-Length: <本文のバイト数>\r\n\r\n<本文>` の並びであることも、確かめる。
    fn serve(&self, bodies: &[String]) -> Vec<String> {
        self.serve_asking(bodies).0
    }

    /// `serve` と同じ。プラグインの実行に頼んだ回数も、返す。
    fn serve_asking(&self, bodies: &[String]) -> (Vec<String>, usize) {
        let (code, written, asked) =
            self.serve_raw(bodies.iter().flat_map(|body| framed(body)).collect());
        assert_eq!(code, 0);
        let mut rest = written;
        let mut got = Vec::new();
        while !rest.is_empty() {
            let (body, left) = unframed(&rest).unwrap();
            got.push(body);
            rest = left;
        }
        (got, asked)
    }

    /// ルートからの相対パス `path` の URI。
    fn uri(&self, path: &str) -> String {
        file_uri(&format!("{}/{path}", slashed(&self.root)))
    }

    /// ルートを、作業ディレクトリにする `initialize`（`id` は 1）。
    fn initialize(&self) -> String {
        let root = file_uri(&slashed(&self.root));
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}","capabilities":{{"general":{{"positionEncodings":["utf-8"]}}}}}}}}"#
        )
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断を返さず、別のプロジェクトのうち、`unreadable` を、読めないと返す。
    fn build_unreadable(&self, unreadable: &[&str]) -> Outcome {
        let unreadable = unreadable.iter().map(ToString::to_string).collect();
        self.run_analyzed(&["build", "--no-emit"], vec![], unreadable, vec![])
    }

    /// `hozoc <args>` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断 `linted` を返す。
    fn run_linted(
        &self,
        args: &[&str],
        parsed: Vec<Diagnostic>,
        linted: Vec<Diagnostic>,
    ) -> Outcome {
        self.run_analyzed(args, parsed, Vec::new(), linted)
    }

    /// `hozoc <args>` を走らせる。解析（`hozo.analyzer.analyze`）は、IR `analyzed_program()` と、診断 `parsed` と、読めない
    /// プロジェクト `unreadable` を返し、リンター（`hozo.lint.lint`）は、診断 `linted` を返す。
    fn run_analyzed(
        &self,
        args: &[&str],
        parsed: Vec<Diagnostic>,
        unreadable: Vec<String>,
        linted: Vec<Diagnostic>,
    ) -> Outcome {
        let analyzer = Rc::new(Analyzer {
            fake: HozoAnalyzerOpsFake::default(),
        });
        let version = self.version.borrow().clone();
        analyzer.fake.analyze.returns(Analysis {
            program: Program {
                version: version.unwrap_or_else(ir_version),
                ..analyzed_program()
            },
            diagnostics: parsed,
            unreadable,
        });
        let linter = Rc::new(HozoLintOpsFake::default());
        linter.lint.returns(linted);
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let host = self.host();
        let code = hozoc::run(
            &self.root,
            hozoc::Tools::offline(hozoc::Workers {
                analyzer: analyzer.clone(),
                linter: linter.clone(),
                host: host.clone(),
            }),
            &args,
            &|name| match name {
                "HOZO_PLUGIN_PATH" => self.plugin_path.borrow().clone(),
                _ => None,
            },
            &mut stdout,
            &mut stderr,
        );
        let calls = analyzer.fake.analyze.calls();
        Outcome {
            code,
            stdout: String::from_utf8(stdout).unwrap(),
            stderr: String::from_utf8(stderr).unwrap(),
            parsed: calls.iter().map(|(files, _, _)| files.clone()).collect(),
            vocabulary: calls
                .iter()
                .map(|(_, vocabulary, _)| vocabulary.clone())
                .collect(),
            projects: calls.into_iter().map(|(_, _, projects)| projects).collect(),
            linted: linter.lint.calls(),
            asked: host.ask.calls(),
            queried: host
                .covered
                .calls()
                .into_iter()
                .map(|(sent,)| sent)
                .collect(),
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

/// 一度の実行の結果: 終了コード、標準出力、標準エラー、解析が呼ばれるたびに受け取った、仕様のファイルの並び（`parsed`）と、
/// 語彙のファイルの並び（`vocabulary`）と、別のプロジェクトの並び（`projects`）、リンターが呼ばれるたびに受け取った、IR と、
/// 上限と、規則の重さの設定（`linted`）。
#[derive(Debug)]
struct Outcome {
    code: i32,
    stdout: String,
    stderr: String,
    parsed: Vec<Vec<SourceFile>>,
    vocabulary: Vec<Vec<SourceFile>>,
    projects: Vec<Vec<ProjectFiles>>,
    linted: Vec<(Program, Limits, Vec<Setting>, Emitting)>,
    /// プラグインの実行が呼ばれるたびに受け取った、プラグイン、仕様、送る `emit`、読んだファイルのパス。
    asked: Vec<Sent>,
    /// `hozo.plugin_host.covered` が呼ばれるたびに受け取ったもの。
    queried: Vec<Vec<Query>>,
}

/// プラグインの実行のにせものが返すもの（スレッドをまたいで渡せる形）。
#[derive(Clone)]
struct Answers {
    asked: Asked,
    crashed: Option<Crashed>,
    malformed: Option<MalformedOutput>,
    covered: Covered,
    uncovered: Option<Crashed>,
}

impl Answers {
    fn host(&self) -> HozoPluginHostOpsFake {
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
struct Gated(HozoPluginHostOpsFake, Arc<Gate>);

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
const BROKEN_SPEC: &str = "namespace a { /** あ */ model M { /** i */ id: Nope; } }\n";

/// 誤りのない仕様。
const SOUND_SPEC: &str = "namespace a { /** あ */ model M { /** i */ id: string; } }\n";

/// 単位（名前空間と `out`）を並べた設定と、トランスパイラ `go` のプラグイン `golang` と、名前空間 `a`、`b` の仕様のファイル。
fn emitting(units: &[(&str, &str)]) -> Project {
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
fn answered(order: &Order, files: &[&[(&str, &str)]]) -> Answer {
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

fn no_answers() -> Asked {
    Asked {
        answers: vec![],
        diagnostics: vec![],
    }
}

impl Outcome {
    /// 解析が、ちょうど一度、パスの並び `want` のファイルで呼ばれたことを確かめる。
    fn assert_parsed_paths(&self, want: &[&str]) {
        assert_eq!(self.parsed.len(), 1, "parse must be called once: {self:?}");
        let got: Vec<&str> = self.parsed[0].iter().map(|f| f.path.as_str()).collect();
        assert_eq!(got, want, "{self:?}");
    }

    /// 解析が、ちょうど一度、別のプロジェクトの並び `want`（ディレクトリ、直接の相手か、ファイルのパス）で呼ばれたことを確かめる。
    fn assert_projects(&self, want: &[(&str, bool, &[&str])]) {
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
    fn assert_vocabulary(&self, want: &[(&str, &str)]) {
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
    fn assert_misconfigured(&self, starts: &[&str], count: &str) {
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
    fn assert_linted(&self, limits: Limits, settings: &[Setting]) {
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
    fn assert_emitting(&self, want: &Emitting) {
        let got: Vec<&Emitting> = self.linted.iter().map(|(_, _, _, all)| all).collect();
        assert_eq!(got, vec![want], "{self:?}");
    }

    /// 成功: 終了コード 0 で、標準出力が `stdout`、標準エラーは、空。
    fn assert_passed(&self, stdout: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (0, stdout, "")
        );
    }

    /// 例外: 終了コード `code` で、標準エラーが `stderr`、標準出力は、空。
    fn assert_failed(&self, code: i32, stderr: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (code, "", stderr)
        );
    }
}

/// 解析が返す IR の版。
fn ir_version() -> String {
    let analyzed = hozo_analyzer::ops().analyze(&vec![], &vec![], &vec![]);
    analyzed.unwrap().program.version
}

/// 解析のにせものが返す IR。版は、解析が返すもの。
fn analyzed_program() -> Program {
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
const DEFAULT_LIMITS: Limits = Limits {
    max_bindings: 5,
    max_nesting: 3,
};

fn setting(key: &str, level: Level) -> Setting {
    Setting {
        key: key.to_string(),
        level,
    }
}

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// 位置 `line`:`col` から、一文字の範囲。
fn at(line: i64, col: i64) -> Option<Range> {
    span((line, col), (line, col + 1))
}

fn span(start: (i64, i64), end: (i64, i64)) -> Option<Range> {
    Some(Range {
        start: Position {
            line: start.0,
            col: start.1,
        },
        end: Position {
            line: end.0,
            col: end.1,
        },
    })
}

fn diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    file: Option<&str>,
    range: Option<Range>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message: message.to_string(),
        file: file.map(ToString::to_string),
        range,
    }
}

fn error(code: &str, message: &str, file: Option<&str>, range: Option<Range>) -> Diagnostic {
    diagnostic(Severity::Error, code, message, file, range)
}

fn warning(code: &str, message: &str, file: Option<&str>, range: Option<Range>) -> Diagnostic {
    diagnostic(Severity::Warning, code, message, file, range)
}

/// 終わり方だけを見るための診断: ファイル `a.hozo` の 1:1 の、コード `code` の診断。
fn coded(severity: Severity, code: &str) -> Diagnostic {
    diagnostic(severity, code, "m", Some("a.hozo"), at(1, 1))
}

/// TOML として読めない設定（`hozo.config.Requirement.CONFIG_REQ3`: 診断を一つ返し、設定は、既定の値）。
const BROKEN_TOML: &str = "[hozo\n";

/// 語彙のファイルを一つ配る、プラグインのマニフェスト（`hozo.config.Manifest`: 鍵 `vocabulary`）。
const SUPPLYING: &str = "vocabulary = [\"spec/v.hozo\"]\n";

/// 語彙のファイルを一つ配り、トランスパイラ `go` を提供する、プラグインのマニフェスト（鍵 `vocabulary` と `[[transpiler]]`）。
const GO: &str =
    "vocabulary = [\"spec/v.hozo\"]\n\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";

/// 設定: プラグインを `plugins` で探し、語彙 `names` を読む。
fn reading(names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    format!(
        "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [{}]\n",
        names.join(", ")
    )
}

/// 設定の診断の行の、メッセージの前まで: ファイルは、作業ディレクトリの `hozo.toml` で、位置を持たない（`spec/config.hozo` の頭のコメント）。
const CONFIG_LINE: &str = "hozo.toml: error[CFG_REQ3]: ";

struct Cli;
