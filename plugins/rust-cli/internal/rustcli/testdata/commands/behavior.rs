//! 入力 commands の出力を動かすテスト（plugins/rust-cli の要求のテスト（requirements_test.go の behave）が、基底 rust、rust-valid、rust-cli の
//! 出力を組んだクレートの tests/ に置く）。人が書く。引数の解釈と、制約の確かめで 64 になるものは、どれも op を呼ばない
//! （cli.contracts.Run.Arguments）。確かめること（plugins/rust-cli/spec/rust-cli.hozo の要求と、plugins/cli/spec/cli.hozo の約束 cli.contracts.Run）:
//!
//! - Requirement.RUSTCLI_REQ1: main は、基底の Impl::new の戻り値を、そのまま受け取る。
//! - cli.contracts.Run.Arguments と Requirement.RUSTCLI_REQ2 の各規則: コマンドがない（決定 CLI_ADR6）・知らない（決定 CLI_ADR3）、
//!   help / --help / -h と <command> --help / -h（使い方を出したら op を呼ばず、標準エラーは空。決定 CLI_ADR5）、--name value と --name=value、
//!   値を取らない boolean のフラグ、同じフラグが二度、-x は位置引数、-- 以降は位置引数、知らないフラグ・値のないフラグ・読めない値・
//!   位置引数が多い（どれも 64）、@cli.env（フラグと位置引数が優先、空文字列は「ない」）、@cli.arg（位置は引数で決まる。array は残りすべて）、
//!   名前を省いた @cli.flag / @cli.env、値の読み方（int / float / boolean / scalar）、制約の違反（64）。rust-valid を並べない単位では、確かめない。
//! - 値が与えられなかったときの三つの扱い: @cli.required（誤り。64）、@cli.default（その値）、どちらもない（零値）。
//! - cli.contracts.Run.Outcome と Requirement.RUSTCLI_REQ4: 成功は present を呼んで 0。例外は宣言の順に見分けて Failure を作り、@cli.exitCode か 70。
//!   見分けられなければ 70。present / present_error の失敗は 70。JsonPresenter の形。Failure の value は、引数の名前をキーにしたオブジェクトの
//!   JSON で、引数を持たない例外は None、引数を持つ例外は、書いたキーが一つもなくても {}。
//! - cli.contracts.Run.Usage と Requirement.RUSTCLI_REQ5: 全体とコマンドごと。プログラム名は、std::env::args_os() の初めの要素のファイルの名前。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::cli::{Failure, JsonPresenter, Presenter, Shown};
use rusttest_crate::{bare, demo, fail, plain, tool};

/// 使い方に出るプログラム名。
fn prog() -> String {
    let first = std::env::args_os().next().expect("プログラム名がない");
    std::path::Path::new(&first).file_name().expect("ファイルの名前がない").to_string_lossy().into_owned()
}

/// 一度の実行と、その結果。
#[derive(Debug)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

type Main<O> = fn(&O, &dyn Presenter, &[String], &dyn Fn(&str) -> Option<String>, &mut dyn std::io::Write, &mut dyn std::io::Write) -> i32;

fn invoke<O: ?Sized>(main: Main<O>, ops: &O, p: &dyn Presenter, args: &[&str], env: &[(&str, &str)]) -> Run {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let env: Vec<(String, String)> = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let lookup = move |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main(ops, p, &args, &lookup, &mut out, &mut err);
    Run { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() }
}

/// 一度の実行と、期待する終了コードと出力。stdout / stderr は、含まれるべき部分文字列。calls は、呼ばれた葉の op（空白区切り）で、
/// "-" なら、どれも呼ばれない。"" なら、確かめない。
#[derive(Default)]
struct Scenario {
    name: &'static str,
    args: Vec<&'static str>,
    env: Vec<(&'static str, &'static str)>,
    code: i32,
    stdout: Vec<String>,
    stderr: Vec<String>,
    not_stdout: Vec<&'static str>,
    not_stderr: Vec<&'static str>,
    stdout_empty: bool,
    stderr_empty: bool,
    calls: &'static str,
}

fn sc(name: &'static str, args: &[&'static str], code: i32) -> Scenario {
    Scenario { name, args: args.to_vec(), code, ..Scenario::default() }
}

impl Scenario {
    fn env(mut self, k: &'static str, v: &'static str) -> Self {
        self.env.push((k, v));
        self
    }
    fn out(mut self, w: impl Into<String>) -> Self {
        self.stdout.push(w.into());
        self
    }
    fn err(mut self, w: impl Into<String>) -> Self {
        self.stderr.push(w.into());
        self
    }
    fn no_out(mut self, w: &'static str) -> Self {
        self.not_stdout.push(w);
        self
    }
    fn no_err(mut self, w: &'static str) -> Self {
        self.not_stderr.push(w);
        self
    }
    fn out_empty(mut self) -> Self {
        self.stdout_empty = true;
        self
    }
    fn err_empty(mut self) -> Self {
        self.stderr_empty = true;
        self
    }
    fn calls(mut self, calls: &'static str) -> Self {
        self.calls = calls;
        self
    }

    /// 結果 r と、呼ばれた葉の op calls を、期待と比べ、違いを problems に足す。
    fn check(&self, r: &Run, calls: &[&str], problems: &mut Vec<String>) {
        let mut bad = |m: String| problems.push(format!("{}: {m}\n  {r:?}", self.name));
        if r.code != self.code {
            bad(format!("終了コード = {}, want {}", r.code, self.code));
        }
        for w in &self.stdout {
            if !r.stdout.contains(w.as_str()) {
                bad(format!("stdout に {w:?} がない"));
            }
        }
        for w in &self.stderr {
            if !r.stderr.contains(w.as_str()) {
                bad(format!("stderr に {w:?} がない"));
            }
        }
        for w in &self.not_stdout {
            if r.stdout.contains(w) {
                bad(format!("stdout に {w:?} がある"));
            }
        }
        for w in &self.not_stderr {
            if r.stderr.contains(w) {
                bad(format!("stderr に {w:?} がある"));
            }
        }
        if self.stdout_empty && !r.stdout.is_empty() {
            bad("stdout が空でない".to_string());
        }
        if self.stderr_empty && !r.stderr.is_empty() {
            bad("stderr が空でない".to_string());
        }
        if self.calls == "-" && !calls.is_empty() {
            bad(format!("op を呼んだ: {calls:?}"));
        }
        if !self.calls.is_empty() && self.calls != "-" && calls.join(" ") != self.calls {
            bad(format!("呼んだ op = {calls:?}, want {}", self.calls));
        }
    }
}

fn assert_none(problems: Vec<String>) {
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn other(message: &str) -> hozo_runtime::Error {
    hozo_runtime::Error::other(std::io::Error::other(message.to_string()))
}

// ---- tool

/// tool の葉の op。config の値で振る舞いを変え、受け取った入力を覚える。
#[derive(Default)]
struct ToolLeaves {
    calls: RefCell<Vec<&'static str>>,
    check: RefCell<Option<tool::CheckInput>>,
}

fn notes(code: &str) -> Vec<tool::Note> {
    vec![tool::Note { code: code.to_string(), message: "m".to_string() }]
}

impl tool::Leaves for ToolLeaves {
    fn check(&self, in_: &tool::CheckInput) -> Result<tool::CheckResult, hozo_runtime::Error> {
        self.calls.borrow_mut().push("check");
        *self.check.borrow_mut() = Some(in_.clone());
        let config = in_.config.as_ref().map_or(String::new(), |c| c.0.clone());
        match config.as_str() {
            "x1" => return Err(tool::CheckFailed { notes: notes("T-1") }.into()),
            "x2" => return Err(tool::ConfigInvalid { file: tool::Path("x2".to_string()), notes: notes("CFG_REQ5"), hint: None }.into()),
            "x3" => {
                return Err(tool::ConfigInvalid { file: tool::Path("x3".to_string()), notes: Vec::new(), hint: Some("h".to_string()) }.into())
            }
            "x5" => return Err(fail::Crashed {}.into()),
            "x6" => return Err(other("boom")),
            "x7" => return Err(tool::Busy {}.into()),
            "x10" => return Err(fail::Busy {}.into()),
            "x9" => return Err(tool::Pending { reason: None }.into()),
            "x8" => return Err(demo::Tired {}.into()),
            _ => {}
        }
        let format = in_.format.as_ref().map_or("", |f| f.0.as_str());
        let message = format!("config={config} format={format} path={}", in_.search_path.as_deref().unwrap_or(""));
        Ok(tool::CheckResult { warnings: vec![tool::Note { code: "W".to_string(), message }] })
    }

    fn write(&self, in_: &tool::EmitInput, _: &tool::CheckResult) -> Result<tool::EmitResult, hozo_runtime::Error> {
        self.calls.borrow_mut().push("write");
        if in_.config.as_ref().is_some_and(|c| c.0 == "x4") {
            return Err(tool::UnknownName {}.into());
        }
        let written = in_.names.iter().map(|n| tool::Path(n.clone())).collect();
        let removed = if in_.dry_run == Some(true) { vec![tool::Path("dry".to_string())] } else { Vec::new() };
        Ok(tool::EmitResult { written, removed })
    }

    fn serve(&self, in_: &tool::ServeInput) -> Result<(), hozo_runtime::Error> {
        self.calls.borrow_mut().push("serve");
        if in_.log.as_ref().is_some_and(|l| l.0 == "x6") {
            return Err(other("boom"));
        }
        Ok(())
    }
}

fn run_tool(p: &dyn Presenter, args: &[&str], env: &[(&str, &str)]) -> (Run, Rc<ToolLeaves>) {
    let leaves = Rc::new(ToolLeaves::default());
    let ops = tool::Impl::new(leaves.clone());
    let r = invoke::<dyn tool::Ops>(tool::rust_cli::main, &ops, p, args, env);
    (r, leaves)
}

#[test]
fn tool_scenarios() {
    let prog = prog();
    let scenarios = vec![
        // 実行と表示
        sc("成功は present して 0", &["check", "--format", "json"], 0)
            .out("\"warnings\"")
            .out("config= format=json path=")
            .err_empty()
            .calls("check"),
        sc("--name=value", &["check", "--format=text"], 0).out("format=text"),
        sc("引数を持つ例外と @cli.exitCode", &["check", "--config", "x1"], 1).out_empty().err(
            "{\n  \"error\": \"tool.CheckFailed\",\n  \"value\": {\n    \"notes\": [\n      {\n        \"code\": \"T-1\",\n        \"message\": \"m\"\n      }\n    ]\n  }\n}\n",
        ),
        sc("引数が三つの例外（値のない省略可能な引数は、キーを省く）", &["check", "--config", "x2"], 2)
            .err("{\n  \"error\": \"tool.ConfigInvalid\",\n  \"value\": {\n    \"file\": \"x2\",\n    \"notes\": [\n")
            .err("\"CFG_REQ5\"")
            .no_err("\"hint\""),
        sc("値のある省略可能な引数（キーの並びは、宣言の引数の順）", &["check", "--config", "x3"], 2)
            .err("{\n  \"error\": \"tool.ConfigInvalid\",\n  \"value\": {\n    \"file\": \"x3\",\n    \"notes\": [],\n    \"hint\": \"h\"\n  }\n}\n"),
        sc("別の名前空間の例外（終了コードなし）", &["check", "--config", "x5"], 70).err("\"error\": \"fail.Crashed\""),
        sc("宣言にない誤り", &["check", "--config", "x6"], 70).err("{\n  \"error\": \"boom\"\n}\n"),
        sc("終了コードのない例外は 70", &["check", "--config", "x7"], 70).err("\"error\": \"tool.Busy\"").no_err("\"value\""),
        sc("別の名前空間の、同じ名前の例外（tool.Busy と別の impl Carried。終了コードは 5）", &["check", "--config", "x10"], 5).err("{\n  \"error\": \"fail.Busy\"\n}\n"),
        sc("省略可能な引数だけを持つ例外で、どれにも値がない（value は {}）", &["check", "--config", "x9"], 3)
            .err("{\n  \"error\": \"tool.Pending\",\n  \"value\": {}\n}\n"),
        sc("宣言にない例外は 70（表示は、例外の FQN）", &["check", "--config", "x8"], 70).err("{\n  \"error\": \"demo.Tired\"\n}\n"),
        sc("引数を持たない例外", &["emit", "--config", "x4"], 64)
            .out_empty()
            .err("\"error\": \"tool.UnknownName\"")
            .no_err("\"value\"")
            .calls("check write"),
        sc("配線の先の例外", &["emit", "--config", "x1"], 1).err("\"error\": \"tool.CheckFailed\"").calls("check"),
        sc("void の成功", &["serve"], 0).out_empty().err_empty().calls("serve"),
        sc("void の失敗", &["serve", "--log", "x6"], 70).err("\"error\": \"boom\""),
        // 引数の解釈
        sc("制約の違反は 64", &["check", "--format", "xml"], 64)
            .out_empty()
            .err(format!("{prog}: invalid input: format: pattern\n"))
            .no_err("usage:")
            .calls("-"),
        sc("知らないフラグ", &["check", "--bogus"], 64)
            .err(format!("{prog}: unknown flag --bogus\n\nusage: {prog} check"))
            .calls("-"),
        sc("値のないフラグ", &["check", "--config"], 64)
            .err("flag --config needs a value")
            .err(format!("usage: {prog} check"))
            .calls("-"),
        sc("コマンドがない", &[], 64)
            .out_empty()
            .err(format!(
                "usage: {prog} <command> [flags]\n\ncommands:\n  check   調べる。ファイルは書き出さない\n  emit    調べてから、 書き出す\n  serve   標準入出力で動き続ける\n"
            ))
            .calls("-"),
        sc("知らないコマンド", &["bogus"], 64)
            .err(format!("{prog}: unknown command \"bogus\"\n\nusage: {prog} <command> [flags]"))
            .calls("-"),
        sc("help", &["help"], 0).out(format!("usage: {prog} <command> [flags]")).out("  emit    ").err_empty().calls("-"),
        sc("--help", &["--help"], 0).out("commands:").err_empty().calls("-"),
        sc("-h", &["-h"], 0).out("commands:").err_empty().calls("-"),
        sc("コマンドの --help", &["emit", "--help"], 0).err_empty().calls("-").out(format!(
            "usage: {prog} emit [flags] [NAMES...]\n\n調べてから、 書き出す\n\narguments:\n  NAMES...   書き出す名前（一つもなければすべて）\n\nflags:\n  --config <Path>   設定ファイルの場所 (env: TOOL_CONFIG)\n  --dry-run         書き出さずに、予定だけを表示する\n"
        )),
        sc("環境変数だけのフィールドの使い方", &["check", "-h"], 0)
            .out("\nenvironment:\n  TOOL_PATH   探す場所\n")
            .out("--format <Format>   表示の形式")
            .err_empty()
            .calls("-"),
        sc("引数の後ろの -h", &["emit", "a", "-h"], 0).out(format!("usage: {prog} emit")).err_empty().calls("-"),
        sc("位置引数と boolean のフラグ", &["emit", "a", "b", "--dry-run"], 0)
            .out("\"a\"")
            .out("\"b\"")
            .out("\"dry\"")
            .calls("check write"),
        sc("boolean のフラグは値を取らない（後ろは位置引数）", &["emit", "--dry-run", "false"], 0).out("\"false\"").out("\"dry\""),
        sc("-- 以降は位置引数", &["emit", "--", "--dry-run", "-h"], 0).out("\"--dry-run\"").out("\"-h\"").no_out("\"dry\""),
        sc("-x は位置引数", &["emit", "-x", "-1"], 0).out("\"-x\"").out("\"-1\""),
        sc("boolean の =false", &["emit", "--dry-run=false", "x"], 0).out("\"x\"").no_out("\"dry\""),
        sc("boolean に読めない", &["emit", "--dry-run=maybe"], 64)
            .err("invalid value \"maybe\" for --dry-run: want boolean")
            .err(format!("usage: {prog} emit"))
            .calls("-"),
        sc("同じフラグが二度あれば後のもの", &["check", "--config", "a", "--config=b"], 0).out("config=b "),
        sc("環境変数が代わり", &["check"], 0)
            .env("TOOL_CONFIG", "fromenv")
            .env("TOOL_PATH", "p1")
            .out("config=fromenv ")
            .out("path=p1"),
        sc("フラグが環境変数より優先", &["check", "--config", "flag"], 0).env("TOOL_CONFIG", "fromenv").out("config=flag "),
        sc("空の環境変数は、ない", &["check"], 0).env("TOOL_CONFIG", "").env("TOOL_PATH", "").out("config= format= path=\""),
        sc("位置引数が多い（引数を取らないコマンド）", &["check", "x"], 64)
            .err("too many arguments: 1 given, at most 0 expected")
            .err(format!("usage: {prog} check"))
            .calls("-"),
        sc("位置引数が多い（void）", &["serve", "extra"], 64).err("too many arguments").calls("-"),
    ];
    let mut problems = Vec::new();
    for s in &scenarios {
        let env: Vec<(&str, &str)> = s.env.clone();
        let (r, leaves) = run_tool(&JsonPresenter, &s.args, &env);
        s.check(&r, &leaves.calls.borrow(), &mut problems);
    }
    assert_none(problems);
}

// ---- demo

/// demo の葉の op。受け取った入力を覚える。
#[derive(Default)]
struct DemoLeaves {
    calls: RefCell<Vec<&'static str>>,
    add: RefCell<Option<demo::AddInput>>,
    copy: RefCell<Option<demo::CopyInput>>,
    moved: RefCell<Option<demo::MoveInput>>,
}

impl demo::Leaves for DemoLeaves {
    /// 入力の数を一つに畳む: a + b + count*100 + (verbose ? 0.5 : 0) + len(label) + scale*1000。
    fn add(&self, in_: &demo::AddInput) -> Result<demo::Sum, hozo_runtime::Error> {
        self.calls.borrow_mut().push("add");
        *self.add.borrow_mut() = Some(in_.clone());
        match in_.a {
            99 => return Err(demo::Overflow {}.into()),
            98 => return Err(demo::Tired {}.into()),
            _ => {}
        }
        let mut t = in_.a as f64 + in_.count.0 as f64 * 100.0;
        t += in_.b.unwrap_or(0.0);
        if in_.verbose {
            t += 0.5;
        }
        t += in_.label.as_ref().map_or(0, String::len) as f64;
        t += in_.scale.unwrap_or(0.0) * 1000.0;
        Ok(demo::Sum { total: t })
    }

    fn copy(&self, in_: &demo::CopyInput) -> Result<String, hozo_runtime::Error> {
        self.calls.borrow_mut().push("copy");
        *self.copy.borrow_mut() = Some(in_.clone());
        Ok("copied".to_string())
    }

    fn move_(&self, in_: &demo::MoveInput) -> Result<String, hozo_runtime::Error> {
        self.calls.borrow_mut().push("move");
        *self.moved.borrow_mut() = Some(in_.clone());
        Ok("moved".to_string())
    }

    fn ping(&self) -> Result<(), hozo_runtime::Error> {
        self.calls.borrow_mut().push("ping");
        Ok(())
    }
}

fn run_demo(args: &[&str], env: &[(&str, &str)]) -> (Run, Rc<DemoLeaves>) {
    let leaves = Rc::new(DemoLeaves::default());
    let ops = demo::Impl::new(leaves.clone());
    let r = invoke::<dyn demo::Ops>(demo::rust_cli::main, &ops, &JsonPresenter, args, env);
    (r, leaves)
}

#[test]
fn demo_scenarios() {
    let prog = prog();
    let scenarios = vec![
        sc("int と float と補う値", &["add", "1", "2.5", "--verbose", "--mode", "m"], 0).out("\"total\": 104.0"),
        sc("scalar のフラグと =false", &["add", "1", "--verbose=false", "--count", "3", "--mode", "m"], 0).out("\"total\": 301.0"),
        sc("負の数の位置引数", &["add", "-5", "--verbose", "--mode", "m"], 0).out("\"total\": 95.5"),
        sc("値を取らないフラグの後ろは位置引数", &["add", "--verbose", "7", "--mode", "m"], 0).out("\"total\": 107.5"),
        sc("どちらもないフラグは零値", &["add", "1", "--mode", "m"], 0).out("\"total\": 101.0").err_empty(),
        sc("scalar の制約", &["add", "1", "--mode", "m", "--count", "-1"], 64).err("invalid input: count: min").calls("-"),
        sc("int に読めない位置引数", &["add", "x", "--mode", "m"], 64)
            .err("invalid value \"x\" for A: want int")
            .err(format!("usage: {prog} add"))
            .calls("-"),
        sc("int に読めないフラグ", &["add", "1", "--mode", "m", "--count", "1.5"], 64)
            .err("invalid value \"1.5\" for --count: want int")
            .calls("-"),
        sc("float に読めない位置引数", &["add", "1", "y", "--mode", "m"], 64).err("invalid value \"y\" for B: want float").calls("-"),
        sc("必須の位置引数がない", &["add", "--mode", "m"], 64)
            .out_empty()
            .err(format!("{prog}: missing required argument A\n\nusage: {prog} add"))
            .calls("-"),
        sc("必須のフラグがない", &["add", "1"], 64)
            .err("missing required flag --mode")
            .err(format!("usage: {prog} add"))
            .calls("-"),
        sc("位置引数が多い", &["add", "1", "2", "3", "--mode", "m"], 64).err("too many arguments: 3 given, at most 2 expected"),
        sc("環境変数だけの float", &["add", "1", "--verbose", "--mode", "m"], 0).env("DEMO_SCALE", "2").out("\"total\": 2101.5"),
        sc("環境変数を読めない", &["add", "1", "--mode", "m"], 64)
            .env("DEMO_SCALE", "z")
            .err("invalid value \"z\" for DEMO_SCALE: want float")
            .calls("-"),
        sc("フラグの代わりの環境変数", &["add", "1", "--verbose", "--mode", "m"], 0).env("DEMO_LABEL", "abc").out("\"total\": 104.5"),
        sc("フラグが環境変数より優先", &["add", "1", "--verbose", "--mode", "m", "--label", "a"], 0)
            .env("DEMO_LABEL", "abc")
            .out("\"total\": 102.5"),
        sc("@cli.exitCode の終了コード", &["add", "99", "--mode", "m"], 5).out_empty().err("\"error\": \"demo.Overflow\""),
        sc("終了コードのない例外", &["add", "98", "--mode", "m"], 70).err("\"error\": \"demo.Tired\""),
        sc("コマンドの使い方", &["add", "--help"], 0).err_empty().calls("-").out(format!(
            "usage: {prog} add [flags] A [B]\n\n足す\n\narguments:\n  A   左 (required)\n  B   右\n\nflags:\n  --count <Count>    回数 (default: 1)\n  --verbose          詳しく\n  --label <string>   名札 (env: DEMO_LABEL)\n  --mode <string>    動かし方 (required)\n\nenvironment:\n  DEMO_SCALE   倍率\n  tag          札（環境変数 tag） (default: none)\n"
        )),
        sc("引数のない void", &["ping"], 0).out_empty().err_empty().calls("ping"),
        sc("引数のないコマンドに位置引数", &["ping", "x"], 64).err("too many arguments: 1 given, at most 0 expected").calls("-"),
        sc("引数のないコマンドにフラグ", &["ping", "--x"], 64).err("unknown flag --x").calls("-"),
        sc("引数のないコマンドの使い方", &["ping", "--help"], 0).out(format!("usage: {prog} ping\n\n何もしない\n")).err_empty().calls("-"),
        sc("never を返す op", &["quit"], 5).out_empty().err("\"error\": \"demo.Overflow\""),
        sc("全体の使い方（説明のないコマンド）", &["help"], 0)
            .out("commands:\n  add    足す\n  copy\n  move   動かす（op の名前 move は、Rust の予約語）\n  ping   何もしない\n  quit   いつも失敗する\n")
            .err_empty()
            .calls("-"),
        sc("環境変数を代わりに持つ必須の位置引数がない", &["copy"], 64).err("missing required argument FROM").calls("-"),
        sc("scalar を元にした scalar の制約", &["copy", "a", "--steps", "-2"], 64).err("invalid input: steps: min").calls("-"),
        sc("環境変数の boolean を読めない", &["copy", "a"], 64)
            .env("DEMO_FORCE", "perhaps")
            .err("invalid value \"perhaps\" for DEMO_FORCE: want boolean")
            .calls("-"),
        sc("copy の使い方", &["copy", "-h"], 0).err_empty().calls("-").out(format!(
            "usage: {prog} copy [flags] FROM [TO...]\n\narguments:\n  FROM    元 (required, env: DEMO_FROM)\n  TO...   先\n\nflags:\n  --steps <Steps>   (env: DEMO_STEPS)\n  --ratio <Ratio>   (default: 0.5)\n  --force           (env: DEMO_FORCE)\n  --offset <int>    (default: -1)\n"
        )),
        sc("必須の、残りを受け取る位置引数がない", &["move", "a", "b"], 64)
            .err("missing required argument REST")
            .err(format!("usage: {prog} move"))
            .calls("-"),
        sc("move の使い方（位置の順）", &["move", "-h"], 0).err_empty().calls("-").out(format!(
            "usage: {prog} move [flags] [FROM] [TO] REST...\n\n動かす（op の名前 move は、Rust の予約語）\n\narguments:\n  FROM      元\n  TO        先\n  REST...   残り (required, env: DEMO_REST)\n\nflags:\n  --keep             (default: true)\n  --suffix <Name>    (default: ~)\n  --weight <float>   (default: 2)\n"
        )),
    ];
    let mut problems = Vec::new();
    for s in &scenarios {
        let (r, leaves) = run_demo(&s.args, &s.env);
        s.check(&r, &leaves.calls.borrow(), &mut problems);
    }
    assert_none(problems);
}

/// 値が与えられなかったときの三つの扱いと、名前を省いたフラグと環境変数: @cli.default のフィールドはその値、どちらもないフィールドは零値
/// （省略可能なら None）。名前を省いた @cli.flag は --<フィールドの名前>、@cli.env は、フィールドの名前の環境変数。
#[test]
fn add_input() {
    let base = demo::AddInput {
        a: 1,
        b: None,
        count: demo::Count(1),
        verbose: false,
        label: None,
        scale: None,
        mode: "m".to_string(),
        tag: "none".to_string(),
    };
    let cases: Vec<(&str, Vec<&str>, Vec<(&str, &str)>, demo::AddInput)> = vec![
        ("与えられなかったフィールド", vec!["add", "1", "--mode", "m"], vec![], base.clone()),
        (
            "すべて与える",
            vec!["add", "1", "2", "--count=7", "--verbose", "--label", "l", "--mode", "m"],
            vec![("DEMO_SCALE", "2"), ("tag", "t")],
            demo::AddInput {
                b: Some(2.0),
                count: demo::Count(7),
                verbose: true,
                label: Some("l".to_string()),
                scale: Some(2.0),
                tag: "t".to_string(),
                ..base.clone()
            },
        ),
        ("空の環境変数は、ない（補う値になる）", vec!["add", "1", "--mode", "m"], vec![("tag", ""), ("DEMO_SCALE", "")], base.clone()),
    ];
    for (name, args, env, want) in cases {
        let (r, leaves) = run_demo(&args, &env);
        assert!(r.code == 0 && r.stderr.is_empty(), "{name}: {r:?}");
        assert_eq!(leaves.add.borrow().as_ref(), Some(&want), "{name}");
    }
}

fn names(v: &[&str]) -> Vec<demo::Name> {
    v.iter().map(|s| demo::Name(s.to_string())).collect()
}

/// 値の読み方と、位置引数の当て方: scalar は元の型で読んでから scalar の型にし、array は残りすべて。与えられなかったフィールドは、
/// @cli.default の値か、零値。
#[test]
fn copy_input() {
    let base = demo::CopyInput {
        from: demo::Name("a".to_string()),
        steps: None,
        ratio: demo::Ratio(0.5),
        force: None,
        offset: -1,
        to: Vec::new(),
    };
    let steps = |n: i64| Some(demo::Steps(demo::Count(n)));
    let cases: Vec<(&str, Vec<&str>, Vec<(&str, &str)>, demo::CopyInput)> = vec![
        (
            "位置引数とフラグ",
            vec!["copy", "a", "b", "c", "--steps", "3", "--ratio=2", "--force", "--offset", "-4"],
            vec![],
            demo::CopyInput {
                steps: steps(3),
                ratio: demo::Ratio(2.0),
                force: Some(demo::Flag(true)),
                offset: -4,
                to: names(&["b", "c"]),
                ..base.clone()
            },
        ),
        ("補う値と、0 個の array", vec!["copy", "a"], vec![], base.clone()),
        (
            "環境変数",
            vec!["copy"],
            vec![("DEMO_FROM", "e"), ("DEMO_STEPS", "7"), ("DEMO_FORCE", "false")],
            demo::CopyInput { from: demo::Name("e".to_string()), steps: steps(7), force: Some(demo::Flag(false)), ..base.clone() },
        ),
        (
            "位置引数が環境変数より優先",
            vec!["copy", "a", "b"],
            vec![("DEMO_FROM", "e")],
            demo::CopyInput { to: names(&["b"]), ..base.clone() },
        ),
    ];
    for (name, args, env, want) in cases {
        let (r, leaves) = run_demo(&args, &env);
        assert!(r.code == 0 && r.stdout == "\"copied\"\n" && r.stderr.is_empty(), "{name}: {r:?}");
        assert_eq!(leaves.copy.borrow().as_ref(), Some(&want), "{name}");
    }
}

/// 位置（@cli.arg の引数で決まり、フィールドの宣言の順ではない）と、残りを受け取る array の @cli.required（位置引数が一つは要る。
/// 環境変数が代わりなら、その一つだけが要素）と、型の違う補う値（真偽値、scalar の文字列、int のリテラルを float に）。
#[test]
fn move_input() {
    let name = |s: &str| demo::Name(s.to_string());
    let rest = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let base = demo::MoveInput { rest: rest(&["c", "d"]), to: name("b"), from: name("a"), keep: true, suffix: name("~"), weight: 2.0 };
    let cases: Vec<(&str, Vec<&str>, Vec<(&str, &str)>, demo::MoveInput)> = vec![
        ("位置の順と、補う値", vec!["move", "a", "b", "c", "d"], vec![], base.clone()),
        (
            "フラグが補う値より優先",
            vec!["move", "a", "b", "c", "--keep=false", "--suffix", ".bak", "--weight", "1.5"],
            vec![],
            demo::MoveInput { rest: rest(&["c"]), keep: false, suffix: name(".bak"), weight: 1.5, ..base.clone() },
        ),
        ("残りの代わりの環境変数", vec!["move", "a", "b"], vec![("DEMO_REST", "r")], demo::MoveInput { rest: rest(&["r"]), ..base.clone() }),
        (
            "足りない位置引数は零値",
            vec!["move", "a"],
            vec![("DEMO_REST", "r")],
            demo::MoveInput { rest: rest(&["r"]), to: name(""), ..base.clone() },
        ),
        (
            "位置引数が環境変数より優先",
            vec!["move", "a", "b", "c"],
            vec![("DEMO_REST", "r")],
            demo::MoveInput { rest: rest(&["c"]), ..base.clone() },
        ),
    ];
    for (label, args, env, want) in cases {
        let (r, leaves) = run_demo(&args, &env);
        assert!(r.code == 0 && r.stdout == "\"moved\"\n" && r.stderr.is_empty(), "{label}: {r:?}");
        assert_eq!(leaves.moved.borrow().as_ref(), Some(&want), "{label}");
    }
}

// ---- bare

#[derive(Default)]
struct BareLeaves {
    calls: RefCell<usize>,
}

impl bare::Leaves for BareLeaves {
    fn noop(&self) -> Result<(), hozo_runtime::Error> {
        *self.calls.borrow_mut() += 1;
        Ok(())
    }
}

/// 入力も例外も持たないコマンドだけの名前空間でも、引数の解釈は同じ（位置引数とフラグは誤り、--help と -h は使い方）。
#[test]
fn bare_commands() {
    let prog = prog();
    let usage = format!("usage: {prog} noop\n\n何もしない\n");
    for (args, code, calls, help, want) in [
        (vec!["noop"], 0, 1, false, String::new()),
        (vec!["noop", "x"], 64, 0, false, "too many arguments: 1 given, at most 0 expected".to_string()),
        (vec!["noop", "--x"], 64, 0, false, "unknown flag --x".to_string()),
        (vec!["noop", "-h"], 0, 0, true, usage.clone()),
        (vec!["noop", "--help"], 0, 0, true, usage.clone()),
    ] {
        let leaves = Rc::new(BareLeaves::default());
        let ops = bare::Impl::new(leaves.clone());
        let r = invoke::<dyn bare::Ops>(bare::rust_cli::main, &ops, &JsonPresenter, &args, &[]);
        let ok = r.code == code
            && *leaves.calls.borrow() == calls
            && (r.stdout.clone() + &r.stderr).contains(&want)
            && (!help || r.stderr.is_empty());
        assert!(ok, "{args:?}: {r:?} calls={}", leaves.calls.borrow());
    }
}

// ---- plain

#[derive(Default)]
struct PlainLeaves {
    calls: RefCell<Vec<String>>,
}

impl plain::Leaves for PlainLeaves {
    fn echo(&self, in_: &plain::EchoInput) -> Result<String, hozo_runtime::Error> {
        self.calls.borrow_mut().push(format!("echo {}", in_.times));
        Ok(format!("echo {}", in_.times))
    }

    fn empty(&self, _: &plain::EmptyInput) -> Result<String, hozo_runtime::Error> {
        self.calls.borrow_mut().push("empty".to_string());
        Ok("empty".to_string())
    }
}

/// rust-valid を並べない単位: 制約（@valid.min(1)）を持つ入力も、確かめずに op を呼ぶ（決定 RUSTCLI_ADR10）。フィールドを持たない入力。
#[test]
fn plain_without_validation() {
    for (args, out) in [(vec!["echo", "--times", "0"], "\"echo 0\"\n"), (vec!["echo"], "\"echo 1\"\n"), (vec!["empty"], "\"empty\"\n")] {
        let leaves = Rc::new(PlainLeaves::default());
        let ops = plain::Impl::new(leaves.clone());
        let r = invoke::<dyn plain::Ops>(plain::rust_cli::main, &ops, &JsonPresenter, &args, &[]);
        assert!(r.code == 0 && r.stdout == out && r.stderr.is_empty(), "{args:?}: {r:?}");
        assert_eq!(leaves.calls.borrow().len(), 1, "{args:?}");
    }
    let leaves = Rc::new(PlainLeaves::default());
    let ops = plain::Impl::new(leaves.clone());
    let r = invoke::<dyn plain::Ops>(plain::rust_cli::main, &ops, &JsonPresenter, &["empty", "x"], &[]);
    assert!(r.code == 64 && r.stderr.contains("too many arguments: 1 given, at most 0 expected"), "{r:?}");
    assert!(leaves.calls.borrow().is_empty());
}

// ---- 表示

/// 呼ばれ方を覚える Presenter。fail があれば、それを返す。
#[derive(Default)]
struct Recorder {
    fail: Option<&'static str>,
    seen: RefCell<Seen>,
}

#[derive(Default, Debug)]
struct Seen {
    command: String,
    input: Option<String>,
    result: Option<String>,
    config: Option<Option<tool::Path>>,
    serve_input: bool,
    failure: Option<(Option<&'static str>, Option<String>, String, Option<tool::ConfigInvalid>)>,
}

impl Presenter for Recorder {
    fn present(&self, w: &mut dyn std::io::Write, command: &str, input: Option<&dyn Shown>, result: Option<&dyn Shown>) -> std::io::Result<()> {
        let mut seen = self.seen.borrow_mut();
        seen.command = command.to_string();
        seen.input = input.map(|v| v.to_json().unwrap());
        seen.result = result.map(|v| v.to_json().unwrap());
        seen.config = input.and_then(|v| v.as_any().downcast_ref::<tool::CheckInput>()).map(|i| i.config.clone());
        seen.serve_input = input.is_some_and(|v| v.as_any().downcast_ref::<tool::ServeInput>().is_some());
        write!(w, "presented")?;
        self.fail.map_or(Ok(()), |m| Err(std::io::Error::other(m)))
    }

    fn present_error(&self, w: &mut dyn std::io::Write, command: &str, input: Option<&dyn Shown>, failure: &Failure<'_>) -> std::io::Result<()> {
        let mut seen = self.seen.borrow_mut();
        seen.command = command.to_string();
        seen.input = input.map(|v| v.to_json().unwrap());
        let invalid = failure.error.downcast_ref::<tool::ConfigInvalid>().cloned();
        seen.failure = Some((failure.name, failure.value.clone(), failure.error.to_string(), invalid));
        write!(w, "failed")?;
        self.fail.map_or(Ok(()), |m| Err(std::io::Error::other(m)))
    }
}

/// cli.contracts.Run.Outcome と Requirement.RUSTCLI_REQ4: present は標準出力と、コマンドの名前、入力、結果を受け取る。present_error は標準エラーと
/// Failure（例外の FQN、運ぶ値の JSON、op が返した誤りそのもの）を受け取る。present / present_error 自体の失敗は、標準エラーに出して 70。
/// 環境変数を見ない関数を渡せば、環境変数を見ない。
#[test]
fn presenter() {
    let prog = prog();
    // 成功
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["check", "--config", "c"], &[]);
    assert!(r.code == 0 && r.stdout == "presented" && r.stderr.is_empty(), "成功: {r:?}");
    {
        let seen = rec.seen.borrow();
        assert_eq!(seen.command, "check");
        assert_eq!(seen.config, Some(Some(tool::Path("c".to_string()))), "{seen:?}");
        assert!(seen.input.as_deref().is_some_and(|i| i.contains("\"config\": \"c\"")), "{seen:?}");
        assert!(seen.result.as_deref().is_some_and(|i| i.starts_with("{\n  \"warnings\": [")), "{seen:?}");
    }
    // void の op の result は None
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["serve"], &[]);
    {
        let seen = rec.seen.borrow();
        assert!(r.code == 0 && seen.result.is_none() && seen.command == "serve" && seen.serve_input, "void: {r:?} {seen:?}");
    }
    // 例外: Failure の name、value、error
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["check", "--config", "x2"], &[]);
    assert!(r.code == 2 && r.stdout.is_empty() && r.stderr == "failed", "例外: {r:?}");
    {
        let seen = rec.seen.borrow();
        let (name, value, error, invalid) = seen.failure.clone().expect("present_error が呼ばれていない");
        assert_eq!(name, Some("tool.ConfigInvalid"));
        assert_eq!(
            value.as_deref(),
            Some("{\n  \"file\": \"x2\",\n  \"notes\": [\n    {\n      \"code\": \"CFG_REQ5\",\n      \"message\": \"m\"\n    }\n  ]\n}")
        );
        assert_eq!(error, "tool.ConfigInvalid");
        let invalid = invalid.expect("error から、例外の値を取り出せない");
        assert!(invalid.file.0 == "x2" && invalid.hint.is_none(), "{invalid:?}");
    }
    // 引数を持たない例外の value は None。宣言にない誤りは name も value も None
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["check", "--config", "x7"], &[]);
    {
        let seen = rec.seen.borrow();
        let (name, value, _, _) = seen.failure.clone().unwrap();
        assert!(r.code == 70 && name == Some("tool.Busy") && value.is_none(), "引数を持たない例外: {r:?} {seen:?}");
    }
    // 引数を持つ例外は、書いたキーが一つもなくても、value は {}（Requirement.RUSTCLI_REQ4）
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["check", "--config", "x9"], &[]);
    {
        let seen = rec.seen.borrow();
        let (name, value, _, _) = seen.failure.clone().unwrap();
        assert!(r.code == 3 && name == Some("tool.Pending") && value.as_deref() == Some("{}"), "値のない省略可能な引数だけの例外: {r:?} {seen:?}");
    }
    let rec = Recorder::default();
    let (r, _) = run_tool(&rec, &["check", "--config", "x6"], &[]);
    {
        let seen = rec.seen.borrow();
        let (name, value, error, _) = seen.failure.clone().unwrap();
        assert!(r.code == 70 && name.is_none() && value.is_none() && error == "boom", "宣言にない誤り: {r:?} {seen:?}");
    }
    // present / present_error 自体の失敗は 70
    let rec = Recorder { fail: Some("disk full"), ..Recorder::default() };
    let (r, _) = run_tool(&rec, &["check"], &[]);
    assert!(r.code == 70 && r.stderr == format!("{prog}: disk full\n"), "present の失敗: {r:?}");
    let rec = Recorder { fail: Some("disk full"), ..Recorder::default() };
    let (r, _) = run_tool(&rec, &["check", "--config", "x1"], &[]);
    assert!(r.code == 70 && r.stderr == format!("failed{prog}: disk full\n"), "present_error の失敗: {r:?}");
    // 環境変数を見ない
    let (r, leaves) = run_tool(&JsonPresenter, &["check"], &[]);
    assert!(r.code == 0 && r.stdout.contains("config= "), "{r:?}");
    assert_eq!(leaves.check.borrow().as_ref().map(|c| c.config.clone()), Some(None));
}

/// cli.contracts.Run.Outcome の既定の表示と、Requirement.RUSTCLI_REQ4 の JsonPresenter の形。
#[test]
fn json_presenter() {
    let p = JsonPresenter;
    let mut b = Vec::new();
    let result = tool::EmitResult { written: vec![tool::Path("a".to_string())], removed: Vec::new() };
    p.present(&mut b, "emit", None, Some(&result)).unwrap();
    assert_eq!(String::from_utf8(b).unwrap(), "{\n  \"written\": [\n    \"a\"\n  ],\n  \"removed\": []\n}\n");
    let mut b = Vec::new();
    p.present(&mut b, "serve", None, None).unwrap();
    assert!(b.is_empty());
    let thrown: hozo_runtime::Error = tool::Busy {}.into();
    let boom = other("boom");
    for (want, failure) in [
        (
            "{\n  \"error\": \"tool.CheckFailed\",\n  \"value\": {\n    \"notes\": []\n  }\n}\n",
            Failure { name: Some("tool.CheckFailed"), value: Some("{\n  \"notes\": []\n}".to_string()), error: &thrown },
        ),
        (
            "{\n  \"error\": \"tool.ConfigInvalid\",\n  \"value\": {\n    \"file\": \"f\",\n    \"hint\": \"h\"\n  }\n}\n",
            Failure { name: Some("tool.ConfigInvalid"), value: Some("{\n  \"file\": \"f\",\n  \"hint\": \"h\"\n}".to_string()), error: &thrown },
        ),
        ("{\n  \"error\": \"tool.UnknownName\"\n}\n", Failure { name: Some("tool.UnknownName"), value: None, error: &thrown }),
        ("{\n  \"error\": \"boom\"\n}\n", Failure { name: None, value: None, error: &boom }),
    ] {
        let mut b = Vec::new();
        p.present_error(&mut b, "check", None, &failure).unwrap();
        assert_eq!(String::from_utf8(b).unwrap(), want);
    }
}
