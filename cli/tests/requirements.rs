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

mod live;
use live::{unframed, Gate, Live};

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
        self.top.join(path).to_string_lossy().into_owned()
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
        format!("file://{}/{path}", self.root.to_string_lossy())
    }

    /// ルートを、作業ディレクトリにする `initialize`（`id` は 1）。
    fn initialize(&self) -> String {
        let root = format!("file://{}", self.root.to_string_lossy());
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

/// 本文 `body` のメッセージ。
fn framed(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// 通知 `method`（`params` は、JSON の字句）の本文。
fn notice(method: &str, params: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#)
}

/// 文書を開く通知の本文。
fn did_open(uri: &str, text: &str) -> String {
    let text = serde_json::to_string(text).unwrap();
    notice(
        "textDocument/didOpen",
        &format!(r#"{{"textDocument":{{"uri":"{uri}","text":{text}}}}}"#),
    )
}

/// 文書を変える通知の本文。
fn did_change(uri: &str, text: &str) -> String {
    let text = serde_json::to_string(text).unwrap();
    let params =
        format!(r#"{{"textDocument":{{"uri":"{uri}"}},"contentChanges":[{{"text":{text}}}]}}"#);
    notice("textDocument/didChange", &params)
}

/// 文書を閉じる通知の本文。
fn did_close(uri: &str) -> String {
    notice(
        "textDocument/didClose",
        &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#),
    )
}

/// 通知 `textDocument/publishDiagnostics` 一つの、URI と、診断（コード、始まりの行、始まりの文字）。
type Published = (String, Vec<(String, i64, i64)>);

/// 通知 `textDocument/publishDiagnostics` の本文。診断は、`(コード, 始まりの行, 始まりの文字)`。
fn publish(uri: &str, diagnostics: &[(&str, i64, i64)]) -> Published {
    let diagnostics = diagnostics
        .iter()
        .map(|(code, line, character)| (code.to_string(), *line, *character));
    (uri.to_string(), diagnostics.collect())
}

/// 書かれた本文のうち、通知 `textDocument/publishDiagnostics` を、`publish` の形にしたもの。
fn published(bodies: &[String]) -> Vec<Published> {
    let mut all = Vec::new();
    for body in bodies {
        let message: serde_json::Value = serde_json::from_str(body).unwrap();
        if message["method"] != "textDocument/publishDiagnostics" {
            continue;
        }
        assert_eq!(message["jsonrpc"], "2.0");
        let diagnostics = message["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|each| {
                let start = &each["range"]["start"];
                let code = each["code"].as_str().unwrap().to_string();
                (
                    code,
                    start["line"].as_i64().unwrap(),
                    start["character"].as_i64().unwrap(),
                )
            });
        all.push((
            message["params"]["uri"].as_str().unwrap().to_string(),
            diagnostics.collect(),
        ));
    }
    all
}

const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;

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

impl Requirements for Cli {
    fn cli_req11(&self, t: &mut Suite) {
        t.case(
            "設定のファイルがなければ、既定の sources に合うファイルを、中身と一緒に、解析に渡す",
            || {
                let p = Project::new();
                p.file("a.hozo", "namespace a {}\n")
                    .file("sub/deep/b.hozo", "namespace b {}\n")
                    .file("notes.txt", "x")
                    .file("sub/a.hozo.bak", "x");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![
                        source("a.hozo", "namespace a {}\n"),
                        source("sub/deep/b.hozo", "namespace b {}\n")
                    ]],
                    "{got:?}"
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "既定の sources は、隠しディレクトリを除かない",
            || {
                let p = Project::new();
                p.file(".hidden/c.hozo", "")
                    .file("a.hozo", "")
                    .file("sub/.git/d.hozo", "");
                p.build(vec![]).assert_parsed_paths(&[
                    ".hidden/c.hozo",
                    "a.hozo",
                    "sub/.git/d.hozo",
                ]);
            },
        );

        t.case(
            "設定の sources に合うファイルだけを、解析に渡す",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n")
                    .file("spec/a.hozo", "")
                    .file("spec/sub/b.hozo", "")
                    .file("spec/sub/deep/c.hozo", "")
                    .file("spec/readme.md", "")
                    .file("other/d.hozo", "")
                    .file("e.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[
                    "spec/a.hozo",
                    "spec/sub/b.hozo",
                    "spec/sub/deep/c.hozo",
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case("glob の * は、/ を越えない", || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"spec/*.hozo\", \"*/x-*.hozo\"]\n",
            )
            .file("spec/a.hozo", "")
            .file("spec/sub/b.hozo", "")
            .file("spec/sub/deep/c.hozo", "")
            .file("lib/x-1.hozo", "")
            .file("lib/more/x-2.hozo", "")
            .file("x-3.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&["lib/x-1.hozo", "spec/a.hozo"]);
        });

        t.case(
            "メタ文字のない決まったパスは、そのファイルに合う",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"spec/a.hozo\", \"spec/none.hozo\"]\n",
                )
                .file("spec/a.hozo", "")
                .file("spec/b.hozo", "");
                p.build(vec![]).assert_parsed_paths(&["spec/a.hozo"]);
            },
        );

        t.case("ファイルの並びは、glob の並びによらず、パスの辞書順で、二つの glob に合うファイルも一度だけ", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"z/*.hozo\", \"**/*.hozo\", \"a/*.hozo\", \"a/z.hozo\"]\n")
                .file("z/1.hozo", "")
                .file("b.hozo", "")
                .file("a/z.hozo", "")
                .file("a.hozo", "")
                .file("a-b.hozo", "")
                .file("B.hozo", "")
                .file("a/10.hozo", "")
                .file("a/9.hozo", "");
            // 文字ごとの順: `B` < `a`、`-` < `.` < `/`、`1` < `9`
            p.build(vec![]).assert_parsed_paths(&["B.hozo", "a-b.hozo", "a.hozo", "a/10.hozo", "a/9.hozo", "a/z.hozo", "b.hozo", "z/1.hozo"]);
        });

        t.case(
            "sources に合うのは、普通のファイルだけ: ディレクトリは、合わない",
            || {
                let p = Project::new();
                p.dir("d.hozo")
                    .file("d.hozo/inner.txt", "")
                    .dir("empty.hozo")
                    .file("a.hozo", "");
                p.build(vec![]).assert_parsed_paths(&["a.hozo"]);
            },
        );

        #[cfg(unix)]
        t.case("sources に合うのは、普通のファイルだけ: シンボリックリンクは、glob にも、決まったパスにも合わず、リンクのディレクトリの中には入らない", || {
            use std::os::unix::fs::symlink;
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"**/*.hozo\", \"link.hozo\", \"linked/in.hozo\"]\n")
                .file("real.hozo", "")
                .file("target/in.hozo", "")
                .file("../outside/out.hozo", "");
            symlink(p.root.join("real.hozo"), p.root.join("link.hozo")).unwrap();
            symlink(p.root.join("target"), p.root.join("linked")).unwrap();
            symlink(p.top.join("outside"), p.root.join("away")).unwrap();
            p.build(vec![]).assert_parsed_paths(&["real.hozo", "target/in.hozo"]);
        });

        t.case(
            "作業ディレクトリの外のファイルは、読まない",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"../outside/*.hozo\", \"../*.hozo\", \"*.hozo\"]\n",
                )
                .file("../outside/out.hozo", "")
                .file("../top.hozo", "")
                .file("in.hozo", "");
                p.build(vec![]).assert_parsed_paths(&["in.hozo"]);
            },
        );

        t.case(
            "設定のファイルは、作業ディレクトリの hozo.toml だけ: 親のディレクトリは、探さない",
            || {
                let p = Project::new();
                p.file("../hozo.toml", "[hozo]\nsources = [\"only/*.hozo\"]\n")
                    .file("a.hozo", "")
                    .file("only/b.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo", "only/b.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case("単位の out の下は、除かず、plugin_dirs の下は、除く", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\"]\nout = \"gen\"\n")
                .file("a.hozo", "")
                .file("gen/g.hozo", "")
                .manifest("plugins/p/hozo-plugin.toml", "[[transpiler]]\nname = \"rust\"\nlanguage = \"go\"\n")
                .file("plugins/p/spec/p.hozo", "")
                .file("plugins/top.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["a.hozo", "gen/g.hozo"]);
            got.assert_passed("0 errors, 0 warnings\n");
        });

        t.case(
            "plugin_dirs を書かなければ、何も除かない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"**/*.hozo\"]\n")
                    .file("a.hozo", "")
                    .file("plugins/p/spec/p.hozo", "");
                p.build(vec![])
                    .assert_parsed_paths(&["a.hozo", "plugins/p/spec/p.hozo"]);
            },
        );

        t.case(
            "除くのは、plugin_dirs のディレクトリの下だけ: 名前が、そのディレクトリの名前で始まるだけのものと、別の所の、同じ名前のディレクトリは、除かない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n")
                    .file("plugins/p/spec/p.hozo", "")
                    .file("plugins-more/q.hozo", "")
                    .file("plugins.hozo", "")
                    .file("sub/plugins/r.hozo", "");
                p.build(vec![]).assert_parsed_paths(&[
                    "plugins-more/q.hozo",
                    "plugins.hozo",
                    "sub/plugins/r.hozo",
                ]);
            },
        );

        t.case(
            "plugin_dirs が二つあれば、どちらの下も除く。深いディレクトリも、書いたとおりに除く",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nplugin_dirs = [\"plugins\", \"vendor/hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("plugins/p/spec/p.hozo", "")
                .file("vendor/hozo/q/spec/q.hozo", "")
                .file("vendor/other/r.hozo", "");
                p.build(vec![])
                    .assert_parsed_paths(&["a.hozo", "vendor/other/r.hozo"]);
            },
        );

        t.case(
            "vocabularies に書いたプラグインの語彙のファイルを、hozo:plugin/ のパスと、中身で、解析の、語彙の引数に渡す",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .file("a.hozo", "namespace a {}\n")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "namespace http {}\n");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![source("a.hozo", "namespace a {}\n")]],
                    "{got:?}"
                );
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "namespace http {}\n")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "単位の transpilers に書いたトランスパイラを提供するプラグインの語彙のファイルも、渡す",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\n")
                    .manifest("plugins/golang/hozo-plugin.toml", GO)
                    .file("plugins/golang/spec/v.hozo", "namespace go {}\n");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/golang/spec/v.hozo", "namespace go {}\n")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "リンターに渡す出力の単位: 使える単位ごとの、namespace、in に合うファイル、対応しないデコレータと、語彙のファイルのパス、設定が解釈するデコレータ",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\nin = [\"api/*.hozo\", \"./z.hozo\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\n")
                    .manifest("plugins/golang/hozo-plugin.toml", "vocabulary = [\"spec/v.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"go.seam\"]\ninterprets = [\"go.read\"]\nunsupported = [\"go.old\"]\n")
                    .file("plugins/golang/spec/v.hozo", "namespace go {}\n")
                    .file("a.hozo", "")
                    .file("api/b.hozo", "")
                    .file("api/deep/c.hozo", "")
                    .file("z.hozo", "");
                let got = p.build(vec![]);
                let target = |namespace: &str, files: &[&str]| Target {
                    namespace: namespace.to_string(),
                    files: files.iter().map(ToString::to_string).collect(),
                    unsupported: vec!["go.old".to_string()],
                };
                got.assert_emitting(&Emitting {
                    targets: vec![
                        target("a", &["api/b.hozo", "z.hozo"]),
                        target("b", &["a.hozo", "api/b.hozo", "api/deep/c.hozo", "z.hozo"]),
                    ],
                    shared: vec!["hozo:plugin/golang/spec/v.hozo".to_string()],
                    interpreted: vec!["go.read".to_string(), "go.seam".to_string()],
                });
                // 使わない単位（3 番目）の診断だけ。
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ5]: "], "1 error, 0 warnings");
            },
        );

        t.case(
            "単位がなければ、リンターに渡す出力の単位は、空",
            || {
                let p = Project::new();
                p.file("a.hozo", "");
                p.build(vec![]).assert_emitting(&Emitting {
                    targets: vec![],
                    shared: vec![],
                    interpreted: vec![],
                });
            },
        );

        t.case(
            "in の glob に合うファイルがない単位（CFG_REQ11）と、namespace も、その子孫も、IR にない単位（CFG_REQ4）は、hozo.toml の診断で、終わり方は、設定の誤り。リンターの診断と、合わせる",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\nin = [\"api/*.hozo\"]\n\n[[emit]]\nnamespace = \"lost\"\ntranspilers = [\"go\"]\nout = \"gen/lost\"\n")
                    .manifest("plugins/golang/hozo-plugin.toml", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n")
                    .file("a.hozo", "")
                    .file("api/deep/c.hozo", "");
                let linted = error("NS_REQ6", "リンターの誤り", Some("a.hozo"), at(1, 1));
                let got = p.build_linted(vec![], vec![linted]);
                got.assert_misconfigured(
                    &[
                        "a.hozo:1:1: error[NS_REQ6]: リンターの誤",
                        "hozo.toml: error[CFG_REQ11]: ",
                        "hozo.toml: error[CFG_REQ4]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                assert_eq!(got.linted[0].3.targets[0].files, Vec::<String>::new());
            },
        );

        t.case(
            "in の glob: 畳むと空になるものと、glob として読めないものは、どのファイルにも合わない。./ と、a/.. は、畳む。imports の、作業ディレクトリの外のファイルにも、合う",
            || {
                let p = Project::new();
                let config = |globs: &str| {
                    format!("[hozo]\nimports = [\"../shared/*.hozo\"]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [{globs}]\n")
                };
                p.manifest("plugins/golang/hozo-plugin.toml", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n")
                    .file("a.hozo", "")
                    .file("api/b.hozo", "")
                    .file("../shared/s.hozo", "");
                let files = |globs: &str| -> Vec<String> {
                    p.file("hozo.toml", &config(globs));
                    let got = p.build(vec![]);
                    got.linted[0].3.targets[0].files.clone()
                };
                assert_eq!(files("\"[\", \".\", \"a/..\""), Vec::<String>::new());
                assert_eq!(files("\"./api/../a.hozo\""), ["a.hozo"]);
                assert_eq!(files("\"../shared/*.hozo\", \"api/**\""), ["../shared/s.hozo", "api/b.hozo"]);
                assert_eq!(files("\"*\""), ["a.hozo"]);
            },
        );

        t.case(
            "環境変数 HOZO_PLUGIN_PATH のディレクトリでも、プラグインを探す: 区切りは、OS の、パスの並びの区切りで、空の要素は、数えない。同じ名前のプラグインは、先に書いたディレクトリのもの",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\", \"db\"]\n")
                    .file("a.hozo", "")
                    .manifest("../one/http/hozo-plugin.toml", SUPPLYING)
                    .file("../one/http/spec/v.hozo", "h")
                    .manifest("../two/db/hozo-plugin.toml", SUPPLYING)
                    .file("../two/db/spec/v.hozo", "d")
                    .manifest("../two/http/hozo-plugin.toml", SUPPLYING)
                    .file("../two/http/spec/v.hozo", "later");
                let joined = std::env::join_paths(["", &p.outside("one"), "", &p.outside("two")]);
                p.plugin_path(joined.unwrap().to_str().unwrap());
                let got = p.build(vec![]);
                got.assert_vocabulary(&[
                    ("hozo:plugin/db/spec/v.hozo", "d"),
                    ("hozo:plugin/http/spec/v.hozo", "h"),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "同じ名前のプラグインが、plugin_dirs と、環境変数のディレクトリにあれば、plugin_dirs のものを使う",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .file("a.hozo", "")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "inner")
                    .manifest("../env/http/hozo-plugin.toml", SUPPLYING)
                    .file("../env/http/spec/v.hozo", "outer");
                p.plugin_path(&p.outside("env"));
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "inner")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "環境変数のディレクトリの下の、読めないマニフェストの診断は、パスが、環境変数に書いたとおりの綴りで始まる",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\n")
                    .file("a.hozo", "")
                    .manifest("../env/bad/hozo-plugin.toml", "vocabulary = [\n");
                let dir = p.outside("env");
                p.plugin_path(&dir);
                let got = p.build(vec![]);
                let line = format!("{dir}/bad/hozo-plugin.toml: error[MAN_REQ3]: ");
                got.assert_misconfigured(&[&line], "1 error, 0 warnings");
            },
        );

        t.case(
            "環境変数の相対パスのディレクトリは、作業ディレクトリから辿る",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                    .file("a.hozo", "")
                    .manifest("../rel/http/hozo-plugin.toml", SUPPLYING)
                    .file("../rel/http/spec/v.hozo", "h");
                p.plugin_path("../rel");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "h")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "設定のファイルがなければ、環境変数のディレクトリでも、プラグインを探さない",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest("../env/bad/hozo-plugin.toml", "vocabulary = [\n");
                p.plugin_path(&p.outside("env"));
                p.build(vec![]).assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "入っているだけのプラグインの語彙のファイルは、渡さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "h")
                    .manifest("plugins/db/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/db/spec/v.hozo", "d");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "h")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "語彙を読まない設定でも、解析は、空の語彙の並びで呼ぶ",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "h");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "語彙のファイルの並びは、設定のツールが選んだ順（パスの辞書順）: vocabularies に書いた順ではない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web", "db"]))
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/z.hozo\", \"spec/a.hozo\"]\n",
                    )
                    .file("plugins/web/spec/z.hozo", "wz")
                    .file("plugins/web/spec/a.hozo", "wa")
                    .manifest("plugins/db/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/db/spec/v.hozo", "d");
                p.build(vec![]).assert_vocabulary(&[
                    ("hozo:plugin/db/spec/v.hozo", "d"),
                    ("hozo:plugin/web/spec/a.hozo", "wa"),
                    ("hozo:plugin/web/spec/z.hozo", "wz"),
                ]);
            },
        );

        t.case(
            "場所にない語彙のファイルは、渡さず、マニフェストのファイルの MAN_REQ3 にする。ほかの語彙のファイルと、仕様のファイルは、解析に渡し、終わり方は、設定の誤り",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web"]))
                    .file("a.hozo", "")
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/gone.hozo\", \"spec/here.hozo\"]\n",
                    )
                    .file("plugins/web/spec/here.hozo", "w");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_vocabulary(&[("hozo:plugin/web/spec/here.hozo", "w")]);
                got.assert_misconfigured(
                    &["plugins/web/hozo-plugin.toml: error[MAN_REQ3]: "],
                    "1 error, 0 warnings",
                );
            },
        );

        t.case(
            "場所にない語彙のファイルが、二つのプラグインにあれば、MAN_REQ3 は、ファイルごとに一つ",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web", "db"]))
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/a.hozo\", \"spec/b.hozo\"]\n",
                    )
                    .manifest("plugins/db/hozo-plugin.toml", SUPPLYING);
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(
                    &[
                        "plugins/db/hozo-plugin.toml: error[MAN_REQ3]: ",
                        "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                        "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                    ],
                    "3 errors, 0 warnings",
                );
            },
        );

        t.case(
            "読めなかった語彙のファイルの診断も、解析の診断と合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web"]))
                    .file("a.hozo", "")
                    .file("z.hozo", "")
                    .manifest("plugins/web/hozo-plugin.toml", SUPPLYING);
                let got = p.build(vec![
                    error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                    error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
                ]);
                got.assert_parsed_paths(&["a.hozo", "z.hozo"]);
                got.assert_misconfigured(
                    &[
                        "a.hozo:1:1: error[SYN_REQ3]: a の誤",
                        "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                        "z.hozo:1:1: error[SYN_REQ3]: z の誤",
                    ],
                    "3 errors, 0 warnings",
                );
            },
        );

        t.case(
            "plugin_dirs にも、環境変数にも書いていなければ、作業ディレクトリの plugins/ のプラグインは、入っていない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_parsed_paths(&["plugins/http/spec/v.hozo"]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ20]: "], "1 error, 0 warnings");
            },
        );

        t.case(
            "プラグインは、plugin_dirs のディレクトリの、直下のディレクトリ: もっと深い所のマニフェストは、プラグインにならない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .manifest("plugins/group/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/group/http/spec/v.hozo", "");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ20]: "], "1 error, 0 warnings");
            },
        );

        for written in [
            "./plugins",
            "plugins/",
            "sub/../plugins",
            "./sub/.././plugins//",
        ] {
            t.case(
                &format!("plugin_dirs の、同じ場所を指す書き方は、どれも、同じ: {written}。その下は、仕様のファイルから除き、プラグインは、入っている"),
                || {
                    let p = Project::new();
                    p.file(
                        "hozo.toml",
                        &format!("[hozo]\nplugin_dirs = [\"{written}\"]\nvocabularies = [\"http\"]\n"),
                    )
                    .file("a.hozo", "")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "v");
                    let got = p.build(vec![]);
                    got.assert_parsed_paths(&["a.hozo"]);
                    got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
                    got.assert_passed("0 errors, 0 warnings\n");
                },
            );
        }

        t.case(
            "頭が .. の plugin_dirs も、畳んだ綴りで比べる: imports の glob に合っても、その下は、仕様のファイルから除く",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nimports = [\"../ext/**/*.hozo\"]\nplugin_dirs = [\"./../ext/plugins/\"]\nvocabularies = [\"http\"]\n",
                )
                .file("a.hozo", "")
                .file("../ext/b.hozo", "")
                .manifest("../ext/plugins/http/hozo-plugin.toml", SUPPLYING)
                .file("../ext/plugins/http/spec/v.hozo", "v");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../ext/b.hozo", "a.hozo"]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "plugin_dirs の絶対パスは、hozo.toml の診断で、終わり方は、設定の誤り。その場所のプラグインは、入っていない",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest("../ext/http/hozo-plugin.toml", SUPPLYING)
                    .file("../ext/http/spec/v.hozo", "v");
                let config = format!(
                    "[hozo]\nplugin_dirs = [\"{}\"]\nvocabularies = [\"http\"]\n",
                    p.outside("ext")
                );
                assert!(config.contains("[\"/"), "{config}");
                p.file("hozo.toml", &config);
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ20]: ", "hozo.toml: error[CFG_REQ3]: "],
                    "2 errors, 0 warnings",
                );
            },
        );

        t.case(
            "マニフェストの vocabulary の、畳めるパスは、畳んだ場所を読み、畳んだパスで出す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n",
                )
                .manifest(
                    "plugins/http/hozo-plugin.toml",
                    "vocabulary = [\"missing/../spec/./v.hozo\"]\n",
                )
                .file("plugins/http/spec/v.hozo", "v");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "同じ名前のプラグインが、二つのディレクトリにあれば、plugin_dirs の順で、最初のもの",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nplugin_dirs = [\"near\", \"far\"]\nvocabularies = [\"http\"]\n",
                )
                .manifest("far/http/hozo-plugin.toml", SUPPLYING)
                .file("far/http/spec/v.hozo", "far")
                .manifest("near/http/hozo-plugin.toml", SUPPLYING)
                .file("near/http/spec/v.hozo", "near");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "near")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "plugin_dirs の、二つ目のディレクトリだけにあるプラグインも、入っている",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nplugin_dirs = [\"near\", \"far\"]\nvocabularies = [\"db\", \"http\"]\n",
                )
                .manifest("near/http/hozo-plugin.toml", SUPPLYING)
                .file("near/http/spec/v.hozo", "near http")
                .manifest("far/db/hozo-plugin.toml", SUPPLYING)
                .file("far/db/spec/v.hozo", "far db");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[
                    ("hozo:plugin/db/spec/v.hozo", "far db"),
                    ("hozo:plugin/http/spec/v.hozo", "near http"),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "語彙のパスが、プラグインのディレクトリの外を指すマニフェストは、MAN_REQ3 で、終わり方は、設定の誤り。外のファイルは、解析に渡さない。そのプラグインのトランスパイラは、入っていない（CFG_REQ7）",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/in.hozo\", \"../../../outside/v.hozo\"]\n\n[[transpiler]]\nname = \"web\"\nlanguage = \"go\"\n",
                    )
                    .file("plugins/web/spec/in.hozo", "in")
                    .file("../outside/v.hozo", "out");
                let config = "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"web\"]\nout = \"gen\"\n";
                p.file("hozo.toml", config);
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ7]: ",
                        "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                    ],
                    "2 errors, 0 warnings",
                );
            },
        );

        t.case(
            "単位と、オプションの誤りは、hozo.toml の診断で、終わり方は、設定の誤り。仕様のファイルは、解析に渡す",
            || {
                let p = Project::new();
                p.file("a.hozo", "").manifest(
                    "plugins/p/hozo-plugin.toml",
                    "[[transpiler]]\nname = \"rust\"\nlanguage = \"go\"\n",
                );
                let config = "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[options.idle]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\", \"nope\"]\nout = \"gen\"\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\"]\n";
                p.file("hozo.toml", config);
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ17]: ",
                        "hozo.toml: error[CFG_REQ5]: ",
                        "hozo.toml: error[CFG_REQ7]: ",
                    ],
                    "3 errors, 0 warnings",
                );
            },
        );

        t.case(
            "読めないマニフェストは、そのマニフェストのパス（plugin_dirs に書いたとおりのディレクトリから）の MAN_REQ3 で、終わり方は、設定の誤り",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&[]))
                    .file("a.hozo", "")
                    .manifest("plugins/bad/hozo-plugin.toml", "vocabulary = [\n");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_misconfigured(
                    &["plugins/bad/hozo-plugin.toml: error[MAN_REQ3]: "],
                    "1 error, 0 warnings",
                );
            },
        );

        t.case(
            "設定の診断、語彙を選ぶときの診断、解析の診断を合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = 5\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"none\"]\n",
                )
                .file("a.hozo", "")
                .file("z.hozo", "")
                .manifest("plugins/bad/hozo-plugin.toml", "vocabulary = [\n");
                let got = p.build(vec![
                    error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                    error(
                        "SYN_REQ3",
                        "語彙の誤り",
                        Some("hozo:plugin/http/spec/v.hozo"),
                        at(1, 1),
                    ),
                    error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
                ]);
                // ファイルの順: a.hozo、hozo.toml、plugins/bad/hozo-plugin.toml、z.hozo、語彙のファイル。
                // hozo.toml の中は、コードの、バイトごとの順: CFG_REQ20、CFG_REQ3
                got.assert_misconfigured(
                    &[
                        "a.hozo:1:1: error[SYN_REQ3]: a の誤",
                        "hozo.toml: error[CFG_REQ20]: ",
                        CONFIG_LINE,
                        "plugins/bad/hozo-plugin.toml: error[MAN_REQ3]: ",
                        "z.hozo:1:1: error[SYN_REQ3]: z の誤",
                        "hozo:plugin/http/spec/v.hozo:1:1: error[SYN_REQ3]: 語彙の誤",
                    ],
                    "6 errors, 0 warnings",
                );
            },
        );

        t.case(
            "設定のファイルがなければ、リンターに、解析が返した IR と、既定の上限と、空の設定を渡す",
            || {
                let p = Project::new();
                p.file("a.hozo", "");
                let got = p.build(vec![]);
                got.assert_linted(DEFAULT_LIMITS, &[]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "設定の max_bindings、max_nesting、[lint] を、リンターに渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nmax_bindings = 8\nmax_nesting = 2\n[lint]\nunused-val = \"error\"\nnaming = \"off\"\n",
                );
                let got = p.build(vec![]);
                got.assert_linted(
                    Limits {
                        max_bindings: 8,
                        max_nesting: 2,
                    },
                    &[setting("naming", Level::Off), setting("unused-val", Level::Error)],
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "リンターの診断も、解析の診断と合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file("a.hozo", "").file("z.hozo", "");
                let got = p.build_linted(
                    vec![
                        error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                        error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(5, 1)),
                    ],
                    vec![
                        warning("WIRE_REQ8", "z の規則", Some("z.hozo"), at(1, 1)),
                        error("NS_REQ6", "a の規則", Some("a.hozo"), at(2, 1)),
                    ],
                );
                got.assert_failed(
                    1,
                    "a.hozo:2:1: error[NS_REQ6]: a の規則\na.hozo:5:1: error[SYN_REQ3]: a の誤り\nz.hozo:1:1: error[SYN_REQ3]: z の誤り\nz.hozo:1:1: warning[WIRE_REQ8]: z の規則\n3 errors, 1 warning\n",
                );
            },
        );

        t.case(
            "リンターの診断だけでも、結果になる: warning は、成功。error は、例外 CheckFailed",
            || {
                let p = Project::new();
                p.file("a.hozo", "");
                let got = p.build_linted(
                    vec![],
                    vec![warning("WIRE_REQ8", "規則", Some("a.hozo"), at(1, 1))],
                );
                got.assert_passed("a.hozo:1:1: warning[WIRE_REQ8]: 規則\n0 errors, 1 warning\n");
                let got = p.build_linted(
                    vec![],
                    vec![error("NS_REQ6", "規則", Some("a.hozo"), at(1, 1))],
                );
                got.assert_failed(1, "a.hozo:1:1: error[NS_REQ6]: 規則\n1 error, 0 warnings\n");
            },
        );

        t.case(
            "解析に誤りがあっても、リンターを呼ぶ",
            || {
                let p = Project::new();
                p.file("a.hozo", "");
                let got = p.build(vec![error("SYN_REQ3", "誤り", Some("a.hozo"), at(1, 1))]);
                got.assert_linted(DEFAULT_LIMITS, &[]);
            },
        );

        t.case(
            "設定に誤りがあっても、返った設定の値で、リンターを呼ぶ",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nmax_bindings = -1\nmax_nesting = 2\n[lint]\nnaming = \"silent\"\nunused-val = \"off\"\n",
                );
                let got = p.build(vec![]);
                got.assert_linted(
                    Limits {
                        max_bindings: 5,
                        max_nesting: 2,
                    },
                    &[setting("unused-val", Level::Off)],
                );
                got.assert_misconfigured(&[CONFIG_LINE, CONFIG_LINE], "2 errors, 0 warnings");
            },
        );

        t.case(
            "合うファイルがなくても、解析を呼ぶ",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"spec/*.hozo\"]\n")
                    .file("a.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case("設定に誤りがあっても、返った設定（既定の sources）で、解析し、設定の診断と、解析の診断を合わせる", || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML).file("a.hozo", "").file("z/z.hozo", "");
            let got = p.build(vec![
                error("SYN_REQ3", "z の誤り", Some("z/z.hozo"), at(1, 1)),
                error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
            ]);
            got.assert_parsed_paths(&["a.hozo", "z/z.hozo"]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            // ファイルの順は、パスの辞書順: a.hozo、hozo.toml、z/z.hozo
            let lines: Vec<&str> = got.stderr.split('\n').collect();
            assert_eq!(lines.len(), 5, "{got:?}");
            assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: a の誤り", "{got:?}");
            assert!(lines[1].starts_with(CONFIG_LINE) && lines[1].len() > CONFIG_LINE.len(), "{got:?}");
            assert_eq!(lines[2], "z/z.hozo:1:1: error[SYN_REQ3]: z の誤り", "{got:?}");
            assert_eq!(lines[3], "3 errors, 0 warnings", "{got:?}");
            assert_eq!(lines[4], "", "{got:?}");
        });

        t.case(
            "順序: ファイルのない診断が先頭で、次に、ファイルの、パスの辞書順",
            || {
                let p = Project::new();
                let got = p.build(vec![
                    error("SYN_REQ3", "z", Some("z.hozo"), at(1, 1)),
                    error("SYN_REQ3", "b/a", Some("b/a.hozo"), at(1, 1)),
                    error("IO_REQ1", "ファイルのない診断", None, None),
                    error("SYN_REQ3", "b", Some("b.hozo"), at(9, 9)),
                    error("SYN_REQ3", "B", Some("B.hozo"), at(5, 5)),
                ]);
                got.assert_failed(
                    1,
                    "hozoc: error[IO_REQ1]: ファイルのない診断\n\
                 B.hozo:5:5: error[SYN_REQ3]: B\n\
                 b.hozo:9:9: error[SYN_REQ3]: b\n\
                 b/a.hozo:1:1: error[SYN_REQ3]: b/a\n\
                 z.hozo:1:1: error[SYN_REQ3]: z\n\
                 5 errors, 0 warnings\n",
                );
            },
        );

        t.case(
            "順序: 語彙のファイル（hozo: で始まる）は、ユーザーのファイルの後",
            || {
                let p = Project::new();
                let got = p.build(vec![
                    error("SYN_REQ3", "語彙 b", Some("hozo:b/b.hozo"), at(1, 1)),
                    error("SYN_REQ3", "語彙 a", Some("hozo:a/a.hozo"), at(1, 1)),
                    error("SYN_REQ3", "z", Some("z.hozo"), at(1, 1)),
                    error("SYN_REQ3", "a", Some("a.hozo"), at(1, 1)),
                ]);
                got.assert_failed(
                    1,
                    "a.hozo:1:1: error[SYN_REQ3]: a\n\
                 z.hozo:1:1: error[SYN_REQ3]: z\n\
                 hozo:a/a.hozo:1:1: error[SYN_REQ3]: 語彙 a\n\
                 hozo:b/b.hozo:1:1: error[SYN_REQ3]: 語彙 b\n\
                 4 errors, 0 warnings\n",
                );
            },
        );

        t.case(
            "順序: 同じファイルでは、位置のないものが先、次に、始まりの順（行、列は、数の順）",
            || {
                let p = Project::new();
                let got = p.build(vec![
                    error("SYN_REQ1", "十行め", Some("f.hozo"), at(10, 1)),
                    error("SYN_REQ1", "二行めの十列め", Some("f.hozo"), at(2, 10)),
                    error("SYN_REQ9", "二行めの七列め", Some("f.hozo"), at(2, 7)),
                    error("SYN_REQ9", "位置のない診断", Some("f.hozo"), None),
                    error("SYN_REQ1", "前のファイル", Some("e.hozo"), at(99, 99)),
                ]);
                got.assert_failed(
                    1,
                    "e.hozo:99:99: error[SYN_REQ1]: 前のファイル\n\
                 f.hozo: error[SYN_REQ9]: 位置のない診断\n\
                 f.hozo:2:7: error[SYN_REQ9]: 二行めの七列め\n\
                 f.hozo:2:10: error[SYN_REQ1]: 二行めの十列め\n\
                 f.hozo:10:1: error[SYN_REQ1]: 十行め\n\
                 5 errors, 0 warnings\n",
                );
            },
        );

        t.case("順序: 同じ始まりでは、コードの辞書順、次に、メッセージの辞書順。終わりと、重さは、順に関わらない", || {
            let p = Project::new();
            let got = p.build(vec![
                error("SYN_REQ2", "b", Some("f.hozo"), span((3, 1), (3, 2))),
                warning("SYN_REQ2", "a", Some("f.hozo"), span((3, 1), (3, 9))),
                error("SYN_REQ2", "Z", Some("f.hozo"), span((3, 1), (3, 5))),
                error("SYN_REQ10", "z", Some("f.hozo"), span((3, 1), (4, 1))),
                error("TYPE_REQ1", "a", Some("f.hozo"), span((3, 1), (3, 2))),
                warning("RES_REQ1", "y", Some("f.hozo"), span((3, 1), (3, 3))),
            ]);
            // コードは、文字ごとの順: `RES_REQ1` < `SYN_REQ10` < `SYN_REQ2` < `TYPE_REQ1`。メッセージも: `Z` < `a` < `b`
            got.assert_failed(
                1,
                "f.hozo:3:1: warning[RES_REQ1]: y\n\
                 f.hozo:3:1: error[SYN_REQ10]: z\n\
                 f.hozo:3:1: error[SYN_REQ2]: Z\n\
                 f.hozo:3:1: warning[SYN_REQ2]: a\n\
                 f.hozo:3:1: error[SYN_REQ2]: b\n\
                 f.hozo:3:1: error[TYPE_REQ1]: a\n\
                 4 errors, 2 warnings\n",
            );
        });

        t.case(
            "glob の最後の要素が ** なら、その下の、すべてのファイルに合う",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"spec/**\"]\n")
                    .file("spec/a.hozo", "")
                    .file("spec/x/b.txt", "")
                    .file("spec/x/y/c.hozo", "")
                    .file("spec/.d", "")
                    .file("other/e.hozo", "")
                    .file("spec.hozo", "");
                p.build(vec![]).assert_parsed_paths(&[
                    "spec/.d",
                    "spec/a.hozo",
                    "spec/x/b.txt",
                    "spec/x/y/c.hozo",
                ]);
            },
        );

        t.case(
            "glob は、照らす前に、./ と、余分な / と、a/.. を畳む",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"./spec//*.hozo\", \"x/../lib/./b.hozo\", \"./top.hozo\"]\n",
                )
                .file("spec/a.hozo", "")
                .file("lib/b.hozo", "")
                .file("lib/c.hozo", "")
                .file("top.hozo", "")
                .file("x/d.hozo", "");
                p.build(vec![])
                    .assert_parsed_paths(&["lib/b.hozo", "spec/a.hozo", "top.hozo"]);
            },
        );

        t.case(
            "glob が ** だけなら、作業ディレクトリの下の、すべてのファイルに合う",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"**\"]\n")
                    .file("a.txt", "")
                    .file("d/b", "");
                p.build(vec![])
                    .assert_parsed_paths(&["a.txt", "d/b", "hozo.toml"]);
            },
        );

        t.case(
            "名前が . で始まるディレクトリも、メタ文字に合う（*/x.hozo は .hidden/x.hozo に合う）",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"*/x.hozo\"]\n")
                    .file(".hidden/x.hozo", "")
                    .file("seen/x.hozo", "")
                    .file("x.hozo", "");
                p.build(vec![])
                    .assert_parsed_paths(&[".hidden/x.hozo", "seen/x.hozo"]);
            },
        );

        t.case(
            "名前が . で始まるファイルも、メタ文字に合う（*.hozo は .a.hozo に合う）",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"*.hozo\", \"spec/*\"]\n")
                    .file(".a.hozo", "")
                    .file("a.hozo", "")
                    .file(".hozo", "")
                    .file("spec/.b", "")
                    .file("spec/b", "");
                p.build(vec![])
                    .assert_parsed_paths(&[".a.hozo", ".hozo", "a.hozo", "spec/.b", "spec/b"]);
            },
        );

        t.case(
            "名前が . で始まるファイルも、メタ文字 ? と […] に合う",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"?b.hozo\", \"[.c]d.hozo\"]\n",
                )
                .file(".b.hozo", "")
                .file("xb.hozo", "")
                .file("b.hozo", "")
                .file(".d.hozo", "")
                .file("cd.hozo", "")
                .file("xd.hozo", "");
                p.build(vec![])
                    .assert_parsed_paths(&[".b.hozo", ".d.hozo", "cd.hozo", "xb.hozo"]);
            },
        );

        t.case("順序: 鍵がすべて同じで、重さだけが違う診断は、渡した順のまま", || {
            let e = || error("SYN_REQ3", "同じ", Some("f.hozo"), at(3, 1));
            let w = || warning("SYN_REQ3", "同じ", Some("f.hozo"), at(3, 1));
            Project::new().build(vec![e(), w()]).assert_failed(
                1,
                "f.hozo:3:1: error[SYN_REQ3]: 同じ\nf.hozo:3:1: warning[SYN_REQ3]: 同じ\n1 error, 1 warning\n",
            );
            Project::new().build(vec![w(), e()]).assert_failed(
                1,
                "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n1 error, 1 warning\n",
            );
            Project::new().build(vec![w(), e(), w(), e(), e()]).assert_failed(
                1,
                "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n\
                 f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n\
                 f.hozo:3:1: error[SYN_REQ3]: 同じ\n3 errors, 2 warnings\n",
            );
        });

        // text の行は、範囲の終わりを出さないので、終わりだけが違う二つは、行が同じになり、順が見えない。
        // 重さも違える: 終わりで並べる実装なら、どちらかの組で、順が入れ替わる。
        t.case("順序: 鍵がすべて同じで、範囲の終わり（と重さ）が違う診断は、渡した順のまま", || {
            let error_first = "f.hozo:3:1: error[SYN_REQ3]: 同じ\nf.hozo:3:1: warning[SYN_REQ3]: 同じ\n1 error, 1 warning\n";
            let warning_first = "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n1 error, 1 warning\n";
            let short = span((3, 1), (3, 2));
            let long = span((3, 1), (4, 9));
            let e = |r: &Option<Range>| error("SYN_REQ3", "同じ", Some("f.hozo"), r.clone());
            let w = |r: &Option<Range>| warning("SYN_REQ3", "同じ", Some("f.hozo"), r.clone());
            Project::new().build(vec![e(&short), w(&long)]).assert_failed(1, error_first);
            Project::new().build(vec![e(&long), w(&short)]).assert_failed(1, error_first);
            Project::new().build(vec![w(&short), e(&long)]).assert_failed(1, warning_first);
            Project::new().build(vec![w(&long), e(&short)]).assert_failed(1, warning_first);
        });

        t.case(
            "順序: 鍵がすべて同じなら、設定の診断が、解析の診断より先",
            || {
                let p = Project::new();
                p.file("hozo.toml", BROKEN_TOML);
                // 設定の診断のメッセージ（文面は、仕様が決めていない）を、一度走らせて、表示から取る
                let alone = p.build(vec![]);
                let line = alone.stderr.split('\n').next().unwrap().to_string();
                assert!(
                    line.starts_with(CONFIG_LINE) && line.len() > CONFIG_LINE.len(),
                    "{alone:?}"
                );
                let message = &line[CONFIG_LINE.len()..];
                // 解析が、鍵（ファイル、位置なし、コード、メッセージ）の同じ warning を返す
                let got = p.build(vec![warning("CFG_REQ3", message, Some("hozo.toml"), None)]);
                got.assert_failed(
                    2,
                    &format!(
                        "{line}\nhozo.toml: warning[CFG_REQ3]: {message}\n1 error, 1 warning\n"
                    ),
                );
            },
        );

        t.case(
            "imports に合うファイルを、sources に合うファイルと合わせて、中身と一緒に、解析に渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"shared/*.hozo\"]\n",
                )
                .file("a.hozo", "namespace a {}\n")
                .file("shared/types.hozo", "namespace a { model User {} }\n")
                .file("shared/notes.txt", "x")
                .file("other/b.hozo", "");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![
                        source("a.hozo", "namespace a {}\n"),
                        source("shared/types.hozo", "namespace a { model User {} }\n")
                    ]],
                    "{got:?}"
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "imports は、作業ディレクトリの外のファイルにも合う。パスは、../ で始まる相対パスで、並びは、パスの辞書順",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"*.hozo\"]\nimports = [\"../shared/*.hozo\", \"../top.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("../shared/types.hozo", "namespace t {}\n")
                .file("../shared/deep/no.hozo", "")
                .file("../top.hozo", "")
                .file("../other.hozo", "");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![
                        source("../shared/types.hozo", "namespace t {}\n"),
                        source("../top.hozo", ""),
                        source("a.hozo", "")
                    ]],
                    "{got:?}"
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "sources と imports の両方に合うファイルと、imports の二つの glob に合うファイルは、一度だけ渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"**/*.hozo\"]\nimports = [\"shared/*.hozo\", \"./shared/types.hozo\", \"../out/*.hozo\", \"../out/o.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("shared/types.hozo", "")
                .file("../out/o.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../out/o.hozo", "a.hozo", "shared/types.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "imports の glob も、* は / を越えず、最後の要素の ** は、その下のすべてに合う",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../one/*.hozo\", \"../all/**\"]\n",
                )
                .file("../one/a.hozo", "")
                .file("../one/sub/b.hozo", "")
                .file("../all/c.hozo", "")
                .file("../all/sub/deep/d.txt", "");
                p.build(vec![]).assert_parsed_paths(&[
                    "../all/c.hozo",
                    "../all/sub/deep/d.txt",
                    "../one/a.hozo",
                ]);
            },
        );

        t.case(
            "imports に合うファイルからも、plugin_dirs の下は、除く",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nplugin_dirs = [\"../vendor\", \"plugins\"]\nimports = [\"../*/*.hozo\", \"*/*.hozo\"]\n",
                )
                .file("../vendor/v.hozo", "")
                .file("../kept/k.hozo", "")
                .file("plugins/w.hozo", "")
                .file("spec/s.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../kept/k.hozo", "spec/s.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "どのファイルにも合わない imports の glob は、glob ごとに、設定のファイルの CFG_REQ24。ほかのファイルは、解析に渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"none/*.hozo\", \"shared/*.hozo\", \"../gone.hozo\", \"missing/*.hozo\", \"a.hozo/*.hozo\", \"shared/[.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("shared/types.hozo", "")
                .dir("none");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo", "shared/types.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                    ],
                    "5 errors, 0 warnings",
                );
                assert!(got.stderr.contains("none/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("../gone.hozo"), "{got:?}");
                // 歩く先のディレクトリがない glob、歩く先がファイルの glob、glob として読めない綴り。
                assert!(got.stderr.contains("missing/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("a.hozo/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("shared/[.hozo"), "{got:?}");
                assert_eq!(got.linted.len(), 1, "the linter must be called: {got:?}");
            },
        );

        t.case(
            "imports の、畳むと空になる glob は、どのファイルにも合わない。/ で始まる glob は、設定の診断（CFG_REQ3）で、照らさない",
            || {
                let p = Project::new();
                let absolute = p.root.join("a.hozo");
                p.file(
                    "hozo.toml",
                    &format!(
                        "[hozo]\nsources = []\nimports = [{:?}, \"././\", \"sub/..\"]\n",
                        absolute.to_str().unwrap()
                    ),
                )
                .file("a.hozo", "")
                .file("sub/b.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ3]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                // メッセージの glob は、畳む前の、書いたとおりのもの。
                assert!(got.stderr.contains("././"), "{got:?}");
                assert!(got.stderr.contains("sub/.."), "{got:?}");
            },
        );

        t.case(
            "imports に合うのは、普通のファイルだけ: ディレクトリは、合わない",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../shared/*\", \"../dir.hozo\"]\n",
                )
                .dir("../shared/sub.hozo")
                .dir("../dir.hozo")
                .file("../shared/t.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../shared/t.hozo"]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ24]: "], "1 error, 0 warnings");
            },
        );

        t.case(
            "imports を書かなければ、sources に合うファイルだけで、診断は、足さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = [\"a.hozo\"]\n")
                    .file("a.hozo", "")
                    .file("../shared/types.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "imports の glob の診断も、ほかの診断と合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"none.hozo\"]\n",
                )
                .file("a.hozo", "");
                let got = p.build(vec![error(
                    "SYN_REQ3",
                    "読めない",
                    Some("a.hozo"),
                    at(1, 1),
                )]);
                assert_eq!(got.code, 2, "{got:?}");
                let lines: Vec<&str> = got.stderr.lines().collect();
                assert_eq!(lines.len(), 3, "{got:?}");
                assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: 読めない", "{got:?}");
                assert!(
                    lines[1].starts_with("hozo.toml: error[CFG_REQ24]: "),
                    "{got:?}"
                );
                assert_eq!(lines[2], "2 errors, 0 warnings", "{got:?}");
            },
        );

        t.case(
            "imports の glob は、メタ文字の後ろに、要素が続いてもよい。途中の ** は、0 個以上のディレクトリに合う",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../pkgs/*/spec/*.hozo\", \"../deep/**/x.hozo\"]\n",
                )
                .file("../pkgs/a/spec/one.hozo", "")
                .file("../pkgs/b/spec/two.hozo", "")
                .file("../pkgs/b/spec/sub/no.hozo", "")
                .file("../pkgs/b/other/no.hozo", "")
                .file("../pkgs/no.hozo", "")
                .file("../deep/x.hozo", "")
                .file("../deep/m/n/x.hozo", "")
                .file("../deep/m/y.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[
                    "../deep/m/n/x.hozo",
                    "../deep/x.hozo",
                    "../pkgs/a/spec/one.hozo",
                    "../pkgs/b/spec/two.hozo",
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "imports の glob は、照らす前に、余分な / と、a/.. を畳む。パスは、畳んだ綴りから作る",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"x/../shared/*.hozo\", \"lib//t.hozo\", \"../out/./o.hozo\"]\n",
                )
                .file("shared/s.hozo", "")
                .file("lib/t.hozo", "")
                .file("../out/o.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../out/o.hozo", "lib/t.hozo", "shared/s.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "imports に合うのは、普通のファイルだけ: シンボリックリンクは、ファイルも、glob の途中のディレクトリも、合わない",
            || {
                use std::os::unix::fs::symlink;
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../linked/in.hozo\", \"../linked/*.hozo\", \"../real/*.hozo\", \"../real/alias.hozo\", \"../*/in.hozo\"]\n",
                )
                .file("../real/in.hozo", "");
                symlink(p.top.join("real"), p.top.join("linked")).unwrap();
                symlink(p.top.join("real/in.hozo"), p.top.join("real/alias.hozo")).unwrap();
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../real/in.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                assert!(got.stderr.contains("../linked/in.hozo"), "{got:?}");
                assert!(got.stderr.contains("../linked/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("../real/alias.hozo"), "{got:?}");
            },
        );
    }

    fn cli_req12(&self, t: &mut Suite) {
        use Severity::{Error, Warning};

        // 診断の並びと、終了コード
        let passed: &[(&str, Vec<Diagnostic>)] = &[
            ("診断がない", vec![]),
            ("warning だけ", vec![coded(Warning, "SYN_REQ3")]),
            (
                "コードが CFG_REQ で始まる warning だけ",
                vec![coded(Warning, "CFG_REQ3")],
            ),
            (
                "コードが MAN_REQ で始まる warning だけ",
                vec![coded(Warning, "MAN_REQ1"), coded(Warning, "MAN_REQ6")],
            ),
        ];
        let misconfigured: &[(&str, Vec<Diagnostic>)] = &[
            ("CFG_REQ3 の error", vec![coded(Error, "CFG_REQ3")]),
            ("MAN_REQ1 の error", vec![coded(Error, "MAN_REQ1")]),
            ("CFG_REQ10 の error", vec![coded(Error, "CFG_REQ10")]),
            ("CFG_REQ19 の error", vec![coded(Error, "CFG_REQ19")]),
            ("MAN_REQ6 の error", vec![coded(Error, "MAN_REQ6")]),
            (
                "ほかの error の後ろの CFG_REQ24 の error",
                vec![
                    coded(Error, "SYN_REQ3"),
                    coded(Warning, "RES_REQ1"),
                    coded(Error, "CFG_REQ24"),
                ],
            ),
            (
                "MAN_REQ2 の error と、ほかの error",
                vec![coded(Error, "MAN_REQ2"), coded(Error, "TYPE_REQ1")],
            ),
        ];
        let failed: &[(&str, Vec<Diagnostic>)] = &[
            ("SYN_REQ3 の error", vec![coded(Error, "SYN_REQ3")]),
            (
                "CFG_REQ3 の warning と、ほかの error",
                vec![coded(Warning, "CFG_REQ3"), coded(Error, "SYN_REQ3")],
            ),
            (
                "MAN_REQ1 の warning と、ほかの error",
                vec![coded(Warning, "MAN_REQ1"), coded(Error, "RES_REQ1")],
            ),
            (
                "コードが CFG_REQ で始まらない error（GOCFG_REQ3）",
                vec![coded(Error, "GOCFG_REQ3")],
            ),
            (
                "コードが MAN_REQ で始まらない error（HUMAN_REQ1）",
                vec![coded(Error, "HUMAN_REQ1")],
            ),
            (
                "コードが CFG_REQ で始まらない error（CFG-7）",
                vec![coded(Error, "CFG-7")],
            ),
        ];
        for (name, diagnostics) in passed {
            t.case(&format!("Checked（成功、0）: {name}"), || {
                let got = Project::new().build(diagnostics.clone());
                assert_eq!(got.code, 0, "{got:?}");
                assert_eq!(got.stderr, "", "{got:?}");
                assert_ne!(got.stdout, "", "{got:?}");
            });
        }
        for (name, diagnostics) in misconfigured {
            t.case(
                &format!("Misconfigured（例外 ConfigInvalid、2）: {name}"),
                || {
                    let got = Project::new().build(diagnostics.clone());
                    assert_eq!(got.code, 2, "{got:?}");
                    assert_eq!(got.stdout, "", "{got:?}");
                    assert_ne!(got.stderr, "", "{got:?}");
                },
            );
        }
        for (name, diagnostics) in failed {
            t.case(
                &format!("Failed（例外 CheckFailed、1）: {name}"),
                || {
                    let got = Project::new().build(diagnostics.clone());
                    assert_eq!(got.code, 1, "{got:?}");
                    assert_eq!(got.stdout, "", "{got:?}");
                    assert_ne!(got.stderr, "", "{got:?}");
                },
            );
        }

        const ABSENT: &str = "hozo.toml: error[CFG_REQ3]: ";
        for args in [
            &["build"][..],
            &["build", "--dry-run"],
            &["build", "nowhere"],
        ] {
            t.case(
                &format!("Unconfigured（例外 ConfigInvalid、2）: hozo.toml がなく、{args:?}"),
                || {
                    let p = Project::new();
                    let got = p.run_linted(args, vec![coded(Warning, "SYN_REQ3")], vec![]);
                    assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
                    assert!(got.stderr.contains(ABSENT), "{got:?}");
                    assert!(got.stderr.ends_with("1 error, 1 warning\n"), "{got:?}");
                },
            );
        }
        t.case(
            "hozo.toml がなくても、--no-emit なら、Checked",
            || {
                let got = Project::new().build(vec![]);
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "hozo.toml がなくても、error があれば、Failed で、CFG_REQ3 は、出ない",
            || {
                let got =
                    Project::new().run_linted(&["build"], vec![coded(Error, "SYN_REQ3")], vec![]);
                assert_eq!(got.code, 1, "{got:?}");
                assert!(!got.stderr.contains("CFG_REQ3"), "{got:?}");
            },
        );
        t.case(
            "hozo.toml があれば、単位がなくても、Emitted",
            || {
                let p = Project::new();
                p.file("hozo.toml", "");
                let got = p.run_linted(&["build"], vec![], vec![]);
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );

        t.case(
            "Misconfigured: 設定のファイルが、TOML として読めない",
            || {
                let p = Project::new();
                p.file("hozo.toml", BROKEN_TOML);
                let got = p.build(vec![]);
                assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            },
        );

        t.case(
            "Misconfigured: 設定の sources が、文字列の配列でない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nsources = \"*.hozo\"\n");
                let got = p.build(vec![coded(Warning, "SYN_REQ3")]);
                assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            },
        );
    }

    fn cli_req13(&self, t: &mut Suite) {
        t.case(
            "成功で、診断がなければ、標準出力に、件数の行だけ",
            || {
                let p = Project::new();
                p.file("a.hozo", "");
                p.build(vec![]).assert_passed("0 errors, 0 warnings\n");
            },
        );

        t.case(
            "成功なら、標準出力に、warning を一行ずつと、件数の行",
            || {
                let got = Project::new().build(vec![
                    warning("WIRE_REQ6", "束縛が多い", Some("spec/b.hozo"), at(12, 3)),
                    warning(
                        "DOC_REQ1",
                        "説明がない",
                        Some("spec/a.hozo"),
                        span((42, 5), (44, 1)),
                    ),
                ]);
                got.assert_passed(
                    "spec/a.hozo:42:5: warning[DOC_REQ1]: 説明がない\n\
                 spec/b.hozo:12:3: warning[WIRE_REQ6]: 束縛が多い\n\
                 0 errors, 2 warnings\n",
                );
            },
        );

        t.case("成功で、warning が一つ", || {
            let got = Project::new().build(vec![warning(
                "DOC_REQ1",
                "説明がない",
                Some("a.hozo"),
                at(1, 1),
            )]);
            got.assert_passed("a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n0 errors, 1 warning\n");
        });

        t.case("例外 CheckFailed なら、標準エラーに、warning も含めて、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("DISJ_REQ3", "disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ", Some("examples/orders.hozo"), span((42, 5), (42, 13))),
                warning("DOC_REQ1", "説明がない", Some("examples/orders.hozo"), at(7, 1)),
            ]);
            got.assert_failed(
                1,
                "examples/orders.hozo:7:1: warning[DOC_REQ1]: 説明がない\n\
                 examples/orders.hozo:42:5: error[DISJ_REQ3]: disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ\n\
                 1 error, 1 warning\n",
            );
        });

        t.case("例外 ConfigInvalid なら、標準エラーに、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("SYN_REQ3", "読めない", Some("a.hozo"), at(2, 4)),
                error("MAN_REQ1", "マニフェストが読めない", Some("plugins/x/hozo-plugin.toml"), None),
                warning("DOC_REQ1", "説明がない", Some("a.hozo"), at(1, 1)),
                error("CFG_REQ5", "2 番目の [[emit]]（namespace = \"server\"）に out がない", Some("hozo.toml"), None),
            ]);
            got.assert_failed(
                2,
                "a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n\
                 a.hozo:2:4: error[SYN_REQ3]: 読めない\n\
                 hozo.toml: error[CFG_REQ5]: 2 番目の [[emit]]（namespace = \"server\"）に out がない\n\
                 plugins/x/hozo-plugin.toml: error[MAN_REQ1]: マニフェストが読めない\n\
                 3 errors, 1 warning\n",
            );
        });

        t.case(
            "位置がなければ「ファイル: 」、ファイルもなければ「hozoc: 」で始まる",
            || {
                let got = Project::new().build(vec![
                    warning("DOC_REQ1", "位置がある", Some("a.hozo"), at(3, 14)),
                    warning("DOC_REQ2", "位置がない", Some("a.hozo"), None),
                    warning("IO_REQ1", "ファイルがない", None, None),
                ]);
                got.assert_passed(
                    "hozoc: warning[IO_REQ1]: ファイルがない\n\
                 a.hozo: warning[DOC_REQ2]: 位置がない\n\
                 a.hozo:3:14: warning[DOC_REQ1]: 位置がある\n\
                 0 errors, 3 warnings\n",
                );
            },
        );

        t.case(
            "設定の診断は、標準エラーに、「hozo.toml: error[CFG_REQ3]: メッセージ」の一行",
            || {
                let p = Project::new();
                p.file("hozo.toml", BROKEN_TOML);
                let got = p.build(vec![]);
                assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
                let lines: Vec<&str> = got.stderr.split('\n').collect();
                assert_eq!(lines.len(), 3, "{got:?}");
                assert!(
                    lines[0].starts_with(CONFIG_LINE) && lines[0].len() > CONFIG_LINE.len(),
                    "{got:?}"
                );
                assert_eq!(lines[1], "1 error, 0 warnings", "{got:?}");
                assert_eq!(lines[2], "", "{got:?}");
            },
        );
    }

    fn cli_req14(&self, t: &mut Suite) {
        const OWN: &str = "[hozo]\nsources = [\"a.hozo\"]\n";
        let own = |projects: &str| format!("{OWN}projects = {projects}\n");
        t.case(
            "projects を書かなければ、解析に、別のプロジェクトを渡さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", OWN)
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "")
                    .file("other/b.hozo", "");
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "直接の相手の hozo.toml を読み、その sources に合うファイルを、解析に渡す。パスは、作業ディレクトリからの相対パス",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nsources = [\"b.hozo\", \"sub/*.hozo\"]\n")
                    .file("other/b.hozo", "namespace b {}\n")
                    .file("other/sub/c.hozo", "")
                    .file("other/skip.hozo", "")
                    .file("b.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_projects(&[("other", true, &["other/b.hozo", "other/sub/c.hozo"])]);
                assert_eq!(got.projects[0][0].files[0].content, "namespace b {}\n");
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "相手の設定の projects も、その相手のディレクトリから、たどる。その先は、直接の相手でない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nprojects = [\"../third\"]\n")
                    .file("other/b.hozo", "")
                    .file("third/hozo.toml", "")
                    .file("third/c.hozo", "")
                    .file("other/third/no.hozo", "");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("other", true, &["other/b.hozo", "other/third/no.hozo"]),
                    ("third", false, &["third/c.hozo"]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "作業ディレクトリの外の相手も、読む。ディレクトリと、ファイルのパスは、../ で始まる",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"../out\"]"))
                    .file("a.hozo", "")
                    .file(
                        "../out/hozo.toml",
                        "[hozo]\nprojects = [\"inner\", \"../root/in\"]\n",
                    )
                    .file("../out/x.hozo", "")
                    .file("../out/inner/hozo.toml", "[hozo]\nsources = [\"y.hozo\"]\n")
                    .file("../out/inner/y.hozo", "")
                    .file("in/hozo.toml", "[hozo]\nsources = [\"z.hozo\"]\n")
                    .file("in/z.hozo", "");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("../out", true, &["../out/inner/y.hozo", "../out/x.hozo"]),
                    ("../out/inner", false, &["../out/inner/y.hozo"]),
                    ("in", false, &["in/z.hozo"]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "相手の仕様のファイルは、相手の imports に合うファイルを足し、相手の plugin_dirs の下を除く",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nimports = [\"../shared/*.hozo\", \"b.hozo\"]\nplugin_dirs = [\"plugins\"]\n",
                    )
                    .file("other/b.hozo", "")
                    .file("other/plugins/p/v.hozo", "")
                    .file("shared/s.hozo", "")
                    .file("plugins/q/w.hozo", "");
                let got = p.build(vec![]);
                got.assert_projects(&[("other", true, &["other/b.hozo", "shared/s.hozo"])]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "並びは、直接の相手が、設定に書いた順で、その後ろは、読む側に近い順。同じ近さなら、たどった順",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"b\", \"a\"]"))
                    .file("a.hozo", "")
                    .file("b/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../t\"]\n")
                    .file("a/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../u\", \"../b\"]\n")
                    .file("t/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../v\"]\n")
                    .file("u/hozo.toml", "[hozo]\nsources = []\n")
                    .file("v/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("b", true, &[]),
                    ("a", true, &[]),
                    ("t", false, &[]),
                    ("u", false, &[]),
                    ("v", false, &[]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "同じディレクトリは、綴りが違っても、二つの道で届いても、一度だけ読む",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    &own("[\"other\", \"./other\", \"other/\", \"more/../other\", \"../root/other\", \"more\"]"),
                )
                .file("a.hozo", "")
                .file("other/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\"]\n")
                .file("more/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\", \"../other\"]\n")
                .file("third/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("other", true, &[]),
                    ("more", true, &[]),
                    ("third", false, &[]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "同じディレクトリを、二度書いても、診断は、一つ",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    &own("[\"gone\", \"./gone\", \".\", \"gone/..\"]"),
                )
                .file("a.hozo", "");
                let got = p.build(vec![]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ22]: ",
                        "hozo.toml: error[CFG_REQ23]: ",
                    ],
                    "2 errors, 0 warnings",
                );
            },
        );
        t.case(
            "hozo.toml のない相手は、CFG_REQ22 一つで、解析に渡さない。解析と、リンターは、呼ぶ",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"gone\", \"other\"]"))
                    .file("a.hozo", "")
                    .file("gone/b.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_projects(&[("other", true, &[])]);
                got.assert_linted(DEFAULT_LIMITS, &[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
                assert!(got.stderr.contains("gone"), "{got:?}");
            },
        );
        t.case(
            "/ で始まる projects は、どのディレクトリも指さない: CFG_REQ22 一つ",
            || {
                let p = Project::new();
                let outside = p.top.join("abs").display().to_string();
                let inside = outside.trim_start_matches('/');
                p.file("hozo.toml", &own(&format!("[\"{outside}\"]")))
                    .file("a.hozo", "")
                    .file("../abs/hozo.toml", "[hozo]\nsources = []\n")
                    .file(&format!("{inside}/hozo.toml"), "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
            },
        );
        t.case(
            "相手の hozo.toml は、普通のファイルだけ: ディレクトリと、シンボリックリンクは、ないものとする",
            || {
                use std::os::unix::fs::symlink;
                let p = Project::new();
                p.file("hozo.toml", &own("[\"asdir\", \"linked\"]"))
                    .file("a.hozo", "")
                    .dir("asdir/hozo.toml")
                    .dir("linked")
                    .file("real.toml", "[hozo]\nsources = []\n");
                symlink(p.root.join("real.toml"), p.root.join("linked/hozo.toml")).unwrap();
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
        t.case(
            "設定に誤りのある相手と、imports の glob が、どのファイルにも合わない相手は、CFG_REQ22 一つずつ。相手の診断は、出さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"broken\", \"barren\", \"fine\"]"))
                    .file("a.hozo", "")
                    .file("broken/hozo.toml", BROKEN_TOML)
                    .file("barren/hozo.toml", "[hozo]\nsources = []\nimports = [\"none.hozo\"]\n")
                    .file("fine/hozo.toml", "[hozo]\nsources = []\nimports = [\"../a.hozo\"]\n");
                let got = p.build(vec![]);
                got.assert_projects(&[("fine", true, &["a.hozo"])]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
        t.case(
            "相手の先のプロジェクトを読めなければ、直接の相手が、CFG_REQ22 一つ。どちらも、解析に渡さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\"]\n")
                    .file("third/hozo.toml", "[hozo]\nsources = []\nprojects = [\"nowhere\"]\n");
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
                assert!(got.stderr.contains("third/nowhere"), "{got:?}");
            },
        );
        for (name, written) in [
            ("自分のディレクトリ", "[\".\"]"),
            ("空の文字列", "[\"\"]"),
            ("作業ディレクトリの外から、戻る綴り", "[\"../root\"]"),
            ("下のディレクトリから、戻る綴り", "[\"other/..\"]"),
        ] {
            t.case(
                &format!("自分を読む設定は、CFG_REQ23 一つ: {name}"),
                || {
                    let p = Project::new();
                    p.file("hozo.toml", &own(written))
                        .file("a.hozo", "")
                        .dir("other");
                    let got = p.build(vec![]);
                    got.assert_parsed_paths(&["a.hozo"]);
                    got.assert_projects(&[]);
                    got.assert_misconfigured(
                        &["hozo.toml: error[CFG_REQ23]: "],
                        "1 error, 0 warnings",
                    );
                },
            );
        }
        t.case(
            "相手を、たどると、読む側に戻る設定は、CFG_REQ23 一つ。輪があっても、終わる",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\", \"fine\"]"))
                    .file("a.hozo", "")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                    )
                    .file(
                        "third/hozo.toml",
                        "[hozo]\nsources = []\nprojects = [\"..\", \"../other\"]\n",
                    )
                    .file("fine/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[("fine", true, &[])]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ23]: "], "1 error, 0 warnings");
                assert!(got.stderr.contains("other"), "{got:?}");
                assert!(got.stderr.contains("third"), "{got:?}");
            },
        );
        t.case(
            "読む側を通らない輪の上の相手は、CFG_REQ22",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                    )
                    .file(
                        "third/hozo.toml",
                        "[hozo]\nsources = []\nprojects = [\"../other\"]\n",
                    );
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
            },
        );
        t.case(
            "解析が、読めないと返したプロジェクトか、そこに届く、直接の相手は、CFG_REQ22 一つ",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\", \"more\"]"))
                    .file("a.hozo", "")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                    )
                    .file("more/hozo.toml", "[hozo]\nsources = []\n")
                    .file("third/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build_unreadable(&["third"]);
                got.assert_projects(&[
                    ("other", true, &[]),
                    ("more", true, &[]),
                    ("third", false, &[]),
                ]);
                got.assert_linted(DEFAULT_LIMITS, &[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
                assert!(got.stderr.contains("other"), "{got:?}");
                assert!(got.stderr.contains("third"), "{got:?}");
                let got = p.build_unreadable(&["more", "other"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ22]: ",
                        "hozo.toml: error[CFG_REQ22]: ",
                    ],
                    "2 errors, 0 warnings",
                );
            },
        );
        t.case(
            "読めない相手に、解析が、読めないと返したプロジェクトが届いても、その相手の診断は、一つ",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"early\", \"late\"]"))
                    .file("a.hozo", "")
                    .file("early/hozo.toml", "[hozo]\nsources = []\nprojects = [\"gone\", \"../third\"]\n")
                    .file("late/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\"]\n")
                    .file("third/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build_unreadable(&["third"]);
                got.assert_projects(&[("late", true, &[]), ("third", false, &[])]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
                assert!(got.stderr.contains("early/gone"), "{got:?}");
                assert!(got.stderr.contains("late"), "{got:?}");
            },
        );
        t.case(
            "ディレクトリのシンボリックリンクは、たどらない: リンクの先に `hozo.toml` があっても、CFG_REQ22",
            || {
                use std::os::unix::fs::symlink;
                let p = Project::new();
                p.file("hozo.toml", &own("[\"linked\", \"linked/inner\"]"))
                    .file("a.hozo", "")
                    .file("real/hozo.toml", "[hozo]\nsources = []\n")
                    .file("real/inner/hozo.toml", "[hozo]\nsources = []\n");
                symlink(p.root.join("real"), p.root.join("linked")).unwrap();
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
        t.case(
            "相手の設定のうち、語彙と、リンターの設定は、使わない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &format!("{}max_bindings = 7\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"v\"]\n[lint]\nnaming = \"off\"\n", own("[\"other\"]")))
                    .file("a.hozo", "")
                    .manifest("plugins/v/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/v/spec/v.hozo", "own")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nsources = []\nmax_bindings = 1\nmax_nesting = 1\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"w\", \"nowhere\"]\n[lint]\nunused-val = \"error\"\n",
                    )
                    .manifest("other/plugins/w/hozo-plugin.toml", SUPPLYING)
                    .file("other/plugins/w/spec/v.hozo", "other");
                let got = p.build(vec![]);
                got.assert_projects(&[("other", true, &[])]);
                got.assert_vocabulary(&[("hozo:plugin/v/spec/v.hozo", "own")]);
                got.assert_linted(
                    Limits {
                        max_bindings: 7,
                        max_nesting: 3,
                    },
                    &[setting("naming", Level::Off)],
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
        t.case(
            "別のプロジェクトの診断も、ほかの診断と合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"gone\", \".\"]"))
                    .file("a.hozo", "");
                let got = p.build(vec![error(
                    "SYN_REQ3",
                    "読めない",
                    Some("a.hozo"),
                    at(1, 1),
                )]);
                assert_eq!(got.code, 2, "{got:?}");
                let lines: Vec<&str> = got.stderr.lines().collect();
                assert_eq!(lines.len(), 4, "{got:?}");
                assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: 読めない", "{got:?}");
                assert!(
                    lines[1].starts_with("hozo.toml: error[CFG_REQ22]: "),
                    "{got:?}"
                );
                assert!(
                    lines[2].starts_with("hozo.toml: error[CFG_REQ23]: "),
                    "{got:?}"
                );
                assert_eq!(lines[3], "3 errors, 0 warnings", "{got:?}");
            },
        );
    }

    fn cli_req17(&self, t: &mut Suite) {
        use Severity::{Error, Warning};
        const VOCABULARY: &str = "hozo:plugin/golang/spec/v.hozo";

        /// 送った `emit` の、出力ごとの、トランスパイラ、名前空間、置き場、対象のファイル。
        fn outputs(order: &Order) -> Vec<(Vec<String>, &str, &str, Vec<&str>)> {
            let outputs = order.request.outputs.iter();
            outputs
                .map(|output| {
                    let view = &output.view;
                    let files = view.files.iter().map(String::as_str).collect();
                    (
                        output.transpilers.clone(),
                        view.viewer.as_str(),
                        view.config.dir.as_str(),
                        files,
                    )
                })
                .collect()
        }
        /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、もう一度走らせる。
        fn rerun(p: &Project, files: &[&[(&str, &str)]]) -> Outcome {
            let first = p.build_whole();
            let order = &first.asked[0].2[0];
            p.asked.borrow_mut().answers = vec![answered(order, files)];
            p.build_whole()
        }

        t.case("契約の名前空間は、出力にしない", || {
            let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
            p.manifest(
                "plugins/golang/hozo-plugin.toml",
                &format!("contracts = [\"b\"]\n{GO}"),
            );
            let got = p.build_whole();
            assert_eq!(got.asked.len(), 1, "{got:?}");
            let (_, spec, orders, _) = &got.asked[0];
            let names: Vec<&str> = spec.namespaces.0.keys().map(String::as_str).collect();
            assert_eq!(names, ["a"]);
            let viewers: Vec<&str> = outputs(&orders[0]).iter().map(|one| one.1).collect();
            assert_eq!(viewers, ["a"]);
        });
        t.case(
            "error がなければ、一度、頼む。渡すもの",
            || {
                let got = emitting(&[("b", "gen/b"), ("a", "gen/a")]).build_whole();
                got.assert_passed("0 errors, 0 warnings\n");
                assert_eq!(got.asked.len(), 1, "{got:?}");
                let (plugins, spec, orders, files) = &got.asked[0];
                let golang = Plugin {
                    name: "golang".to_string(),
                    manifest: "plugins/golang/hozo-plugin.toml".to_string(),
                    wasm: "plugins/golang/plugin.wasm".to_string(),
                    namespaces: vec![],
                };
                assert_eq!(plugins, &vec![golang.clone()]);
                assert_eq!(spec.version, ir_version());
                let names: Vec<&str> = spec
                    .program
                    .namespaces
                    .iter()
                    .map(|n| n.name.as_str())
                    .collect();
                assert_eq!(names, ["", "a", "b", "go"]);
                let dirs = |name: &str| -> Vec<(i64, &str)> {
                    let configs = spec.namespaces.0[name].iter();
                    configs
                        .map(|config| (config.index, config.dir.as_str()))
                        .collect()
                };
                assert_eq!(spec.namespaces.0.len(), 2);
                assert_eq!(
                    (dirs("a"), dirs("b")),
                    (vec![(2, "gen/a")], vec![(1, "gen/b")])
                );
                assert_eq!(files, &["a.hozo", "b.hozo", VOCABULARY]);
                assert_eq!(orders.len(), 1);
                assert_eq!(orders[0].plugin, golang);
                assert_eq!(orders[0].request.protocol, ir_version());
                assert_eq!(&orders[0].request.spec, spec);
                let read = vec!["a.hozo", "b.hozo", VOCABULARY];
                let go = vec!["go".to_string()];
                assert_eq!(
                    outputs(&orders[0]),
                    [
                        (go.clone(), "b", "gen/b", read.clone()),
                        (go, "a", "gen/a", read)
                    ]
                );
            },
        );
        t.case("出力は、単位の順に、名前空間を、IR の順に。対象のファイルは、in に合うものと、語彙のファイル", || {
            let p = emitting(&[]);
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\nin = [\"b.hozo\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\n")
                .file("a.hozo", "namespace a.x {\n  /** m */\n  export model M { x: string; }\n}\nnamespace a {\n  /** m */\n  export model M { x: string; }\n}\n");
            let got = p.build_whole();
            got.assert_passed("0 errors, 0 warnings\n");
            let go = vec!["go".to_string()];
            let read = vec!["a.hozo", "b.hozo", VOCABULARY];
            assert_eq!(
                outputs(&got.asked[0].2[0]),
                [
                    (go.clone(), "b", "gen/b", vec!["b.hozo", VOCABULARY]),
                    (go.clone(), "a", "gen/a", read.clone()),
                    (go, "a.x", "gen/a/x", read),
                ]
            );
        });
        t.case("error があれば、頼まない", || {
            let asked = |parsed: Vec<Diagnostic>| {
                let got = emitting(&[("a", "gen/a")]).build(parsed);
                (got.code, got.asked.len())
            };
            assert_eq!(asked(vec![coded(Warning, "SYN_REQ3")]), (0, 1));
            assert_eq!(asked(vec![coded(Error, "SYN_REQ3")]), (1, 0));
            let p = emitting(&[("a", "gen/a")]);
            p.file(
                "hozo.toml",
                "[hozo]\nplugin_dirs = [\"plugins\"]\nunknown = 1\n",
            );
            let got = p.build(vec![]);
            assert_eq!((got.code, got.asked.len()), (2, 0), "{got:?}");
        });
        t.case(
            "プラグインの診断は、設定と仕様の診断と合わせて、並べる",
            || {
                let p = emitting(&[("a", "gen/a")]);
                p.asked.borrow_mut().diagnostics = vec![
                    warning("PLG_REQ4", "go: 後", Some("b.hozo"), at(1, 1)),
                    warning("GO_REQ1", "前", Some("a.hozo"), at(1, 1)),
                ];
                let got = p.build(vec![warning("DOC_REQ1", "中", Some("a.hozo"), at(2, 1))]);
                got.assert_passed(
                    "a.hozo:1:1: warning[GO_REQ1]: 前\n\
                 a.hozo:2:1: warning[DOC_REQ1]: 中\n\
                 b.hozo:1:1: warning[PLG_REQ4]: go: 後\n\
                 0 errors, 3 warnings\n",
                );
                p.asked.borrow_mut().diagnostics =
                    vec![error("GO_REQ1", "誤り", Some("a.hozo"), at(1, 1))];
                let got = p.build(vec![]);
                assert_eq!(
                    (got.code, got.stderr.as_str()),
                    (1, "a.hozo:1:1: error[GO_REQ1]: 誤り\n1 error, 0 warnings\n"),
                    "{got:?}"
                );
            },
        );
        t.case(
            "置き場の下のファイルは、通る。--no-emit は、書かない",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                let got = rerun(&p, &[&[("gen/a/x.go", "1")], &[("gen/b/x.go", "2")]]);
                got.assert_passed("0 errors, 0 warnings\n");
                assert!(!p.root.join("gen").exists());
            },
        );
        t.case("二つのトランスパイラが、同じ path のファイルを返せば、warning の診断 CFG_REQ1 を出して、後のものを書く", || {
            let p = emitting(&[]);
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\", \"go-more\"]\nout = \"gen/a\"\n")
                .manifest("plugins/golang/hozo-plugin.toml", &format!("{GO}\n[[transpiler]]\nname = \"go-more\"\nlanguage = \"go\"\nrequires = [\"go\"]\n"));
            let first = p.build_whole();
            first.assert_passed("0 errors, 0 warnings\n");
            let mut answer = answered(&first.asked[0].2[0], &[&[("gen/a/x.go", "1")]]);
            let mut twice = answer.response.outputs[0].results[0].clone();
            twice.files[0].content = "2".to_string();
            answer.response.outputs[0].results.push(twice);
            p.asked.borrow_mut().answers = vec![answer];
            let warned = "gen/a/x.go: warning[CFG_REQ1]: gen/a/x.go に二つ以上の出どころが書こうとした: トランスパイラ go（1 番目の [[emit]] の名前空間 a）、トランスパイラ go-more（1 番目の [[emit]] の名前空間 a）\n0 errors, 1 warning\n";
            p.build_whole().assert_passed(warned);
            p.emit_whole().assert_passed(&format!("{warned}written: gen/a/x.go\n"));
            assert_eq!(fs::read_to_string(p.root.join("gen/a/x.go")).unwrap(), "2");
        });
        t.case("例外は、そのまま投げる: 終了コード 70 で、標準エラーに、プラグインと理由", || {
            let p = emitting(&[("a", "gen/a")]);
            *p.crashed.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            let got = p.build_whole();
            let want = "hozoc: hozo.plugin_host.Crashed: golang: 止まった\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
            let p = emitting(&[("a", "gen/a")]);
            let q = emitting(&[("a", "gen/a")]);
            *q.malformed.borrow_mut() = Some(MalformedOutput {
                plugin: "golang".to_string(),
                reason: "JSON でない".to_string(),
            });
            let got = q.build_whole();
            let want = "hozoc: hozo.plugin_host.MalformedOutput: golang: JSON でない\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
            let got = rerun(&p, &[&[("gen/b/x.go", "1")]]);
            let want = "hozoc: hozo.transpile.MalformedOutput: golang: PLG_REQ1: files の path \"gen/b/x.go\" が、1 番目の [[emit]] の名前空間 a の出力先 gen/a の下にない\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
        });
    }

    fn cli_req19(&self, t: &mut Suite) {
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

    fn cli_req20(&self, t: &mut Suite) {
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

    fn cli_req21(&self, t: &mut Suite) {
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

    fn cli_req22(&self, t: &mut Suite) {
        const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
        const TEST: &str = "gen/a/a_test.go";
        const MAP: &str = "gen/a/hozo-tests.go.json";
        const TESTS: &str =
            r#"{"tests":[{"name":"T","file":"gen/a/a_test.go","lines":{"start":3,"end":5}}]}"#;
        const COUNT: &str = "0 errors, 0 warnings\n";
        /// 名前空間 `a` の出力に、トランスパイラ `go` が、テストのファイルと、テスト `T`（3〜5 行目）の対応表を返すプロジェクト。
        /// プラグイン `golang` は、カバレッジを読める。カバレッジのファイルは、`cover.out`。
        fn tested() -> Project {
            let p = emitting(&[("a", "gen/a")]);
            p.manifest(
                "plugins/golang/hozo-plugin.toml",
                &format!("{GO}\n[coverage]\nenabled = true\n"),
            )
            .file("cover.out", "mode: set\n");
            let first = p.build_whole();
            let order = &first.asked[0].2[0];
            p.asked.borrow_mut().answers =
                vec![answered(order, &[&[(TEST, "package a\n"), (MAP, TESTS)]])];
            p
        }
        /// プラグイン `golang` が、`query` に、`TEST` の `lines` を実行済みと答える。
        fn replied(query: &Query, lines: &[(i64, i64)]) -> Covered {
            let lines = lines.iter().map(|&(start, end)| LineRange { start, end });
            Covered {
                answers: vec![Reply {
                    query: query.clone(),
                    response: CoverageResponse {
                        recognized: true,
                        files: vec![CoveredFile {
                            path: TEST.to_string(),
                            lines: lines.collect(),
                        }],
                    },
                }],
                diagnostics: vec![],
            }
        }
        /// 一度走らせて、送った `coverage` を取り、その応答を `lines` にして、もう一度走らせる。
        fn analyzed(p: &Project, lines: &[(i64, i64)]) -> Outcome {
            let first = p.run_whole(&ANALYZE);
            *p.covered.borrow_mut() = replied(&first.queried[0][0], lines);
            p.run_whole(&ANALYZE)
        }

        t.case(
            "置き場が同じで、テストの行が実行済みなら、成功。ファイルは、書かない",
            || {
                let p = tested();
                p.emit_whole();
                fs::remove_file(p.root.join("gen/a/.hozoc-outputs.json")).unwrap();
                let got = analyzed(&p, &[(5, 9)]);
                got.assert_passed(&format!("{COUNT}ran: go: T\n"));
                assert!(!p.root.join("gen/a/.hozoc-outputs.json").exists());
            },
        );
        t.case("プラグインに渡すもの", || {
            let p = tested();
            p.emit_whole();
            let got = p.run_whole(&ANALYZE);
            assert_eq!(got.queried.len(), 1, "{got:?}");
            let [query] = &got.queried[0][..] else {
                panic!("{got:?}")
            };
            assert_eq!(query.plugin, got.asked[0].0[0]);
            let request = &query.request;
            assert_eq!(request.protocol, ir_version());
            let cover = p.root.join("cover.out").to_string_lossy().into_owned();
            assert_eq!(
                (
                    request.coverage.path.as_str(),
                    request.coverage.content.as_str()
                ),
                (cover.as_str(), "mode: set\n")
            );
            assert_eq!(request.files, [TEST]);
            let dirs: Vec<&str> = request.outputs.iter().map(|o| o.dir.as_str()).collect();
            assert_eq!(dirs, ["gen/a"]);
        });
        t.case(
            "カバレッジのファイルは、絶対パスでも渡せる",
            || {
                let p = tested();
                p.emit_whole();
                p.file("../far/cover.out", "far\n");
                let far = p.outside("far/cover.out");
                let got = p.run_whole(&["coverage-analyze", "--coverage", &far]);
                let coverage = &got.queried[0][0].request.coverage;
                assert_eq!(
                    (coverage.path.as_str(), coverage.content.as_str()),
                    (far.as_str(), "far\n")
                );
            },
        );
        t.case("置き場にないファイルと、中身の違うファイルは、TESTS_REQ2", || {
            let p = tested();
            let got = analyzed(&p, &[(3, 3)]);
            let hint = "（hozoc build をやり直して、テストを走らせ直す）";
            got.assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n{MAP}: error[TESTS_REQ2]: {MAP} が、置き場にない{hint}\n2 errors, 0 warnings\n"
            ));
            assert!(!p.root.join("gen").exists());
            p.emit_whole();
            p.file(TEST, "package b\n");
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            let order = p.asked.borrow().answers[0].order.clone();
            p.asked.borrow_mut().answers =
                vec![answered(&order, &[&[(TEST, "\u{fffd}"), (MAP, TESTS)]])];
            fs::write(p.root.join(TEST), [0xff]).unwrap();
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            fs::remove_file(p.root.join(TEST)).unwrap();
            p.dir(TEST);
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n1 error, 0 warnings\n"
            ));
        });
        t.case("カバレッジのファイルを読めなければ、TESTS_REQ3 で、プラグインに頼まない", || {
            let p = tested();
            p.emit_whole();
            fs::remove_file(p.root.join("cover.out")).unwrap();
            let got = p.run_whole(&ANALYZE);
            got.assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out を読めない: no such file or directory\n1 error, 0 warnings\n");
            assert_eq!(got.queried, [vec![]]);
            fs::write(p.root.join("cover.out"), [0xff]).unwrap();
            p.run_whole(&ANALYZE).assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out が、UTF-8 の文字列でない\n1 error, 0 warnings\n");
        });
        t.case("テストの行が実行済みでなければ、TESTS_REQ1", || {
            let p = tested();
            p.emit_whole();
            analyzed(&p, &[(1, 2), (6, 6)]).assert_failed(4, &format!(
                "{TEST}:3:1: error[TESTS_REQ1]: 求めるテスト go: T が、走っていない（カバレッジが、{TEST} の 3〜5 行目を、実行済みと言っていない）\n1 error, 0 warnings\n"
            ));
        });
        t.case(
            "プラグインの断った診断も、並べて出す",
            || {
                let p = tested();
                p.emit_whole();
                let first = p.run_whole(&ANALYZE);
                *p.covered.borrow_mut() = Covered {
                    diagnostics: vec![
                        error("ZZZ", "後", Some("a.hozo"), at(1, 1)),
                        warning("AAA", "前", None, None),
                    ],
                    ..replied(&first.queried[0][0], &[(3, 3)])
                };
                p.run_whole(&ANALYZE).assert_failed(
                    1,
                    "hozoc: warning[AAA]: 前\na.hozo:1:1: error[ZZZ]: 後\n1 error, 1 warning\n",
                );
            },
        );
        t.case(
            "build と同じ診断に error があれば、プラグインに頼まず、求めるテストは、ない",
            || {
                let p = tested();
                let found = error("RES_REQ1", "ない", Some("a.hozo"), at(1, 1));
                let got = p.run_linted(&ANALYZE, vec![found], vec![]);
                got.assert_failed(
                    1,
                    "a.hozo:1:1: error[RES_REQ1]: ない\n1 error, 0 warnings\n",
                );
                assert_eq!((got.asked.len(), &got.queried), (0, &vec![vec![]]));
            },
        );
        t.case(
            "プラグインの例外は、そのまま投げる",
            || {
                let p = tested();
                p.emit_whole();
                *p.uncovered.borrow_mut() = Some(Crashed {
                    plugin: "golang".to_string(),
                    reason: "止まった".to_string(),
                });
                p.run_whole(&ANALYZE)
                    .assert_failed(70, "hozoc: hozo.plugin_host.Crashed: golang: 止まった\n");
            },
        );
    }

    fn cli_req23(&self, t: &mut Suite) {
        const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
        let found = |codes: &[&str]| -> Vec<Diagnostic> {
            let each = codes.iter();
            each.map(|code| error(code, "m", Some("a.hozo"), None))
                .collect()
        };
        let ended = |codes: &[&str]| {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            p.run_linted(&ANALYZE, found(codes), vec![])
        };
        let shown = |codes: &[&str]| -> String {
            let lines = codes
                .iter()
                .map(|code| format!("a.hozo: error[{code}]: m\n"));
            format!(
                "{}{}\n",
                lines.collect::<String>(),
                match codes.len() {
                    1 => "1 error, 0 warnings".to_string(),
                    n => format!("{n} errors, 0 warnings"),
                }
            )
        };
        t.case("ケースごとの終了コードと、出す先", || {
            for (codes, code) in [
                (&["CFG_REQ4", "RES_REQ1", "TESTS_REQ2"][..], 2),
                (&["RES_REQ1", "TESTS_REQ2"], 1),
                (&["TESTS_REQ1", "TESTS_REQ2"], 5),
                (&["TESTS_REQ1", "TESTS_REQ3"], 5),
                (&["TESTS_REQ1"], 4),
            ] {
                ended(codes).assert_failed(code, &shown(codes));
            }
        });
        t.case(
            "error がなければ、成功: warning と、件数の行",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\n");
                let warned = warning("TESTS_REQ1", "m", Some("a.hozo"), None);
                p.run_linted(&ANALYZE, vec![warned], vec![])
                    .assert_passed("a.hozo: warning[TESTS_REQ1]: m\n0 errors, 1 warning\n");
            },
        );
        t.case(
            "フラグ --coverage がなければ、使い方の誤り",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\n");
                let got = p.run_linted(&["coverage-analyze"], vec![], vec![]);
                assert_eq!((got.code, got.stdout.as_str()), (64, ""));
            },
        );
    }

    fn cli_req18(&self, t: &mut Suite) {
        t.case("渡す IR の vocabularyOwners と、projects の namespaces を、埋める", || {
            let unit = |namespace: &str, out: &str| {
                format!("\n[[emit]]\nnamespace = \"{namespace}\"\ntranspilers = [\"go\"]\nout = \"{out}\"\n")
            };
            let p = emitting(&[("a", "gen/a")]);
            p.file(
                "hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"plugins\"]\nprojects = [\"../lib\"]\n{}", unit("a", "gen/a")),
            )
            .file("plugins/golang/spec/v.hozo", "namespace go {\n  /** m */\n  export model V { x: string; }\n}\n")
            .file(
                "plugins/golang/hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"..\"]\n{}", unit("go", "out")),
            )
            .file(
                "../lib/hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"../root/plugins\"]\n{}", unit("lib", "gen")),
            )
            .file("../lib/lib.hozo", "namespace lib {\n  /** m */\n  export model L { x: string; }\n}\nnamespace lib.sub {\n  /** m */\n  export model S { x: string; }\n}\n")
            .file("a.hozo", "namespace a {\n  /** m */\n  export model M { x: lib.L; }\n}\n");
            let got = p.build_whole();
            got.assert_passed("0 errors, 0 warnings\n");
            let program = &got.asked[0].1.program;
            let dirs = |configs: &NamespaceConfigs| -> Vec<(String, i64, String, String)> {
                let each = configs.0.iter().flat_map(|(name, list)| {
                    list.iter().map(move |one| (name.clone(), one.index, one.out.clone(), one.dir.clone()))
                });
                each.collect()
            };
            let owners: Vec<_> = program.vocabulary_owners.iter().map(|owner| {
                (owner.plugin.as_str(), owner.dir.as_str(), dirs(&owner.namespaces))
            }).collect();
            let s = ToString::to_string;
            assert_eq!(
                owners,
                [("golang", "plugins/golang", vec![(s("go"), 1, s("plugins/golang/out"), s("plugins/golang/out"))])]
            );
            let projects: Vec<_> = program.projects.iter().map(|project| {
                (project.dir.as_str(), project.direct, dirs(&project.namespaces))
            }).collect();
            assert_eq!(
                projects,
                [("../lib", true, vec![
                    (s("lib"), 1, s("../lib/gen"), s("../lib/gen")),
                    (s("lib.sub"), 1, s("../lib/gen"), s("../lib/gen/sub")),
                ])]
            );
        });
    }

    fn cli_req16(&self, t: &mut Suite) {
        /// 語彙 `http` を読む設定で、プラグイン `http` の `protocol` の行が `protocol` のときの、`MAN_REQ1` の診断の数と、終了コード。
        fn spoken(protocol: &str) -> (usize, i32) {
            let p = Project::new();
            p.file("hozo.toml", &reading(&["http"]))
                .manifest_speaking("plugins/http/hozo-plugin.toml", protocol, SUPPLYING)
                .file("plugins/http/spec/v.hozo", "namespace http {}\n");
            let out = p.build(vec![]);
            let line = "plugins/http/hozo-plugin.toml: error[MAN_REQ1]: ";
            (
                out.stderr
                    .lines()
                    .filter(|each| each.starts_with(line))
                    .count(),
                out.code,
            )
        }
        t.case(
            "protocol が、解析が返した IR の版と同じなら、診断にしない",
            || {
                assert_eq!(
                    spoken(&format!("protocol = \"{}\"\n", ir_version())),
                    (0, 0)
                );
            },
        );
        t.case(
            "protocol が、IR の版と違うか、なければ、診断 MAN_REQ1 で、終了コード 2",
            || {
                assert_eq!(spoken("protocol = \"0.0\"\n"), (1, 2));
                assert_eq!(spoken(""), (1, 2));
            },
        );
        t.case("渡す版は、解析が返した IR の版", || {
            let built = |protocol: &str| {
                let p = Project::new();
                *p.version.borrow_mut() = Some("9.9".to_string());
                p.file("hozo.toml", &reading(&["http"]))
                    .manifest_speaking(
                        "plugins/http/hozo-plugin.toml",
                        &format!("protocol = \"{protocol}\"\n"),
                        SUPPLYING,
                    )
                    .file("plugins/http/spec/v.hozo", "namespace http {}\n");
                p.build(vec![]).stderr.matches("error[MAN_REQ1]").count()
            };
            assert_eq!(built("9.9"), 0);
            assert_eq!(built(&ir_version()), 1);
        });
        t.case("渡すマニフェストは、配線 selection が読んだもの: HOZO_PLUGIN_PATH のプラグインも、確かめる", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                .manifest_speaking("../env/http/hozo-plugin.toml", "protocol = \"0.0\"\n", SUPPLYING)
                .file("../env/http/spec/v.hozo", "namespace http {}\n");
            p.plugin_path("../env");
            let out = p.build(vec![]);
            assert_eq!(out.code, 2, "{out:?}");
            assert_eq!(out.stderr.matches("error[MAN_REQ1]").count(), 1, "{out:?}");
        });
    }

    fn cli_req15(&self, t: &mut Suite) {
        /// トランスパイラ `go` と `go-b`（どちらも、ベース）を提供するプラグインのマニフェスト。
        const BASES: &str = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n\n[[transpiler]]\nname = \"go-b\"\nlanguage = \"go\"\n";
        /// `head` の後ろに、`units` の（`namespace`、トランスパイラ）ごとの単位を並べた設定。
        fn config(head: &str, units: &[(&str, &str)]) -> String {
            let mut text = format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{head}");
            for (index, (namespace, transpiler)) in units.iter().enumerate() {
                text += &format!("\n[[emit]]\nnamespace = \"{namespace}\"\ntranspilers = [\"{transpiler}\"]\nout = \"gen/{index}\"\n");
            }
            text
        }
        /// 語彙 `owned` を配るプラグイン。持ち主の設定は、`owner`（`None` なら、`hozo.toml` を置かない）。
        fn owned(p: &Project, owner: Option<&str>) {
            p.manifest("plugins/std/hozo-plugin.toml", BASES)
                .manifest(
                    "plugins/owned/hozo-plugin.toml",
                    "vocabulary = [\"o.hozo\"]\n",
                )
                .file(
                    "plugins/owned/o.hozo",
                    "namespace owned {\n  export model Thing { id: string; }\n}\n",
                )
                .file(
                    "spec/a.hozo",
                    "namespace a {\n  export fn f(id: string): owned.Thing;\n}\n",
                );
            if let Some(text) = owner {
                p.file("plugins/owned/hozo.toml", text);
            }
        }
        const OWNER: &str = "[hozo]\nplugin_dirs = [\"..\"]\n\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"go\"]\nout = \"gen\"\n";
        const USING: &str = "namespace a {\n  export model Box { m: b.M; }\n}\nnamespace b {\n  export model M { id: string; }\n}\n";
        t.case(
            "使う宣言の名前空間を、同じベースで出力する単位がなければ、診断 CFG_REQ15: 設定のファイルを指し、終了コードは 2",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", USING)
                    .file("hozo.toml", &config("", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!(got.code, 2, "{got:?}");
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert!(got.stderr.contains("hozo.toml: error[CFG_REQ15]: 1 番目の [[emit]]"), "{got:?}");
                assert!(got.stderr.contains("b.M"), "{got:?}");
            },
        );
        t.case(
            "別のプロジェクトの宣言の置き場は、そのプロジェクトの単位",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model In { token: r.Token; }\n}\n")
                    .file("hozo.toml", &config("projects = [\"../r\"]\n", &[("a", "go")]))
                    .file("../r/spec/r.hozo", "namespace r {\n  export model Token { id: string; }\n}\n")
                    .file("../r/hozo.toml", "[hozo]\n");
                let got = p.build_whole();
                assert_eq!(got.code, 2, "{got:?}");
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert!(got.stderr.contains("hozo.toml: error[CFG_REQ15]: 1 番目の [[emit]]"), "{got:?}");
                assert!(got.stderr.contains("r.Token") && got.stderr.contains("../r"), "{got:?}");
                let theirs = |transpiler: &str| {
                    format!("[hozo]\nplugin_dirs = [\"../root/plugins\"]\n\n[[emit]]\nnamespace = \"r\"\ntranspilers = [\"{transpiler}\"]\nout = \"gen\"\n")
                };
                p.file("../r/hozo.toml", &theirs("go-b"));
                assert_eq!(p.build_whole().stderr.matches("error[CFG_REQ15]").count(), 1);
                p.file("../r/hozo.toml", &theirs("go"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "契約の名前空間の宣言は、どの単位の対象にもならない: その名前空間を出力する単位は、ない",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", &format!("contracts = [\"b\"]\n{BASES}"))
                    .file("spec/a.hozo", USING)
                    .file("hozo.toml", &config("", &[("a", "go"), ("b", "go")]));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
            },
        );
        t.case(
            "同じベースの単位があれば、診断にしない。ベースが違えば、診断",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", USING)
                    .file("hozo.toml", &config("", &[("a", "go"), ("b", "go")]));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
                p.file("hozo.toml", &config("", &[("a", "go"), ("b", "go-b")]));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
            },
        );
        t.case(
            "読む側の単位は、in に依らず、語彙の名前空間の置き場になる",
            || {
                let p = Project::new();
                owned(&p, None);
                let unit = "\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"go\"]\nout = \"gen/v\"\nin = [\"spec/*.hozo\"]\n";
                let text = config("vocabularies = [\"owned\"]\n", &[("a", "go")]);
                p.file("hozo.toml", &format!("{text}{unit}"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "op の使う宣言は、単位の対象のファイルにある op のものだけを、確かめる",
            || {
                let p = Project::new();
                let unit = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [\"spec/a.hozo\"]\n";
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model Own { id: string; }\n}\n")
                    .file("spec/more.hozo", "namespace a {\n  export fn f(m: b.M);\n}\nnamespace b {\n  export model M { id: string; }\n}\n")
                    .file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{unit}"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "op でない宣言の使う宣言は、単位の対象のファイルになくても、確かめる",
            || {
                let p = Project::new();
                let units = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [\"spec/a.hozo\"]\n";
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model Own { id: string; }\n}\n")
                    .file("spec/more.hozo", "namespace a {\n  export model Box { m: b.M; }\n}\nnamespace b {\n  export model M { id: string; }\n}\n")
                    .file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{units}"));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert_eq!(got.stderr.lines().count(), 2, "{got:?}");
            },
        );
        t.case(
            "語彙の型は、語彙の持ち主（プラグインのディレクトリの hozo.toml）が、同じベースで出力していれば、読む側に単位がなくてよい",
            || {
                let p = Project::new();
                owned(&p, Some(OWNER));
                p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "持ち主に hozo.toml がないか、ベースが違うか、持ち主の単位が、語彙の名前空間を出力しなければ、診断",
            || {
                let other = OWNER.replace("\"go\"", "\"go-b\"");
                let elsewhere = OWNER.replace("namespace = \"owned\"", "namespace = \"a\"");
                for owner in [None, Some(other.as_str()), Some(elsewhere.as_str())] {
                    let p = Project::new();
                    owned(&p, owner);
                    p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                    let got = p.build_whole();
                    assert_eq!(got.code, 2, "{owner:?}: {got:?}");
                    assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{owner:?}: {got:?}");
                    assert!(got.stderr.contains("owned.Thing"), "{owner:?}: {got:?}");
                }
            },
        );
        t.case(
            "設定に誤りのある持ち主は、置き場にしない。持ち主の設定の診断は、出さない",
            || {
                let broken = format!("{OWNER}\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"nosuch\"]\nout = \"gen/other\"\n");
                let unread = format!("{OWNER}\n[nosuch]\n");
                for owner in [broken, unread] {
                    let p = Project::new();
                    owned(&p, Some(&owner));
                    p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                    let got = p.build_whole();
                    assert_eq!(got.code, 2, "{got:?}");
                    assert_eq!(got.stderr.lines().count(), 2, "{got:?}");
                    assert!(got.stderr.starts_with("hozo.toml: error[CFG_REQ15]"), "{got:?}");
                }
            },
        );
        t.case(
            "持ち主の単位のトランスパイラは、持ち主の plugin_dirs（持ち主のディレクトリから）と、HOZO_PLUGIN_PATH のディレクトリから探す",
            || {
                let p = Project::new();
                owned(&p, Some(&OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = [\"own\"]")));
                p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                p.manifest("plugins/owned/own/std/hozo-plugin.toml", BASES);
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
                let q = Project::new();
                q.dir("plugins")
                    .manifest("../env/std/hozo-plugin.toml", BASES)
                    .manifest("../env/owned/hozo-plugin.toml", "vocabulary = [\"o.hozo\"]\n")
                    .file("../env/owned/o.hozo", "namespace owned {\n  export model Thing { id: string; }\n}\n")
                    .file("../env/owned/hozo.toml", &OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = []"))
                    .file("spec/a.hozo", "namespace a {\n  export fn f(id: string): owned.Thing;\n}\n")
                    .file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                q.plugin_path(&q.outside("env"));
                let got = q.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
        t.case(
            "同じ名前のプラグインは、持ち主の plugin_dirs のものを、HOZO_PLUGIN_PATH のものより先に選ぶ",
            || {
                let p = Project::new();
                owned(&p, Some(&OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = [\"plugins\"]")));
                p.manifest("plugins/owned/plugins/std/hozo-plugin.toml", "[[transpiler]]\nname = \"go-b\"\nlanguage = \"go\"\n")
                    .file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                p.plugin_path("plugins");
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
            },
        );
        t.case(
            "持ち主の単位の in は、見ない: 対象のファイルは、そのプラグインの語彙のファイル",
            || {
                let p = Project::new();
                owned(&p, Some(&format!("{OWNER}in = [\"nowhere/*.hozo\"]\n")));
                p.file(
                    "hozo.toml",
                    &config("vocabularies = [\"owned\"]\n", &[("a", "go")]),
                );
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    }

    fn cli_req24(&self, t: &mut Suite) {
        t.case("Initialize: 能力を答える。数え方は、クライアントが utf-8 を挙げれば、utf-8", || {
            let p = Project::new();
            let got = p.serve(&[p.initialize()]);
            assert_eq!(got, vec![r#"{"jsonrpc":"2.0","id":1,"result":{"capabilities":{"positionEncoding":"utf-8","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true,"definitionProvider":true,"hoverProvider":true}}}"#]);
        });
        t.case("Shutdown は、null を答える。id を持つ Unsupported は、誤りを答え、持たなければ、何もしない", || {
            let got = Project::new().serve(&[
                r#"{"jsonrpc":"2.0","id":"a","method":"textDocument/hover","params":{}}"#.to_string(),
                notice("$/cancelRequest", r#"{"id":1}"#),
                "[]".to_string(),
                r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
            ]);
            let want = vec![
                r#"{"jsonrpc":"2.0","id":"a","error":{"code":-32601,"message":"method not found"}}"#,
                r#"{"jsonrpc":"2.0","id":2,"result":null}"#,
            ];
            assert_eq!(got, want);
        });
        t.case("Symbols: 開いている文書の、宣言の木を答える。開いていなければ、空の並び", || {
            let p = Project::new();
            let symbols = |id: i64, uri: &str| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/documentSymbol","params":{{"textDocument":{{"uri":"{uri}"}}}}}}"#
                )
            };
            let got = p.serve(&[
                p.initialize(),
                symbols(2, &p.uri("spec/a.hozo")),
                did_open(&p.uri("spec/a.hozo"), "/** あ */ fn f();\n"),
                symbols(3, &p.uri("spec/a.hozo")),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":[]}"#);
            assert_eq!(
                answers[2],
                r#"{"jsonrpc":"2.0","id":3,"result":[{"name":"f","kind":12,"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":18}},"selectionRange":{"start":{"line":0,"character":14},"end":{"line":0,"character":15}},"children":[]}]}"#
            );
        });
        t.case("Definition: 名前が指す宣言の位置を答える。開いている文書の中身で、求める。なければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n");
            p.file("spec/a.hozo", "namespace a {\n  model M { id: string; }\n}\n");
            p.file("spec/b.hozo", "namespace a {\n}\n");
            let definition = |id: i64, line: i64, character: i64| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":{line},"character":{character}}}}}}}"#,
                    p.uri("spec/b.hozo")
                )
            };
            let got = p.serve(&[
                p.initialize(),
                definition(2, 1, 22),
                did_open(&p.uri("spec/b.hozo"), "namespace a {\n  /** あ */ state s: M?;\n}\n"),
                definition(3, 1, 22),
                definition(4, 1, 8),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
            assert_eq!(
                answers[2],
                &format!(
                    r#"{{"jsonrpc":"2.0","id":3,"result":{{"uri":"{}","range":{{"start":{{"line":1,"character":8}},"end":{{"line":1,"character":9}}}}}}}}"#,
                    p.uri("spec/a.hozo")
                )
            );
            assert_eq!(answers[3], r#"{"jsonrpc":"2.0","id":4,"result":null}"#);
        });
        t.case("Hover: 名前が指す宣言の説明を答える。開いている文書の中身で、求める。なければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n");
            p.file("spec/a.hozo", "namespace a {\n  /** M の説明 */\n  model M { id: string; }\n}\n");
            p.file("spec/b.hozo", "namespace a {\n}\n");
            let hover = |id: i64, line: i64, character: i64| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":{line},"character":{character}}}}}}}"#,
                    p.uri("spec/b.hozo")
                )
            };
            let got = p.serve(&[
                p.initialize(),
                hover(2, 1, 22),
                did_open(&p.uri("spec/b.hozo"), "namespace a {\n  /** あ */ state s: M?;\n}\n"),
                hover(3, 1, 22),
                hover(4, 1, 8),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
            assert_eq!(
                answers[2],
                r#"{"jsonrpc":"2.0","id":3,"result":{"contents":{"kind":"markdown","value":"```hozo\nmodel a.M\n```\n\nM の説明\n"},"range":{"start":{"line":1,"character":22},"end":{"line":1,"character":23}}}}"#
            );
            assert_eq!(answers[3], r#"{"jsonrpc":"2.0","id":4,"result":null}"#);
        });
        t.case("Hover: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":0,"character":0}}}}}}"#,
                p.uri("spec/b.hozo")
            );
            assert_eq!(p.serve(&[body]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
        t.case("Vocabulary: 設定の選ぶ語彙のファイルの中身を答える。なければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", &reading(&["v"]))
                .manifest("plugins/v/hozo-plugin.toml", SUPPLYING)
                .file("plugins/v/spec/v.hozo", "namespace v { }\n");
            let vocabulary = |id: i64, uri: &str| {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"hozo/vocabulary","params":{{"uri":"{uri}"}}}}"#)
            };
            let got = p.serve(&[
                vocabulary(2, "hozo:plugin/v/spec/v.hozo"),
                vocabulary(3, "hozo:plugin/v/spec/w.hozo"),
            ]);
            let want = vec![
                r#"{"jsonrpc":"2.0","id":2,"result":{"content":"namespace v { }\n"}}"#,
                r#"{"jsonrpc":"2.0","id":3,"result":null}"#,
            ];
            assert_eq!(got, want);
        });
        t.case("Vocabulary: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = r#"{"jsonrpc":"2.0","id":2,"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
            assert_eq!(p.serve(&[body.to_string()]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
        t.case("Definition: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":0,"character":0}}}}}}"#,
                p.uri("spec/b.hozo")
            );
            assert_eq!(p.serve(&[body]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
        t.case(
            "Exit を読んだら、終わる。後ろのメッセージは、読まない",
            || {
                let got = Project::new().serve(&[
                    notice("exit", "null"),
                    r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
                ]);
                assert_eq!(got, Vec::<String>::new());
            },
        );
        t.case("標準入力が、空でも、終了コードは 0", || {
            let (code, written, _) = Project::new().serve_raw(Vec::new());
            assert_eq!((code, written.len()), (0, 0));
        });
        t.case("ほかのヘッダは、読まない。本文のバイト数は、Content-Length のもの", || {
            let body = r#"{"jsonrpc":"2.0","id":"あ","method":"x"}"#;
            let input = format!("Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            let (code, written, _) = Project::new().serve_raw(input.into_bytes());
            let want = framed(r#"{"jsonrpc":"2.0","id":"あ","error":{"code":-32601,"message":"method not found"}}"#);
            assert_eq!((code, written), (0, want));
        });
        let shutdown = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#;
        let broken: &[(&str, Vec<u8>)] = &[
            (
                "Content-Length がない",
                format!("Content-Type: x\r\n\r\n{shutdown}").into_bytes(),
            ),
            (
                "Content-Length が、数でない",
                format!("Content-Length: many\r\n\r\n{shutdown}").into_bytes(),
            ),
        ];
        for (name, input) in broken {
            t.case(
                &format!("{name}なら、終わる。終了コードは 0"),
                || {
                    let mut all = framed(shutdown);
                    all.extend_from_slice(input);
                    all.extend_from_slice(&framed(shutdown));
                    let (code, written, _) = Project::new().serve_raw(all);
                    assert_eq!(
                        (code, written),
                        (0, framed(r#"{"jsonrpc":"2.0","id":2,"result":null}"#))
                    );
                },
            );
        }
        t.case(
            "本文が、足りなければ、終わる。終了コードは 0",
            || {
                let mut all = framed(shutdown);
                let short = format!("Content-Length: {}\r\n\r\n{shutdown}", shutdown.len() + 1);
                all.extend_from_slice(short.as_bytes());
                let (code, written, _) = Project::new().serve_raw(all);
                assert_eq!(
                    (code, written),
                    (0, framed(r#"{"jsonrpc":"2.0","id":2,"result":null}"#))
                );
            },
        );
        t.case(
            "Initialize を読むまでのルートは、作業ディレクトリ。数え方は、Utf16",
            || {
                let p = Project::new();
                p.file("a.hozo", BROKEN_SPEC);
                let got = p.serve(&[INITIALIZED.to_string()]);
                assert_eq!(
                    published(&got),
                    vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]
                );
            },
        );
        t.case("rootOf が、なければ、ルートは、作業ディレクトリ", || {
            let p = Project::new();
            p.file("a.hozo", BROKEN_SPEC);
            let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#;
            let got = p.serve(&[initialize.to_string(), INITIALIZED.to_string()]);
            assert_eq!(published(&got[1..]), vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]);
        });
        t.case("二度目の Initialize で、rootOf が、なければ、ルートは、作業ディレクトリに戻る", || {
            let p = Project::new();
            p.file("a.hozo", BROKEN_SPEC).file("sub/b.hozo", "");
            let root = p.uri("sub");
            let first = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}"}}}}"#);
            let second = r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{}}"#;
            let got = p.serve(&[first, second.to_string(), INITIALIZED.to_string()]);
            assert_eq!(published(&got[2..]), vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]);
        });
        t.case("Initialize の後のルートは、rootUri のディレクトリ", || {
            let p = Project::new();
            p.file("a.hozo", SOUND_SPEC).file("sub/b.hozo", BROKEN_SPEC);
            let root = p.uri("sub");
            let initialize = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}"}}}}"#);
            let got = p.serve(&[initialize, INITIALIZED.to_string()]);
            assert_eq!(published(&got[1..]), vec![publish(&p.uri("sub/b.hozo"), &[("RES_REQ1", 0, 46)])]);
        });
    }

    fn cli_req25(&self, t: &mut Suite) {
        let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
        let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
        t.case(
            "Initialized で、診断を送る。位置は、選んだ数え方",
            || {
                let p = Project::new();
                p.file("a.hozo", BROKEN_SPEC);
                let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
                assert_eq!(
                    published(&got[1..]),
                    vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 48)])]
                );
                let message: serde_json::Value = serde_json::from_str(&got[1]).unwrap();
                let diagnostic = &message["params"]["diagnostics"][0];
                assert_eq!(diagnostic["severity"], 1);
                assert_eq!(diagnostic["source"], "hozoc");
                assert_eq!(diagnostic["range"]["end"]["character"], 52);
            },
        );
        t.case(
            "診断がなければ、何も送らない。同じ診断は、送り直さない",
            || {
                let p = Project::new();
                p.file("a.hozo", SOUND_SPEC);
                let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
                assert_eq!(got.len(), 1);
                p.file("a.hozo", BROKEN_SPEC);
                let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
                assert_eq!(got.len(), 2);
            },
        );
        t.case(
            "開いている文書の中身は、ディスクの中身より、優先する。閉じたら、ディスクの中身に戻る",
            || {
                let p = Project::new();
                p.file("a.hozo", BROKEN_SPEC);
                let uri = p.uri("a.hozo");
                let got = p.serve(&[
                    p.initialize(),
                    did_open(&uri, SOUND_SPEC),
                    did_change(&uri, &format!("\n{BROKEN_SPEC}")),
                    did_close(&uri),
                ]);
                let want = [
                    publish(&uri, &[]),
                    publish(&uri, &[("RES_REQ1", 1, 48)]),
                    publish(&uri, &[("RES_REQ1", 0, 48)]),
                ];
                // 開く前に、送っていないので、誤りのない中身で開いても、空の通知は、送らない。
                assert_eq!(published(&got[1..]), want[1..]);
                let got = p.serve(&[
                    p.initialize(),
                    INITIALIZED.to_string(),
                    did_open(&uri, SOUND_SPEC),
                ]);
                assert_eq!(
                    published(&got[1..]),
                    vec![publish(&uri, &[("RES_REQ1", 0, 48)]), want[0].clone()]
                );
            },
        );
        t.case(
            "ディスクにないファイルは、開いていても、足さない",
            || {
                let p = Project::new();
                p.file("a.hozo", SOUND_SPEC);
                let got = p.serve(&[p.initialize(), did_open(&p.uri("b.hozo"), BROKEN_SPEC)]);
                assert_eq!(got.len(), 1);
            },
        );
        t.case(
            "ルートの外の、別のプロジェクトのファイルも、開いている中身で読む",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nprojects = [\"../lib\"]\n");
                p.file(
                    "a.hozo",
                    "namespace a { /** m */ model M { /** i */ id: lib.T; } }\n",
                );
                p.file("../lib/hozo.toml", "");
                p.file(
                    "../lib/t.hozo",
                    "namespace lib { /** t */ export model T { /** i */ id: string; } }\n",
                );
                let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
                assert_eq!(got.len(), 1, "{got:?}");
                let outside = format!("file://{}", p.outside("lib/t.hozo"));
                let got = p.serve(&[p.initialize(), did_open(&outside, "namespace lib { }\n")]);
                let sent = published(&got[1..]);
                assert_eq!(sent.len(), 1, "{got:?}");
                assert_eq!(sent[0].0, p.uri("a.hozo"));
            },
        );
        t.case(
            "設定の診断も、送る。位置のない診断は、0 行 0 文字",
            || {
                let p = Project::new();
                p.file("hozo.toml", BROKEN_TOML);
                let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
                let sent = published(&got[1..]);
                assert_eq!(sent.len(), 1, "{got:?}");
                assert_eq!(sent[0].0, p.uri("hozo.toml"));
                assert_eq!((sent[0].1[0].1, sent[0].1[0].2), (0, 0));
            },
        );
        t.case(
            "開いている hozo.toml の中身も、優先する",
            || {
                let p = Project::new();
                p.file("hozo.toml", "");
                let got = p.serve(&[p.initialize(), did_open(&p.uri("hozo.toml"), BROKEN_TOML)]);
                assert_eq!(published(&got[1..]).len(), 1, "{got:?}");
            },
        );
        t.case(
            "配線 inspected が、誤りで終われば、出し直さず、続ける",
            || {
                let p = Project::new();
                fs::write(p.root.join("a.hozo"), [0xff, 0xfe]).unwrap();
                let got = p.serve(&[
                    p.initialize(),
                    INITIALIZED.to_string(),
                    r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
                ]);
                assert_eq!(got.len(), 2, "{got:?}");
                assert_eq!(got[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
            },
        );
    }

    fn cli_req26(&self, t: &mut Suite) {
        const DISK: &str = "namespace a {\n  /** m */\n  export model M { x: string; }\n}\n";
        const EDITED: &str = "namespace a {\n  /** m */\n  export model M { y: string; }\n}\n";
        let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
        let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
        // プラグインが、a.hozo に、warning PLG を返す。
        let complaining = || {
            let p = emitting(&[("a", "gen/a")]);
            let found = diagnostic(Severity::Warning, "PLG", "p", Some("a.hozo"), None);
            p.asked.borrow_mut().diagnostics = vec![found];
            p
        };
        t.case(
            "Saved は、プラグインに頼む。同じ中身でも、頼む",
            || {
                let p = complaining();
                let (got, asked) = p.serve_asking(&[p.initialize(), saved(), saved()]);
                assert_eq!(asked, 2);
                assert_eq!(
                    published(&got[1..]),
                    vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
                );
            },
        );
        t.case("Initialized は、頼まない", || {
            let p = complaining();
            let (got, asked) = p.serve_asking(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!((got.len(), asked), (1, 0));
        });
        t.case(
            "Opened と Watched は、覚えている診断の中身が、今の中身と同じなら、頼まない",
            || {
                let p = complaining();
                let uri = p.uri("a.hozo");
                let (got, asked) = p.serve_asking(&[
                    p.initialize(),
                    did_open(&uri, DISK),
                    watched(),
                    did_open(&uri, DISK),
                    INITIALIZED.to_string(),
                ]);
                assert_eq!(asked, 1);
                assert_eq!(published(&got[1..]), vec![publish(&uri, &[("PLG", 0, 0)])]);
                let (_, asked) =
                    p.serve_asking(&[p.initialize(), watched(), did_open(&uri, EDITED)]);
                assert_eq!(asked, 2);
            },
        );
        t.case(
            "中身は、hozo.toml と、語彙のファイルも",
            || {
                let p = complaining();
                let config = fs::read_to_string(p.root.join("hozo.toml")).unwrap();
                let (_, asked) = p.serve_asking(&[p.initialize(), watched(), watched()]);
                assert_eq!(asked, 1);
                let (_, asked) = p.serve_asking(&[
                    p.initialize(),
                    watched(),
                    did_open(&p.uri("hozo.toml"), &format!("{config}\n")),
                ]);
                assert_eq!(asked, 2);
                let (_, asked) = p.serve_asking(&[
                    p.initialize(),
                    watched(),
                    did_open(&p.uri("plugins/golang/spec/v.hozo"), "namespace go { }\n"),
                ]);
                assert_eq!(asked, 2);
            },
        );
        t.case("Changed と Closed は、頼まない。中身が変われば、配線 inspected の診断に戻り、中身が戻れば、覚えている診断", || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let plg = vec![publish(&uri, &[("PLG", 0, 0)])];
            let none = vec![publish(&uri, &[])];
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&did_open(&uri, EDITED));
            gate.wait(1);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            live.send(&did_close(&uri));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_open(&uri, DISK));
            gate.wait(2);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            // 覚えるのは、最後の一つ: 最初の中身（EDITED）の診断は、覚えていない。
            live.send(&did_change(&uri, EDITED));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_change(&uri, DISK));
            assert_eq!(published(&[live.next()]), plg);
            assert_eq!((live.end(), gate.entered()), (0, 2));
            assert_eq!(live.written, b"");
        });
        t.case(
            "頼んでいる間も、次のメッセージに答える。答えが来たら、出す",
            || {
                let p = complaining();
                let gate = Gate::shut();
                let mut live = p.live(gate.clone());
                live.send(&p.initialize());
                live.next();
                live.send(&saved());
                gate.wait(1);
                assert_eq!(live.settled(2), Vec::<String>::new());
                gate.pass();
                assert_eq!(
                    published(&[live.next()]),
                    vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
                );
                assert_eq!(live.end(), 0);
            },
        );
        t.case(
            "頼んでいる間に、中身が変われば、答えを捨てる",
            || {
                let p = complaining();
                let gate = Gate::shut();
                let mut live = p.live(gate.clone());
                live.send(&p.initialize());
                live.next();
                live.send(&saved());
                gate.wait(1);
                live.send(&did_change(&p.uri("a.hozo"), EDITED));
                assert_eq!(live.settled(2), Vec::<String>::new());
                gate.pass();
                assert_eq!((live.end(), gate.entered()), (0, 1));
                assert_eq!(live.written, b"");
            },
        );
        t.case(
            "頼んでいる間の Saved は、答えが来た後で、もう一度だけ頼む",
            || {
                let p = complaining();
                let gate = Gate::shut();
                let mut live = p.live(gate.clone());
                live.send(&p.initialize());
                live.next();
                live.send(&saved());
                gate.wait(1);
                live.send(&saved());
                live.send(&saved());
                assert_eq!(live.settled(2), Vec::<String>::new());
                gate.pass();
                assert_eq!(
                    published(&[live.next()]),
                    vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
                );
                gate.wait(2);
                gate.pass();
                assert_eq!((live.end(), gate.entered()), (0, 2));
                assert_eq!(live.written, b"");
            },
        );
        t.case(
            "頼んでいる中身が、今の中身と同じなら、Opened と Watched は、頼まない",
            || {
                let p = complaining();
                let uri = p.uri("a.hozo");
                let gate = Gate::shut();
                let mut live = p.live(gate.clone());
                live.send(&p.initialize());
                live.next();
                live.send(&watched());
                gate.wait(1);
                live.send(&watched());
                live.send(&did_open(&uri, DISK));
                assert_eq!(live.settled(2), Vec::<String>::new());
                gate.pass();
                assert_eq!(
                    published(&[live.next()]),
                    vec![publish(&uri, &[("PLG", 0, 0)])]
                );
                assert_eq!((live.end(), gate.entered()), (0, 1));
            },
        );
        t.case("Exit は、頼んでいる答えを、待たない", || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            live.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
            assert_eq!(live.ended(), 0);
        });
        t.case("配線 diagnosed が、誤りで終われば、配線 inspected の診断と、LSP_REQ2。覚えて、続ける", || {
            let p = complaining();
            // 名前の書き方に合わない model: 配線 inspected の診断（warning）が、一つ。
            p.file("a.hozo", "namespace a {\n  /** m */\n  export model bad_name { x: string; }\n}\n");
            *p.crashed.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            assert_eq!(published(&[live.next()])[0].0, p.uri("a.hozo"));
            gate.wait(1);
            gate.pass();
            let body = live.next();
            assert_eq!(
                published(std::slice::from_ref(&body)),
                vec![publish(&p.uri("hozo.toml"), &[("LSP_REQ2", 0, 0)])]
            );
            let message: serde_json::Value = serde_json::from_str(&body).unwrap();
            let last = &message["params"]["diagnostics"][0];
            assert_eq!(last["severity"], 2);
            assert_eq!(
                last["message"],
                "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: hozo.plugin_host.Crashed: golang: 止まった"
            );
            live.send(&watched());
            assert_eq!(live.settled(2), Vec::<String>::new());
            assert_eq!((live.end(), gate.entered()), (0, 1));
        });
    }

    fn cli_req27(&self, t: &mut Suite) {
        const BUILD: [&str; 4] = ["build", "--no-emit", "--format", "json"];
        const WARNED: &str = r#"{
      "severity": "warning",
      "code": "DOC_REQ1",
      "message": "m",
      "file": "a.hozo",
      "range": {
        "start": {
          "line": 2,
          "col": 3
        },
        "end": {
          "line": 2,
          "col": 5
        }
      }
    }"#;
        let warned = || warning("DOC_REQ1", "m", Some("a.hozo"), span((2, 3), (2, 5)));
        t.case("`build` の成功は、結果の JSON を、標準出力に", || {
            let got = Project::new().run_linted(&BUILD, vec![warned()], vec![]);
            got.assert_passed(&format!(
                "{{\n  \"warnings\": [\n    {WARNED}\n  ],\n  \"written\": [],\n  \"removed\": []\n}}\n"
            ));
        });
        t.case("`build` の例外は、例外の名前と値の JSON を、標準エラーに", || {
            let failed = error("RES_REQ1", "m", None, None);
            let got = Project::new().run_linted(&BUILD, vec![failed], vec![]);
            got.assert_failed(
                1,
                "{\n  \"error\": \"hozo.cli.CheckFailed\",\n  \"value\": {\n    \"diagnostics\": [\n      {\n        \"severity\": \"error\",\n        \"code\": \"RES_REQ1\",\n        \"message\": \"m\"\n      }\n    ]\n  }\n}\n",
            );
        });
        t.case("`coverage-analyze` も、同じ", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            let args = [
                "coverage-analyze",
                "--coverage",
                "cover.out",
                "--format",
                "json",
            ];
            p.run_linted(&args, vec![], vec![])
                .assert_passed("{\n  \"warnings\": [],\n  \"ran\": []\n}\n");
        });
        t.case("`text` は、行で出す", || {
            let args = ["build", "--no-emit", "--format", "text"];
            let got = Project::new().run_linted(&args, vec![], vec![]);
            got.assert_passed("0 errors, 0 warnings\n");
        });
        t.case("ほかの値は、使い方の誤り", || {
            let args = ["build", "--no-emit", "--format", "xml"];
            let got = Project::new().run_linted(&args, vec![], vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (64, ""));
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Cli);
}
