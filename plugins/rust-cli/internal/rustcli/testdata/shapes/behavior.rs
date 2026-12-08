//! 入力 shapes の出力を動かすテスト（plugins/rust-cli の要求のテスト（requirements_test.go の behave）が、基底 rust、rust-valid、rust-cli の
//! 出力を組んだクレートの tests/ に置く）。人が書く。shapea と shapeb の rust_cli.rs の main とコマンドごとの関数は、同じテキスト
//! （requirements_test.go の sameShape）。ここでは、型の違いが、実行時に出ることを確かめる（docs/testing.md「プラグインの統合テスト」の「型に依らない
//! 形の確かめ」）: 値を取らないフラグか、残りの位置引数か、省略可能か、文字列の読み方（int / float / scalar）、補う値の型、入力が
//! Validate を持つか、例外が引数を持つか。usage は、--help の終わり方（終了コード 0、op を呼ばない、標準エラーが空。決定 CLI_ADR5）も
//! 確かめる。順に頼る点は、usage の説明。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::cli::JsonPresenter;
use rusttest_crate::{shapea, shapeb};

#[derive(Debug)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

type Main<O> = fn(&O, &dyn hozo_runtime::cli::Presenter, &[String], &dyn Fn(&str) -> Option<String>, &mut dyn std::io::Write, &mut dyn std::io::Write) -> i32;

fn invoke<O: ?Sized>(main: Main<O>, ops: &O, args: &[&str], env: &[(&str, &str)]) -> Run {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let env: Vec<(String, String)> = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let lookup = move |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main(ops, &JsonPresenter, &args, &lookup, &mut out, &mut err);
    Run { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() }
}

#[derive(Default)]
struct ALeaves {
    got: RefCell<Option<shapea::RunInput>>,
}

impl shapea::Leaves for ALeaves {
    fn run(&self, in_: &shapea::RunInput) -> Result<shapea::Note, hozo_runtime::Error> {
        *self.got.borrow_mut() = Some(in_.clone());
        match in_.first.as_str() {
            "broken" => Err(shapea::Broken {}.into()),
            "lost" => Err(shapea::Lost {}.into()),
            _ => Ok(shapea::Note { text: "a".to_string() }),
        }
    }
}

#[derive(Default)]
struct BLeaves {
    got: RefCell<Option<shapeb::RunInput>>,
}

impl shapeb::Leaves for BLeaves {
    fn run(&self, in_: &shapeb::RunInput) -> Result<Option<shapeb::Note>, hozo_runtime::Error> {
        *self.got.borrow_mut() = Some(in_.clone());
        match in_.first {
            3 => Err(shapeb::Broken { value: shapeb::Note { text: "why".to_string() } }.into()),
            4 => Err(shapeb::Lost {}.into()),
            5 => Ok(None),
            _ => Ok(Some(shapeb::Note { text: "b".to_string() })),
        }
    }
}

/// 必須の環境変数だけを持つ環境。
const HOME: &[(&str, &str)] = &[("SHAPE_HOME", "hh")];

fn run_a(env: &[(&str, &str)], args: &[&str]) -> (Run, Option<shapea::RunInput>) {
    let leaves = Rc::new(ALeaves::default());
    let ops = shapea::Impl::new(leaves.clone());
    let r = invoke::<dyn shapea::Ops>(shapea::rust_cli::main, &ops, args, env);
    let got = leaves.got.borrow().clone();
    (r, got)
}

fn run_b(env: &[(&str, &str)], args: &[&str]) -> (Run, Option<shapeb::RunInput>) {
    let leaves = Rc::new(BLeaves::default());
    let ops = shapeb::Impl::new(leaves.clone());
    let r = invoke::<dyn shapeb::Ops>(shapeb::rust_cli::main, &ops, args, env);
    let got = leaves.got.borrow().clone();
    (r, got)
}

fn names(v: &[&str]) -> Vec<shapeb::Name> {
    v.iter().map(|s| shapeb::Name(s.to_string())).collect()
}

/// 同じ引数の並びを、二つのコマンドに渡す: 読み方の違いは、値の型だけから来る。
#[test]
fn same_arguments() {
    // 文字列のフィールドと、int / scalar / 省略可能のフィールド。補う値 1 は、int にも、float の scalar にもなる
    let (r, a) = run_a(HOME, &["run", "--name", "nn", "5", "rr"]);
    let want = shapea::RunInput {
        name: "nn".to_string(),
        level: 1,
        on: None,
        first: "5".to_string(),
        rest: "rr".to_string(),
        home: "hh".to_string(),
        size: None,
    };
    assert!(r.code == 0 && r.stderr.is_empty(), "shapea: {r:?}");
    assert_eq!(a, Some(want));
    let (r, b) = run_b(HOME, &["run", "--name", "nn", "6", "rr"]);
    let want = shapeb::RunInput {
        name: Some(shapeb::Name("nn".to_string())),
        level: shapeb::Level(1.0),
        on: false,
        first: 6,
        rest: names(&["rr"]),
        home: shapeb::Name("hh".to_string()),
        size: 0.0,
    };
    assert!(r.code == 0 && r.stderr.is_empty(), "shapeb: {r:?}");
    assert_eq!(b, Some(want));

    // --on: 値の型が文字列（の省略可能）なら値を取り、真偽値なら取らない
    let (r, a) = run_a(HOME, &["run", "--on", "5", "6"]);
    let a = a.expect("shapea の --on: op を呼んでいない");
    assert!(r.code == 0 && a.on.as_deref() == Some("5") && a.first == "6", "shapea の --on: {r:?} {a:?}");
    let (r, b) = run_b(HOME, &["run", "--on", "5", "66"]);
    let b = b.expect("shapeb の --on: op を呼んでいない");
    assert!(r.code == 0 && b.on && b.first == 5 && b.rest == names(&["66"]), "shapeb の --on: {r:?} {b:?}");
    let (r, a) = run_a(HOME, &["run", "5", "--on"]);
    assert!(r.code == 64 && r.stderr.contains("flag --on needs a value") && a.is_none(), "shapea の、値のない --on: {r:?}");
    let (r, b) = run_b(HOME, &["run", "6", "--on"]);
    assert!(r.code == 0 && b.is_some_and(|b| b.on), "shapeb の、値のない --on: {r:?}");

    // 位置 2: 値の型が Vec なら残りすべて、そうでなければ一つだけ（多ければ誤り）
    let (r, a) = run_a(HOME, &["run", "5", "rr", "ss"]);
    assert!(r.code == 64 && r.stderr.contains("too many arguments: 3 given, at most 2 expected") && a.is_none(), "shapea: {r:?}");
    let (r, b) = run_b(HOME, &["run", "6", "rr", "ss"]);
    assert!(r.code == 0 && b.is_some_and(|b| b.rest == names(&["rr", "ss"])), "shapeb: {r:?}");

    // 位置 1: 値の型が文字列ならそのまま、int なら読む
    let (r, a) = run_a(HOME, &["run", "x"]);
    assert!(r.code == 0 && a.is_some_and(|a| a.first == "x"), "shapea の、数でない位置引数: {r:?}");
    let (r, b) = run_b(HOME, &["run", "x"]);
    assert!(r.code == 64 && r.stderr.contains("invalid value \"x\" for FIRST: want int") && b.is_none(), "shapeb: {r:?}");

    // 名前を省いた @cli.flag と @cli.env（どちらも size）: 値の型が int の省略可能か、float か
    let (r, a) = run_a(&[("SHAPE_HOME", "hh"), ("size", "7")], &["run", "5"]);
    assert!(r.code == 0 && a.is_some_and(|a| a.size == Some(7)), "shapea の環境変数 size: {r:?}");
    let (r, _) = run_a(HOME, &["run", "5", "--size", "1.5"]);
    assert!(r.code == 64 && r.stderr.contains("invalid value \"1.5\" for --size: want int"), "shapea の --size 1.5: {r:?}");
    let (r, b) = run_b(HOME, &["run", "6", "--size", "1.5"]);
    assert!(r.code == 0 && b.is_some_and(|b| b.size == 1.5), "shapeb の --size 1.5: {r:?}");
    // 与えられなかった省略可能なフィールドは None、省略可能でないフィールドは零値
    let (_, a) = run_a(HOME, &["run", "5"]);
    assert!(a.is_some_and(|a| a.size.is_none() && a.on.is_none() && a.rest.is_empty()), "shapea の、与えられなかったフィールド");
    let (_, b) = run_b(HOME, &["run", "6"]);
    assert!(b.is_some_and(|b| b.size == 0.0 && b.name.is_none() && b.rest.is_empty() && !b.on), "shapeb の、与えられなかったフィールド");
}

/// @cli.required の扱いは、型によらない（どちらも、なければ 64）。
#[test]
fn required() {
    let (r, a) = run_a(HOME, &["run"]);
    assert!(r.code == 64 && r.stderr.contains("missing required argument FIRST") && a.is_none(), "shapea: {r:?}");
    let (r, b) = run_b(HOME, &["run"]);
    assert!(r.code == 64 && r.stderr.contains("missing required argument FIRST") && b.is_none(), "shapeb: {r:?}");
    let (r, a) = run_a(&[], &["run", "5"]);
    assert!(r.code == 64 && r.stderr.contains("missing required environment variable SHAPE_HOME") && a.is_none(), "shapea: {r:?}");
    let (r, b) = run_b(&[], &["run", "6"]);
    assert!(r.code == 64 && r.stderr.contains("missing required environment variable SHAPE_HOME") && b.is_none(), "shapeb: {r:?}");
}

/// どちらのコマンドも、同じ validate_input! を呼ぶ。入力が Validate を持つ shapeb だけが、違反を 64 にする。
#[test]
fn validate() {
    let (r, a) = run_a(HOME, &["run", "5", "--name", "n"]);
    assert!(r.code == 0 && r.stderr.is_empty() && a.is_some(), "shapea（Validate を持たない）: {r:?}");
    let (r, b) = run_b(HOME, &["run", "6", "--name", "n"]);
    assert!(
        r.code == 64 && r.stderr.contains("invalid input: name: length") && !r.stderr.contains("usage:") && b.is_none(),
        "shapeb（Validate を持つ）: {r:?}"
    );
    // 環境変数から読んだ値も、array の要素も確かめる
    let (r, _) = run_b(&[("SHAPE_HOME", "h")], &["run", "6", "ok", "x"]);
    assert!(r.code == 64 && r.stderr.contains("rest[1]: length") && r.stderr.contains("home: length"), "shapeb: {r:?}");
}

/// 例外ごとの行は同じ形。引数を持つかどうか（表示に value を出すか）は、例外ごとの関数が決める。value は、引数の名前をキーにした
/// オブジェクトで、引数の名前が value でも、同じ（value の中の、キー value）。省略可能な戻り値に値がなければ null。
#[test]
fn thrown() {
    let (r, _) = run_a(HOME, &["run", "broken"]);
    assert!(r.code == 3 && r.stdout.is_empty() && r.stderr == "{\n  \"error\": \"shapea.Broken\"\n}\n", "shapea.Broken: {r:?}");
    let (r, _) = run_b(HOME, &["run", "3"]);
    let want = "{\n  \"error\": \"shapeb.Broken\",\n  \"value\": {\n    \"value\": {\n      \"text\": \"why\"\n    }\n  }\n}\n";
    assert!(r.code == 3 && r.stdout.is_empty() && r.stderr == want, "shapeb.Broken: {r:?}");
    let (r, _) = run_a(HOME, &["run", "lost"]);
    assert!(r.code == 70 && r.stderr.contains("\"error\": \"shapea.Lost\""), "shapea.Lost: {r:?}");
    let (r, _) = run_b(HOME, &["run", "4"]);
    assert!(r.code == 70 && r.stderr.contains("\"error\": \"shapeb.Lost\""), "shapeb.Lost: {r:?}");
    let (r, _) = run_b(HOME, &["run", "5"]);
    assert!(r.code == 0 && r.stdout == "null\n", "shapeb の、値のない戻り値: {r:?}");
}

/// 使い方の、型で変わるところ（値の型の名前、値を取らないフラグ、残りの位置引数）は、補助が、並べた行から実行時に作る。
/// run --help は、終了コード 0 で、標準エラーに何も出さず、op を呼ばない（cli.contracts.Run.Arguments、決定 CLI_ADR5）。
/// FIRST と SHAPE_HOME（必須）を渡さずに走らせるので、必須の値の不足より使い方が先の順に頼る（未決: #533）。
#[test]
fn usage() {
    let (r, a) = run_a(&[], &["run", "--help"]);
    assert!(r.code == 0 && r.stderr.is_empty() && a.is_none(), "shapea の --help: {r:?}");
    for want in [
        " run [flags] FIRST [REST]\n",
        "  --name <string>   名前\n",
        "  --level <int>     (default: 1)\n",
        "  --on <string>\n",
        "  --size <int>      (env: size)\n",
        "  SHAPE_HOME   (required)\n",
    ] {
        assert!(r.stdout.contains(want), "shapea の使い方に {want:?} がない:\n{}", r.stdout);
    }
    let (r, b) = run_b(&[], &["run", "--help"]);
    assert!(r.code == 0 && r.stderr.is_empty() && b.is_none(), "shapeb の --help: {r:?}");
    for want in [
        " run [flags] FIRST [REST...]\n",
        "  --name <Name>     名前\n",
        "  --level <Level>   (default: 1)\n",
        "  --on\n",
        "  --size <float>    (env: size)\n",
        "  SHAPE_HOME   (required)\n",
    ] {
        assert!(r.stdout.contains(want), "shapeb の使い方に {want:?} がない:\n{}", r.stdout);
    }
}
