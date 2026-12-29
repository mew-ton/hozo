use super::*;

impl Project {
    pub(crate) fn new() -> Project {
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
    pub(crate) fn configured() -> Project {
        let p = Project::new();
        p.file("hozo.toml", "");
        p
    }

    /// プラグインの実行のにせもの。
    pub(crate) fn host(&self) -> Rc<HozoPluginHostOpsFake> {
        Rc::new(self.answers().host())
    }

    pub(crate) fn answers(&self) -> Answers {
        Answers {
            asked: self.asked.borrow().clone(),
            crashed: self.crashed.borrow().clone(),
            malformed: self.malformed.borrow().clone(),
            covered: self.covered.borrow().clone(),
            uncovered: self.uncovered.borrow().clone(),
        }
    }

    /// 環境変数 `HOZO_PLUGIN_PATH` を、`value` にする。
    pub(crate) fn plugin_path(&self, value: &str) -> &Project {
        *self.plugin_path.borrow_mut() = Some(value.to_string());
        self
    }

    /// 作業ディレクトリの一つ上のディレクトリからの相対パス `path` の、絶対パス。
    pub(crate) fn outside(&self, path: &str) -> String {
        slashed(&self.top.join(path))
    }

    /// 作業ディレクトリからの相対パス `path` に、中身 `content` のファイルを置く（`../` で、外にも置ける）。
    pub(crate) fn file(&self, path: &str, content: &str) -> &Project {
        let full = self.root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
        self
    }

    /// 相対パス `path`（`<ディレクトリ>/hozo-plugin.toml`）に、マニフェストを置く: 鍵 `name`（ディレクトリの名前）、`wasm`、
    /// `protocol`（解析が返す IR の版）の後ろに、`content`。
    pub(crate) fn manifest(&self, path: &str, content: &str) -> &Project {
        self.manifest_speaking(path, &format!("protocol = \"{}\"\n", ir_version()), content)
    }

    /// 相対パス `path` に、マニフェストを置く: 鍵 `name`（ディレクトリの名前）、`wasm`、行 `protocol` の後ろに、`content`。
    pub(crate) fn manifest_speaking(&self, path: &str, protocol: &str, content: &str) -> &Project {
        let name = Path::new(path).parent().and_then(Path::file_name).unwrap();
        let name = name.to_str().unwrap();
        self.file(
            path,
            &format!("name = \"{name}\"\nwasm = \"plugin.wasm\"\n{protocol}{content}"),
        )
    }

    /// 作業ディレクトリからの相対パス `path` に、ディレクトリを作る。
    pub(crate) fn dir(&self, path: &str) -> &Project {
        fs::create_dir_all(self.root.join(path)).unwrap();
        self
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断を返さない。
    pub(crate) fn build(&self, parsed: Vec<Diagnostic>) -> Outcome {
        self.build_linted(parsed, vec![])
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断 `linted` を返す。
    pub(crate) fn build_linted(&self, parsed: Vec<Diagnostic>, linted: Vec<Diagnostic>) -> Outcome {
        self.run_linted(&["build", "--no-emit"], parsed, linted)
    }

    /// `hozoc build --no-emit` を、ほんものの解析（`hozo_analyzer::ops()`）と、リンター（`hozo_lint::ops()`）で走らせる。
    pub(crate) fn build_whole(&self) -> Outcome {
        self.run_whole(&["build", "--no-emit"])
    }

    /// `hozoc build` を、ほんものの解析と、リンターで走らせる。
    pub(crate) fn emit_whole(&self) -> Outcome {
        self.run_whole(&["build"])
    }

    pub(crate) fn run_whole(&self, args: &[&str]) -> Outcome {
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
    pub(crate) fn serve_raw(&self, input: Vec<u8>) -> (i32, Vec<u8>, usize) {
        let mut live = self.live(Gate::open());
        live.write(input);
        let code = live.end();
        (code, live.written, live.gate.entered())
    }

    /// `hozoc lsp` を、別のスレッドで、ほんものの解析と、リンターで走らせる。プラグインの実行は、`gate` を通る。
    pub(crate) fn live(&self, gate: Arc<Gate>) -> Live {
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
    pub(crate) fn serve(&self, bodies: &[String]) -> Vec<String> {
        self.serve_asking(bodies).0
    }

    /// `serve` と同じ。プラグインの実行に頼んだ回数も、返す。
    pub(crate) fn serve_asking(&self, bodies: &[String]) -> (Vec<String>, usize) {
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
    pub(crate) fn uri(&self, path: &str) -> String {
        file_uri(&format!("{}/{path}", slashed(&self.root)))
    }

    /// ルートを、作業ディレクトリにする `initialize`（`id` は 1）。
    pub(crate) fn initialize(&self) -> String {
        let root = file_uri(&slashed(&self.root));
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}","capabilities":{{"general":{{"positionEncodings":["utf-8"]}}}}}}}}"#
        )
    }

    /// `hozoc build --no-emit` を走らせる。解析は、診断を返さず、別のプロジェクトのうち、`unreadable` を、読めないと返す。
    pub(crate) fn build_unreadable(&self, unreadable: &[&str]) -> Outcome {
        let unreadable = unreadable.iter().map(ToString::to_string).collect();
        self.run_analyzed(&["build", "--no-emit"], vec![], unreadable, vec![])
    }

    /// `hozoc <args>` を走らせる。解析は、診断 `parsed` を返し、リンターは、診断 `linted` を返す。
    pub(crate) fn run_linted(
        &self,
        args: &[&str],
        parsed: Vec<Diagnostic>,
        linted: Vec<Diagnostic>,
    ) -> Outcome {
        self.run_analyzed(args, parsed, Vec::new(), linted)
    }

    /// `hozoc <args>` を走らせる。解析（`hozo.analyzer.analyze`）は、IR `analyzed_program()` と、診断 `parsed` と、読めない
    /// プロジェクト `unreadable` を返し、リンター（`hozo.lint.lint`）は、診断 `linted` を返す。
    pub(crate) fn run_analyzed(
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
