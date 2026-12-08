//! コマンドラインの骨組み（トランスパイラ `rust-cli` が出したコード `rust_cli.rs` が使うもの）。
//!
//! 名前と形の持ち主は、`plugins/rust-cli/spec/rust-cli.hozo` の `Requirement.RUSTCLI_REQ6`。言語に依らない振る舞い（引数の解釈、
//! 終了コード、表示、使い方）の持ち主は、語彙 cli の約束 `plugins/cli/spec/cli.hozo` の `cli.contracts.Run`。
//!
//! 生成したコードは、コマンドごとに、入力のフィールドと、それに付いたデコレータの行を [`Line`] に並べ、[`Line::read`] で、
//! 引数の並びを一度に解釈する。フィールドの値の型は、[`Line::field`] の型引数で受け取り、値を取らないフラグか（真偽値）、
//! 残りの位置引数を受け取るか（`Vec`）、文字列をどう読むかは、その型の [`Json::read`] が求める読み方から、実行時に見る
//! （決定 RUSTCLI_ADR3）。

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::io::Write;
use std::marker::PhantomData;

use serde::de::{self, DeserializeSeed, Deserializer, SeqAccess, Visitor};

use crate::{json, Json};

/// 使い方の誤りの終了コード。
const USAGE: i32 = 64;
/// 例外と、表示の失敗の終了コード。
const SOFTWARE: i32 = 70;

/// コマンド一つ: 名前と、一行の説明と、引数を解釈して op を呼ぶ関数。
pub struct Command<O: ?Sized> {
    /// コマンドの名前（`@cli.command` の引数）。
    pub name: &'static str,
    /// 全体の使い方に出す、一行の説明。
    pub summary: &'static str,
    /// 残りの引数を解釈して op を呼び、終了コードを返す関数。
    pub run: fn(&O, &dyn Presenter, &mut Io<'_>) -> i32,
}

/// 初めの引数でコマンドを選び、その `run` を、残りの引数で呼ぶ。終了コードを返す。
///
/// 引数がなければ、全体の使い方を標準エラーに出して 64。初めの引数が `help`、`--help`、`-h` なら、全体の使い方を標準出力に出して 0。
/// 当たるコマンドがなければ、使い方の誤り（64）。
pub fn main<O: ?Sized>(ops: &O, p: &dyn Presenter, io: &mut Io<'_>, commands: &[Command<O>]) -> i32 {
    let usage = overall_usage(&io.prog, commands);
    let Some(first) = io.args.first() else {
        let _ = io.stderr.write_all(usage.as_bytes());
        return USAGE;
    };
    if first == "help" || first == "--help" || first == "-h" {
        let _ = io.stdout.write_all(usage.as_bytes());
        return 0;
    }
    if let Some(c) = commands.iter().find(|c| c.name == first) {
        io.start = 1;
        return (c.run)(ops, p, io);
    }
    let message = format!("unknown command {first:?}");
    io.usage_error(&message, &usage)
}

/// 全体の使い方。
fn overall_usage<O: ?Sized>(prog: &str, commands: &[Command<O>]) -> String {
    let mut b = format!("usage: {prog} <command> [flags]\n\ncommands:\n");
    let width = commands.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for c in commands {
        row(&mut b, c.name, c.summary, width);
    }
    b
}

/// 表の一行: 左の欄を、幅 `width` に空白三つを足した幅にそろえる。右の欄が空なら、左の欄だけ。
fn row(b: &mut String, left: &str, right: &str, width: usize) {
    b.push_str("  ");
    b.push_str(left);
    if !right.is_empty() {
        b.push_str(&" ".repeat(width + 3 - left.len()));
        b.push_str(right);
    }
    b.push('\n');
}

/// 一度の実行の、引数と、環境変数と、標準出力と標準エラー。
pub struct Io<'a> {
    args: &'a [String],
    start: usize,
    env: &'a dyn Fn(&str) -> Option<String>,
    stdout: &'a mut dyn Write,
    stderr: &'a mut dyn Write,
    prog: String,
}

impl<'a> Io<'a> {
    /// `args` は、プログラム名を含まない引数の並び。`env` は、環境変数の値を返す関数。使い方に出すプログラム名は、
    /// `std::env::args_os()` の初めの要素の、ファイルの名前（なければ `program`）。
    pub fn new(
        args: &'a [String],
        env: &'a dyn Fn(&str) -> Option<String>,
        stdout: &'a mut dyn Write,
        stderr: &'a mut dyn Write,
    ) -> Io<'a> {
        let prog = std::env::args_os()
            .next()
            .and_then(|first| std::path::Path::new(&first).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "program".to_string());
        Io {
            args,
            start: 0,
            env,
            stdout,
            stderr,
            prog,
        }
    }

    /// 入力の制約を確かめた結果。違反があれば、`<prog>: invalid input: <違反>; <違反>` を標準エラーに出して `Err(64)`。
    ///
    /// # Errors
    ///
    /// 違反があれば、終了コード 64。
    pub fn validate(&mut self, checked: Result<(), crate::ValidationError>) -> Result<(), i32> {
        let Err(invalid) = checked else {
            return Ok(());
        };
        let parts: Vec<String> = invalid.violations.iter().map(ToString::to_string).collect();
        let _ = writeln!(self.stderr, "{}: invalid input: {}", self.prog, parts.join("; "));
        Err(USAGE)
    }

    /// 成功を `p` で標準出力に表示して 0。表示が失敗すれば、`<prog>: <誤り>` を標準エラーに出して 70。
    pub fn present(&mut self, p: &dyn Presenter, command: &str, input: Option<&dyn Shown>, result: Option<&dyn Shown>) -> i32 {
        match p.present(self.stdout, command, input, result) {
            Ok(()) => 0,
            Err(e) => self.broken(&e),
        }
    }

    /// op の誤りを `p` で標準エラーに表示し、終了コードを返す。`thrown` を前から見て、初めに当たった例外の終了コード。
    /// どれにも当たらなければ 70。表示が失敗すれば、`<prog>: <誤り>` を標準エラーに出して 70。
    pub fn fail(&mut self, p: &dyn Presenter, command: &str, input: Option<&dyn Shown>, error: &crate::Error, thrown: &[Thrown]) -> i32 {
        let mut fields = Fields::default();
        let mut failure = Failure {
            name: None,
            value: None,
            error,
        };
        let mut code = SOFTWARE;
        for t in thrown {
            if let Some(name) = (t.value)(error, &mut fields) {
                failure.name = Some(name);
                failure.value = fields.object();
                code = t.code;
                break;
            }
        }
        match p.present_error(self.stderr, command, input, &failure) {
            Ok(()) => code,
            Err(e) => self.broken(&e),
        }
    }

    // 表示の失敗を、標準エラーに出して 70。
    fn broken(&mut self, e: &std::io::Error) -> i32 {
        let _ = writeln!(self.stderr, "{}: {e}", self.prog);
        SOFTWARE
    }

    // 使い方の誤りを、標準エラーに出して 64。
    fn usage_error(&mut self, message: &str, usage: &str) -> i32 {
        let _ = write!(self.stderr, "{}: {message}\n\n{usage}", self.prog);
        USAGE
    }

    // 環境変数の値。空なら、ない。
    fn lookup(&self, name: &str) -> Option<String> {
        (self.env)(name).filter(|v| !v.is_empty())
    }
}

/// 入力のフィールド一つの行を指す。値の型 `T` を持つ。
pub struct Slot<T>(usize, PhantomData<fn() -> T>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Slot<T> {}

// 値一つの読み方。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Text,
    Int,
    Float,
    Bool,
}

impl Kind {
    // 誤りの文言に出す、型の名前。
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Bool => "boolean",
        }
    }
}

// 与えられた文字列を、フィールドの型の値にする関数。`None` なら、零値。
type Decode = fn(Option<&[String]>, &str, bool) -> Result<Box<dyn Any>, String>;

// 入力のフィールド一つと、それに並べた行。
struct Field {
    name: &'static str,
    summary: &'static str,
    flag: Option<&'static str>,
    env: Option<&'static str>,
    position: usize,
    required: bool,
    fallback: Option<&'static str>,
    // 値を取らないフラグ（値一つの読み方が、真偽値）
    kind: Kind,
    // 残りの位置引数をすべて受け取る（Vec）
    rest: bool,
    // 使い方のフラグに出す、型の名前
    type_label: String,
    decode: Decode,
}

impl Field {
    // 位置引数の表示名: フィールドの名前を、大文字と _ にしたもの（dryRun は DRY_RUN）。
    fn label(&self) -> String {
        let mut b = String::new();
        for (i, c) in self.name.chars().enumerate() {
            if i > 0 && c.is_ascii_uppercase() {
                b.push('_');
            }
            b.extend(c.to_uppercase());
        }
        b
    }

    // 誤りの文言で、値の出どころを指す言葉。
    fn source(&self) -> String {
        if self.position > 0 {
            format!("argument {}", self.label())
        } else if let Some(flag) = self.flag {
            format!("flag --{flag}")
        } else {
            format!("environment variable {}", self.env.unwrap_or_default())
        }
    }

    // 使い方の、位置引数の左の欄。
    fn shown(&self) -> String {
        if self.rest {
            format!("{}...", self.label())
        } else {
            self.label()
        }
    }
}

/// コマンドライン一つを、入力のフィールドに読む。フィールドごとに [`Line::field`] で行を足し、デコレータごとの行を並べてから、
/// [`Line::read`] で、引数の並びを一度に解釈する。
pub struct Line {
    command: &'static str,
    summary: &'static str,
    fields: Vec<Field>,
}

impl Line {
    /// コマンド `command`（一行の説明 `summary`）の行。
    pub fn new(command: &'static str, summary: &'static str) -> Line {
        Line {
            command,
            summary,
            fields: Vec::new(),
        }
    }

    /// 入力のフィールド `name`（一行の説明 `summary`）を、型 `T` の値として読む行を足す。
    pub fn field<T: Json + 'static>(&mut self, name: &'static str, summary: &'static str) -> Slot<T> {
        let (kind, rest) = probe::<T>();
        self.fields.push(Field {
            name,
            summary,
            flag: None,
            env: None,
            position: 0,
            required: false,
            fallback: None,
            kind,
            rest,
            type_label: type_label::<T>(),
            decode: decode::<T>,
        });
        Slot(self.fields.len() - 1, PhantomData)
    }

    /// `@cli.flag`: フラグ `--<name>` の値を読む。
    pub fn flag<T>(&mut self, field: Slot<T>, name: &'static str) {
        self.fields[field.0].flag = Some(name);
    }

    /// `@cli.env`: フラグも位置引数も与えられなければ、環境変数 `name` の値（空でなければ）を読む。
    pub fn env<T>(&mut self, field: Slot<T>, name: &'static str) {
        self.fields[field.0].env = Some(name);
    }

    /// `@cli.arg`: `position` 番目（1 から数える）の位置引数を読む。
    pub fn arg<T>(&mut self, field: Slot<T>, position: usize) {
        self.fields[field.0].position = position;
    }

    /// `@cli.required`: 値が与えられなければ、使い方の誤り。
    pub fn required<T>(&mut self, field: Slot<T>) {
        self.fields[field.0].required = true;
    }

    /// `@cli.default`: 値が与えられなければ、`value` を、与えられた値と同じ読み方で読む。
    pub fn or_default<T>(&mut self, field: Slot<T>, value: &'static str) {
        self.fields[field.0].fallback = Some(value);
    }

    /// 並べた行に従って、`io` の残りの引数を解釈する。`--help` か `-h` があれば、使い方を標準出力に出して `Err(0)`。
    /// 使い方の誤りは、文言と使い方を標準エラーに出して `Err(64)`。
    ///
    /// # Errors
    ///
    /// 使い方を出したときと、使い方の誤りのときの、終了コード。
    pub fn read(self, io: &mut Io<'_>) -> Result<Read, i32> {
        match self.parse(io) {
            Ok(Some(values)) => Ok(Read { values }),
            Ok(None) => {
                let _ = io.stdout.write_all(self.usage(&io.prog).as_bytes());
                Err(0)
            }
            Err(message) => {
                let usage = self.usage(&io.prog);
                Err(io.usage_error(&message, &usage))
            }
        }
    }

    // 引数の並びを一度に解釈する。使い方を求められたら `None`。
    fn parse(&self, io: &Io<'_>) -> Result<Option<Values>, String> {
        let args = &io.args[io.start..];
        let most = self.fields.iter().map(|f| f.position).max().unwrap_or(0);
        let rest = self.fields.iter().any(|f| f.position > 0 && f.rest);
        let mut given: Vec<Option<String>> = vec![None; self.fields.len()];
        let mut pos: Vec<String> = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if a == "--" {
                pos.extend(args[i + 1..].iter().cloned());
                break;
            }
            if a == "--help" || a == "-h" {
                return Ok(None);
            }
            let Some(body) = a.strip_prefix("--") else {
                pos.push(a.clone());
                i += 1;
                continue;
            };
            let (name, value) = match body.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (body, None),
            };
            let Some(at) = self.fields.iter().position(|f| f.flag == Some(name)) else {
                return Err(format!("unknown flag --{name}"));
            };
            let value = match value {
                Some(value) => value,
                None if self.fields[at].kind == Kind::Bool => "true".to_string(),
                None => {
                    i += 1;
                    match args.get(i) {
                        Some(next) => next.clone(),
                        None => return Err(format!("flag --{name} needs a value")),
                    }
                }
            };
            given[at] = Some(value);
            i += 1;
        }
        if !rest && pos.len() > most {
            return Err(format!("too many arguments: {} given, at most {most} expected", pos.len()));
        }
        let mut values = Vec::with_capacity(self.fields.len());
        for (f, given) in self.fields.iter().zip(given) {
            let (found, from): (Option<Vec<String>>, String) = if let Some(v) = given {
                (Some(vec![v]), format!("--{}", f.flag.unwrap_or_default()))
            } else if f.position > 0 && pos.len() >= f.position {
                let end = if f.rest { pos.len() } else { f.position };
                (Some(pos[f.position - 1..end].to_vec()), f.label())
            } else if let Some(v) = f.env.and_then(|name| io.lookup(name)) {
                (Some(vec![v]), f.env.unwrap_or_default().to_string())
            } else if f.required {
                return Err(format!("missing required {}", f.source()));
            } else if let Some(fallback) = f.fallback {
                (Some(vec![fallback.to_string()]), format!("the default of {}", f.source()))
            } else {
                (None, String::new())
            };
            values.push(Some((f.decode)(found.as_deref(), &from, f.rest)?));
        }
        Ok(Some(values))
    }

    // コマンドの使い方: 一行目、コマンドの説明、位置引数（位置の順）、フラグ、環境変数だけのフィールド。
    fn usage(&self, prog: &str) -> String {
        let mut args: Vec<&Field> = self.fields.iter().filter(|f| f.position > 0).collect();
        args.sort_by_key(|f| f.position);
        let flags: Vec<&Field> = self.fields.iter().filter(|f| f.position == 0 && f.flag.is_some()).collect();
        let envs: Vec<&Field> = self.fields.iter().filter(|f| f.position == 0 && f.flag.is_none()).collect();
        let mut b = format!("usage: {prog} {}", self.command);
        if !flags.is_empty() {
            b.push_str(" [flags]");
        }
        for f in &args {
            if f.required {
                b.push_str(&format!(" {}", f.shown()));
            } else {
                b.push_str(&format!(" [{}]", f.shown()));
            }
        }
        b.push('\n');
        if !self.summary.is_empty() {
            b.push_str(&format!("\n{}\n", self.summary));
        }
        section(&mut b, "arguments", &args, Field::shown);
        section(&mut b, "flags", &flags, |f| {
            let flag = f.flag.unwrap_or_default();
            if f.kind == Kind::Bool {
                format!("--{flag}")
            } else {
                format!("--{flag} <{}>", f.type_label)
            }
        });
        section(&mut b, "environment", &envs, |f| f.env.unwrap_or_default().to_string());
        b
    }
}

// 使い方の節一つ: 左の欄と、説明と付記（required、default、env）。
fn section(b: &mut String, title: &str, fields: &[&Field], left: impl Fn(&Field) -> String) {
    if fields.is_empty() {
        return;
    }
    b.push_str(&format!("\n{title}:\n"));
    let lefts: Vec<String> = fields.iter().map(|f| left(f)).collect();
    let width = lefts.iter().map(String::len).max().unwrap_or(0);
    for (f, l) in fields.iter().zip(&lefts) {
        let mut notes = Vec::new();
        if f.required {
            notes.push("required".to_string());
        }
        if let Some(fallback) = f.fallback {
            notes.push(format!("default: {fallback}"));
        }
        if let Some(env) = f.env.filter(|_| f.flag.is_some() || f.position > 0) {
            notes.push(format!("env: {env}"));
        }
        let mut right = f.summary.to_string();
        if !notes.is_empty() {
            if !right.is_empty() {
                right.push(' ');
            }
            right.push_str(&format!("({})", notes.join(", ")));
        }
        row(b, l, &right, width);
    }
}

/// 解釈した値。[`Read::take`] で、フィールドごとに一度、取り出す。
pub struct Read {
    values: Values,
}

// フィールドごとの、解釈した値。取り出したら `None`。
type Values = Vec<Option<Box<dyn Any>>>;

impl Read {
    /// フィールド `field` の値を取り出す。
    ///
    /// # Panics
    ///
    /// 同じフィールドを二度取り出すか、別の [`Line`] の `field` を渡したとき。
    pub fn take<T: 'static>(&mut self, field: Slot<T>) -> T {
        let value = self.values[field.0].take().expect("フィールドの値を、二度取り出した");
        *value.downcast::<T>().expect("フィールドの値の型が、行の型と違う")
    }
}

/// 例外 `E` を見分けて、その運ぶ値を書く（[`thrown`] が作る）。
pub struct Thrown {
    code: i32,
    value: Box<Match>,
}

// 誤りが例外なら、運ぶ値を書いて、例外の FQN を返す。
type Match = dyn Fn(&crate::Error, &mut Fields) -> Option<&'static str>;

/// 誤りが例外 `E` なら、終了コード `code` で終わり、`value` で例外の運ぶ値を書く。
pub fn thrown<E: crate::Exception>(code: i32, value: fn(&E, &mut Fields)) -> Thrown {
    Thrown {
        code,
        value: Box::new(move |error, fields| {
            let e = error.downcast_ref::<E>()?;
            value(e, fields);
            Some(e.fqn())
        }),
    }
}

/// 例外の運ぶ値: 引数の名前をキーにした JSON のオブジェクト。
#[derive(Default)]
pub struct Fields {
    entries: Vec<(&'static str, String)>,
    // `field` を、一度でも呼んだか（例外が、引数を持つか）
    called: bool,
}

impl Fields {
    /// 引数 `name` の値を書く。値の JSON が `null` なら、書かない。
    pub fn field<T: Json>(&mut self, name: &'static str, value: &T) {
        self.called = true;
        if let Ok(text) = json::to_string_pretty(value) {
            if text != "null" {
                self.entries.push((name, text));
            }
        }
    }

    // 書いた値の、JSON のオブジェクト（二つの空白で字下げ）。`field` を一度も呼ばなければ（引数のない例外）`None`。呼んだなら、書いた値が
    // 一つもなくても（省略可能な引数のどれにも値がない例外）`{}`（plugins/rust-cli/spec/rust-cli.hozo の Requirement.RUSTCLI_REQ4）。
    fn object(&self) -> Option<String> {
        if !self.called {
            return None;
        }
        if self.entries.is_empty() {
            return Some("{}".to_string());
        }
        let lines: Vec<String> = self.entries.iter().map(|(k, v)| format!("  {}: {}", quote(k), indent(v))).collect();
        Some(format!("{{\n{}\n}}", lines.join(",\n")))
    }
}

// 文字列の JSON。
fn quote(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

// 二行目からを、二つの空白で字下げする。
fn indent(s: &str) -> String {
    s.replace('\n', "\n  ")
}

/// 結果と例外の表示。
pub trait Presenter {
    /// 成功の結果を `w`（標準出力）に出す。`input` は入力（入力のないコマンドは `None`）、`result` は op の結果（値を返さない op は `None`）。
    ///
    /// # Errors
    ///
    /// 書けなかったとき。
    fn present(&self, w: &mut dyn Write, command: &str, input: Option<&dyn Shown>, result: Option<&dyn Shown>) -> std::io::Result<()>;

    /// 例外を `w`（標準エラー）に出す。
    ///
    /// # Errors
    ///
    /// 書けなかったとき。
    fn present_error(&self, w: &mut dyn Write, command: &str, input: Option<&dyn Shown>, failure: &Failure<'_>) -> std::io::Result<()>;
}

/// 例外の内容。`name` は例外の FQN、`value` は運ぶ値の JSON（引数を持たない例外は `None`）、`error` は op が返した誤りそのもの。
/// 宣言にない誤りなら、`name` も `value` も `None`。
pub struct Failure<'a> {
    /// 例外の FQN。
    pub name: Option<&'static str>,
    /// 運ぶ値の JSON のオブジェクト。
    pub value: Option<String>,
    /// op が返した誤り。
    pub error: &'a crate::Error,
}

/// 表示する値: JSON にでき、元の型に取り出せる。
pub trait Shown: Any {
    /// 値の JSON（二つの空白で字下げ）。
    ///
    /// # Errors
    ///
    /// JSON に書けない値のとき。
    fn to_json(&self) -> Result<String, serde_json::Error>;
    /// 元の型に取り出すための、`Any`。
    fn as_any(&self) -> &dyn Any;
}

impl<T: Json + Any> Shown for T {
    fn to_json(&self) -> Result<String, serde_json::Error> {
        json::to_string_pretty(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// 結果と例外を JSON で出す、既定の [`Presenter`]。
pub struct JsonPresenter;

impl Presenter for JsonPresenter {
    fn present(&self, w: &mut dyn Write, _: &str, _: Option<&dyn Shown>, result: Option<&dyn Shown>) -> std::io::Result<()> {
        let Some(result) = result else {
            return Ok(());
        };
        let text = result.to_json().map_err(std::io::Error::other)?;
        writeln!(w, "{text}")
    }

    fn present_error(&self, w: &mut dyn Write, _: &str, _: Option<&dyn Shown>, failure: &Failure<'_>) -> std::io::Result<()> {
        let mut b = String::from("{\n  \"error\": ");
        match failure.name {
            Some(name) => {
                b.push_str(&quote(name));
                if let Some(value) = &failure.value {
                    b.push_str(",\n  \"value\": ");
                    b.push_str(&indent(value));
                }
            }
            None => b.push_str(&quote(&failure.error.to_string())),
        }
        b.push_str("\n}");
        writeln!(w, "{b}")
    }
}

// ---- 型から、読み方を見る（決定 RUSTCLI_ADR3）

// 読み方を見る間と、文字列を読む間の誤り。
#[derive(Debug)]
struct Problem(String);

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Problem {}

impl de::Error for Problem {
    fn custom<M: fmt::Display>(message: M) -> Problem {
        Problem(message.to_string())
    }
}

// `T::read` に渡して、`T` が求める読み方を覚える読み手。値は持たない。
struct Probe<'a> {
    kind: &'a Cell<Option<Kind>>,
    rest: &'a Cell<bool>,
    // 並びの要素の中
    element: bool,
}

impl Probe<'_> {
    fn found<V>(&self, kind: Kind) -> Result<V, Problem> {
        if self.kind.get().is_none() {
            self.kind.set(Some(kind));
        }
        Err(Problem("probe".to_string()))
    }
}

impl<'de> Deserializer<'de> for Probe<'_> {
    type Error = Problem;

    // 並び（Vec）か整数（i64）: 並びとして渡し、要素を求められたら並び、求められなければ整数。
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        let asked = Cell::new(false);
        if !self.element {
            let _ = v.visit_seq(ProbeItems {
                probe: &self,
                asked: &asked,
            });
        }
        if asked.get() {
            self.rest.set(true);
            return Err(Problem("probe".to_string()));
        }
        self.found(Kind::Int)
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Problem> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Bool)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Float)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Float)
    }

    fn deserialize_str<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Text)
    }

    fn deserialize_string<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Text)
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 char bytes byte_buf unit unit_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

// 並びとして渡したときの、要素の読み手。
struct ProbeItems<'p, 'a> {
    probe: &'p Probe<'a>,
    asked: &'p Cell<bool>,
}

impl<'de> SeqAccess<'de> for ProbeItems<'_, '_> {
    type Error = Problem;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Problem> {
        self.asked.set(true);
        seed.deserialize(Probe {
            kind: self.probe.kind,
            rest: self.probe.rest,
            element: true,
        })
        .map(Some)
    }
}

// 型 `T` の、値一つの読み方と、残りの位置引数を受け取るか。
fn probe<T: Json>() -> (Kind, bool) {
    let kind = Cell::new(None);
    let rest = Cell::new(false);
    let _ = T::read(Probe {
        kind: &kind,
        rest: &rest,
        element: false,
    });
    (kind.get().unwrap_or(Kind::Text), rest.get())
}

// 使い方のフラグに出す、型の名前: `Option<…>` と `Vec<…>` を外した型の名前。
fn type_label<T>() -> String {
    let mut name = std::any::type_name::<T>();
    while let Some(inner) = name.strip_suffix('>').and_then(|s| {
        let (outer, inner) = s.split_once('<')?;
        (outer.ends_with("Option") || outer.ends_with("Vec")).then_some(inner)
    }) {
        name = inner;
    }
    match name {
        "alloc::string::String" | "std::string::String" => "string".to_string(),
        "i64" => "int".to_string(),
        "f64" => "float".to_string(),
        "bool" => "boolean".to_string(),
        _ => name.rsplit("::").next().unwrap_or(name).to_string(),
    }
}

// 与えられた文字列（`None` なら、零値）を、型 `T` の値にする。`from` は、誤りの文言に出す、値の出どころ。
fn decode<T: Json + 'static>(values: Option<&[String]>, from: &str, rest: bool) -> Result<Box<dyn Any>, String> {
    T::read(Feed { values, from, rest })
        .map(|v| Box::new(v) as Box<dyn Any>)
        .map_err(|e| e.0)
}

// `T::read` に、コマンドラインの文字列を渡す読み手。
struct Feed<'a> {
    values: Option<&'a [String]>,
    from: &'a str,
    // 残りの位置引数の並び
    rest: bool,
}

impl Feed<'_> {
    fn text(&self) -> Option<&str> {
        self.values.and_then(|v| v.first()).map(String::as_str)
    }

    fn parse<T: std::str::FromStr + Default>(&self, kind: Kind) -> Result<T, Problem> {
        match self.text() {
            None => Ok(T::default()),
            Some(text) => text
                .parse::<T>()
                .map_err(|_| Problem(format!("invalid value {text:?} for {}: want {}", self.from, kind.name()))),
        }
    }
}

impl<'de> Deserializer<'de> for Feed<'_> {
    type Error = Problem;

    // 並び（Vec）か整数（i64）。
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        if self.rest {
            return v.visit_seq(FeedItems {
                values: self.values.unwrap_or_default().iter(),
                from: self.from,
            });
        }
        v.visit_i64(self.parse::<i64>(Kind::Int)?)
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        if self.values.is_none() {
            return v.visit_none();
        }
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Problem> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_bool(self.parse::<bool>(Kind::Bool)?)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_f64(self.parse::<f64>(Kind::Float)?)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        self.deserialize_f64(v)
    }

    fn deserialize_str<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_str(self.text().unwrap_or_default())
    }

    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        self.deserialize_str(v)
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 char bytes byte_buf unit unit_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

// 残りの位置引数の、要素ごとの読み手。
struct FeedItems<'a> {
    values: std::slice::Iter<'a, String>,
    from: &'a str,
}

impl<'de> SeqAccess<'de> for FeedItems<'_> {
    type Error = Problem;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Problem> {
        let Some(value) = self.values.next() else {
            return Ok(None);
        };
        seed.deserialize(Feed {
            values: Some(std::slice::from_ref(value)),
            from: self.from,
            rest: false,
        })
        .map(Some)
    }
}

// ---- マクロ validate_input の展開した先が使うもの

#[doc(hidden)]
pub mod __private {
    /// 確かめる入力。
    pub struct Input<'a, T: ?Sized>(pub &'a T);

    /// 入力の型が `Validate` を持つとき、選ばれる。
    pub trait ViaValidate {
        fn __hozo_validate(&self) -> Result<(), crate::ValidationError>;
    }

    impl<T: crate::Validate + ?Sized> ViaValidate for Input<'_, T> {
        fn __hozo_validate(&self) -> Result<(), crate::ValidationError> {
            self.0.validate()
        }
    }

    /// 入力の型が `Validate` を持たないとき、選ばれる。確かめるものがない。
    pub trait ViaNothing {
        fn __hozo_validate(&self) -> Result<(), crate::ValidationError>;
    }

    impl<T: ?Sized> ViaNothing for &Input<'_, T> {
        fn __hozo_validate(&self) -> Result<(), crate::ValidationError> {
            Ok(())
        }
    }
}

/// 入力 `$input`（`&<入力の型>`）の制約を確かめる。入力の型が [`Validate`](crate::Validate) を持てば、その `validate` の結果。
/// 持たなければ `Ok(())`（決定 RUSTCLI_ADR4）。どちらかは、コンパイルのときに決まる。
#[macro_export]
macro_rules! validate_input {
    ($input:expr) => {{
        #[allow(unused_imports)]
        use $crate::cli::__private::{ViaNothing as _, ViaValidate as _};
        (&$crate::cli::__private::Input($input)).__hozo_validate()
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Count(i64);

    impl Json for Count {
        fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            self.0.write(s)
        }

        fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            i64::read(d).map(Count)
        }
    }

    struct Positive(i64);

    impl crate::Validate for Positive {
        fn validate(&self) -> Result<(), crate::ValidationError> {
            let mut violations = Vec::new();
            if self.0 < 1 {
                crate::valid::push(&mut violations, "n", "min");
            }
            crate::valid::finish(violations)
        }
    }

    struct Unchecked;

    #[test]
    fn probes_read_shapes() {
        assert_eq!(probe::<String>(), (Kind::Text, false));
        assert_eq!(probe::<i64>(), (Kind::Int, false));
        assert_eq!(probe::<f64>(), (Kind::Float, false));
        assert_eq!(probe::<bool>(), (Kind::Bool, false));
        assert_eq!(probe::<Option<bool>>(), (Kind::Bool, false));
        assert_eq!(probe::<Option<Count>>(), (Kind::Int, false));
        assert_eq!(probe::<Vec<String>>(), (Kind::Text, true));
        assert_eq!(probe::<Vec<i64>>(), (Kind::Int, true));
        assert_eq!(probe::<crate::Date>(), (Kind::Text, false));
    }

    #[test]
    fn labels_types() {
        assert_eq!(type_label::<String>(), "string");
        assert_eq!(type_label::<Option<i64>>(), "int");
        assert_eq!(type_label::<Vec<f64>>(), "float");
        assert_eq!(type_label::<bool>(), "boolean");
        assert_eq!(type_label::<Option<Count>>(), "Count");
    }

    #[test]
    fn decodes_values_and_zero_values() {
        let one = |s: &str| vec![s.to_string()];
        let got = |b: Result<Box<dyn Any>, String>| b.unwrap();
        assert_eq!(*got(decode::<i64>(Some(&one("-3")), "N", false)).downcast::<i64>().unwrap(), -3);
        assert_eq!(
            *got(decode::<Option<Count>>(Some(&one("7")), "N", false))
                .downcast::<Option<Count>>()
                .unwrap(),
            Some(Count(7))
        );
        assert_eq!(
            *got(decode::<Option<Count>>(None, "N", false)).downcast::<Option<Count>>().unwrap(),
            None
        );
        assert_eq!(*got(decode::<String>(None, "N", false)).downcast::<String>().unwrap(), "");
        assert!(!*got(decode::<bool>(None, "N", false)).downcast::<bool>().unwrap());
        let items = vec!["1".to_string(), "2".to_string()];
        assert_eq!(
            *got(decode::<Vec<i64>>(Some(&items), "N", true)).downcast::<Vec<i64>>().unwrap(),
            vec![1, 2]
        );
        assert!(got(decode::<Vec<i64>>(None, "N", true)).downcast::<Vec<i64>>().unwrap().is_empty());
        assert_eq!(
            decode::<i64>(Some(&one("1.5")), "--n", false).err().unwrap(),
            "invalid value \"1.5\" for --n: want int"
        );
        assert_eq!(
            decode::<bool>(Some(&one("yes")), "B", false).err().unwrap(),
            "invalid value \"yes\" for B: want boolean"
        );
        assert_eq!(
            decode::<Vec<f64>>(Some(&one("x")), "R", true).err().unwrap(),
            "invalid value \"x\" for R: want float"
        );
    }

    #[test]
    fn validate_input_uses_validate_when_present() {
        assert!(crate::validate_input!(&Positive(0)).is_err());
        assert!(crate::validate_input!(&Positive(1)).is_ok());
        assert!(crate::validate_input!(&Unchecked).is_ok());
    }

    #[test]
    fn fields_write_an_object_without_nulls() {
        let mut f = Fields::default();
        assert_eq!(f.object(), None);
        f.field("a", &vec![1_i64]);
        f.field("b", &None::<String>);
        f.field("c", &"x".to_string());
        assert_eq!(f.object().unwrap(), "{\n  \"a\": [\n    1\n  ],\n  \"c\": \"x\"\n}");
    }

    #[test]
    fn fields_of_an_exception_with_arguments_but_no_values_are_an_empty_object() {
        let mut f = Fields::default();
        f.field("hint", &None::<String>);
        assert_eq!(f.object().as_deref(), Some("{}"));
    }
}
