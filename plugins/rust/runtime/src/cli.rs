//! コマンドライン引数の解釈・表示・終了コード処理（RUSTCLI_REQ6）。
//!
//! フィールドごとの読み方（真偽フラグか、残り位置引数の `Vec` か、文字列の解釈方法）は
//! 型の [`Json::read`] をプローブして実行時に判定する。

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::io::Write;
use std::marker::PhantomData;

use serde::de::{self, DeserializeSeed, Deserializer, SeqAccess, Visitor};

use crate::{json, Json};

/// 使い方誤りの終了コード。
const USAGE: i32 = 64;
/// 例外・表示失敗の終了コード。
const SOFTWARE: i32 = 70;

/// サブコマンド定義。
pub struct Command<O: ?Sized> {
    pub name: &'static str,
    pub summary: &'static str,
    pub run: fn(&O, &dyn Presenter, &mut Io<'_>) -> i32,
}

/// 先頭引数でコマンドを選んで実行し、終了コードを返す（引数なし・不明は 64、`help`/`--help`/`-h` は 0）。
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

fn overall_usage<O: ?Sized>(prog: &str, commands: &[Command<O>]) -> String {
    let mut b = format!("usage: {prog} <command> [flags]\n\ncommands:\n");
    let width = commands.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for c in commands {
        row(&mut b, c.name, c.summary, width);
    }
    b
}

/// 左欄を `width + 3` 幅に揃えた 1 行（右欄が空なら左欄のみ）。
fn row(b: &mut String, left: &str, right: &str, width: usize) {
    b.push_str("  ");
    b.push_str(left);
    if !right.is_empty() {
        b.push_str(&" ".repeat(width + 3 - left.len()));
        b.push_str(right);
    }
    b.push('\n');
}

/// 一度の実行の引数・環境変数・標準出力・標準エラー。
pub struct Io<'a> {
    args: &'a [String],
    start: usize,
    env: &'a dyn Fn(&str) -> Option<String>,
    stdout: &'a mut dyn Write,
    stderr: &'a mut dyn Write,
    prog: String,
}

impl<'a> Io<'a> {
    /// `args` はプログラム名を含まない。表示用プログラム名は `args_os()` 先頭のファイル名（なければ `program`）。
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

    /// 入力検証結果を確認し、違反があれば標準エラーへ出して `Err(64)` を返す。
    pub fn validate<T>(&mut self, built: Result<T, crate::ValidationError>) -> Result<T, i32> {
        let invalid = match built {
            Ok(value) => return Ok(value),
            Err(invalid) => invalid,
        };
        let parts: Vec<String> = invalid.violations.iter().map(ToString::to_string).collect();
        let _ = writeln!(self.stderr, "{}: invalid input: {}", self.prog, parts.join("; "));
        Err(USAGE)
    }

    /// 成功を標準出力に表示して 0 を返す（表示失敗時は 70）。
    pub fn present(&mut self, p: &dyn Presenter, command: &str, input: Option<&dyn Shown>, result: Option<&dyn Shown>) -> i32 {
        match p.present(self.stdout, command, input, result) {
            Ok(()) => 0,
            Err(e) => self.broken(&e),
        }
    }

    /// 例外を標準エラーに表示し、`thrown` の先頭一致の終了コード（未一致・表示失敗時は 70）を返す。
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

    fn broken(&mut self, e: &std::io::Error) -> i32 {
        let _ = writeln!(self.stderr, "{}: {e}", self.prog);
        SOFTWARE
    }

    fn usage_error(&mut self, message: &str, usage: &str) -> i32 {
        let _ = write!(self.stderr, "{}: {message}\n\n{usage}", self.prog);
        USAGE
    }

    // 環境変数の値（空文字列は未設定扱い）。
    fn lookup(&self, name: &str) -> Option<String> {
        (self.env)(name).filter(|v| !v.is_empty())
    }
}

/// 入力フィールド 1 つを指す型付きハンドル。
pub struct Slot<T>(usize, PhantomData<fn() -> T>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Slot<T> {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Text,
    Int,
    Float,
    Bool,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Bool => "boolean",
        }
    }
}

// 引数文字列をフィールド型の値へ変換する関数（`None` は零値）。
type Decode = fn(Option<&[String]>, &str, bool) -> Result<Box<dyn Any>, String>;

struct Field {
    name: &'static str,
    summary: &'static str,
    flag: Option<&'static str>,
    env: Option<&'static str>,
    position: usize,
    required: bool,
    fallback: Option<&'static str>,
    kind: Kind,
    // 残りの位置引数をすべて受け取る `Vec` か。
    rest: bool,
    type_label: &'static str,
    decode: Decode,
}

impl Field {
    // 位置引数の表示名（camelCase を大文字スネークケースへ変換）。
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

    fn source(&self) -> String {
        if self.position > 0 {
            format!("argument {}", self.label())
        } else if let Some(flag) = self.flag {
            format!("flag --{flag}")
        } else {
            format!("environment variable {}", self.env.unwrap_or_default())
        }
    }

    fn shown(&self) -> String {
        if self.rest {
            format!("{}...", self.label())
        } else {
            self.label()
        }
    }
}

/// コマンドライン引数の定義と解釈。
pub struct Line {
    command: &'static str,
    summary: &'static str,
    fields: Vec<Field>,
}

impl Line {
    pub fn new(command: &'static str, summary: &'static str) -> Line {
        Line {
            command,
            summary,
            fields: Vec::new(),
        }
    }

    /// 型 `T` の入力フィールドを追加する（`type_name` は `?`・`[]` を外した表示用の型名）。
    pub fn field<T: Json + 'static>(&mut self, name: &'static str, summary: &'static str, type_name: &'static str) -> Slot<T> {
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
            type_label: type_name,
            decode: decode::<T>,
        });
        Slot(self.fields.len() - 1, PhantomData)
    }

    /// `@cli.flag`: `--<name>` フラグとして読む。
    pub fn flag<T>(&mut self, field: Slot<T>, name: &'static str) {
        self.fields[field.0].flag = Some(name);
    }

    /// `@cli.env`: フラグ・位置引数未指定時に環境変数 `name`（非空）から読む。
    pub fn env<T>(&mut self, field: Slot<T>, name: &'static str) {
        self.fields[field.0].env = Some(name);
    }

    /// `@cli.arg`: `position` 番目（1 始まり）の位置引数として読む。
    pub fn arg<T>(&mut self, field: Slot<T>, position: usize) {
        self.fields[field.0].position = position;
    }

    /// `@cli.required`: 未指定を使い方誤りとする。
    pub fn required<T>(&mut self, field: Slot<T>) {
        self.fields[field.0].required = true;
    }

    /// `@cli.default`: 未指定時に `value` を同一の読み方で解釈する。
    pub fn or_default<T>(&mut self, field: Slot<T>, value: &'static str) {
        self.fields[field.0].fallback = Some(value);
    }

    /// 引数を解釈する（`--help`/`-h` は `Err(0)`、使い方誤りは `Err(64)`）。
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

    // コマンドの使い方（書式・説明・位置引数・フラグ・環境変数のみのフィールド）。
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

/// 解釈済みの入力値。
pub struct Read {
    values: Values,
}

type Values = Vec<Option<Box<dyn Any>>>;

impl Read {
    /// フィールドの値を取り出す（二重取得や別 [`Line`] のスロットは panic）。
    pub fn take<T: 'static>(&mut self, field: Slot<T>) -> T {
        let value = self.values[field.0].take().expect("フィールドの値を、二度取り出した");
        *value.downcast::<T>().expect("フィールドの値の型が、行の型と違う")
    }
}

/// 例外 `E` の照合と終了コード・ペイロード JSON の生成。
pub struct Thrown {
    code: i32,
    value: Box<Match>,
}

type Match = dyn Fn(&crate::Error, &mut Fields) -> Option<&'static str>;

/// 例外 `E` に対する終了コードとペイロード書き出し定義を作る。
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

/// 例外ペイロードの JSON オブジェクトビルダー。
#[derive(Default)]
pub struct Fields {
    entries: Vec<(&'static str, String)>,
    // `field` が一度でも呼ばれたか（引数を持つ例外か）。
    called: bool,
}

impl Fields {
    /// 引数値を追加する（JSON が `null` なら省略）。
    pub fn field<T: Json>(&mut self, name: &'static str, value: &T) {
        self.called = true;
        if let Ok(text) = json::to_string_pretty(value) {
            if text != "null" {
                self.entries.push((name, text));
            }
        }
    }

    // 引数なし例外は `None`、引数ありで全フィールド省略時は `{}`（RUSTCLI_REQ4）。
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

fn quote(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

// 2 行目以降を空白 2 つで字下げする。
fn indent(s: &str) -> String {
    s.replace('\n', "\n  ")
}

pub trait Presenter {
    /// 成功結果を `w`（標準出力）へ出す。
    fn present(&self, w: &mut dyn Write, command: &str, input: Option<&dyn Shown>, result: Option<&dyn Shown>) -> std::io::Result<()>;

    /// 例外を `w`（標準エラー）へ出す。
    fn present_error(&self, w: &mut dyn Write, command: &str, input: Option<&dyn Shown>, failure: &Failure<'_>) -> std::io::Result<()>;
}

/// 例外の表示内容（宣言外の誤りでは `name`・`value` とも `None`）。
pub struct Failure<'a> {
    pub name: Option<&'static str>,
    pub value: Option<String>,
    pub error: &'a crate::Error,
}

/// JSON 出力と元の型へのダウンキャストが可能な表示対象。
pub trait Shown: Any {
    /// 空白 2 つ字下げの JSON 文字列へ変換する。
    fn to_json(&self) -> Result<String, serde_json::Error>;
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

/// JSON 形式で出力する既定の [`Presenter`]。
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

// `T::read` に渡して要求する型と `Vec` の有無を判定するプローブ用 Deserializer。
struct Probe<'a> {
    kind: &'a Cell<Option<Kind>>,
    rest: &'a Cell<bool>,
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

    // `Vec` か `i64` かを判別するためシーケンスとして渡し、要素要求があれば `Vec`、なければ `i64` とみなす。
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

fn decode<T: Json + 'static>(values: Option<&[String]>, from: &str, rest: bool) -> Result<Box<dyn Any>, String> {
    T::read(Feed { values, from, rest })
        .map(|v| Box::new(v) as Box<dyn Any>)
        .map_err(|e| e.0)
}

struct Feed<'a> {
    values: Option<&'a [String]>,
    from: &'a str,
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

    // フラグの型の名前は、行に渡した宣言の型の名前（Rust の型の名前から求めない。RUSTCLI_REQ3）
    #[test]
    fn flags_show_the_declared_type_name() {
        let mut line = Line::new("run", "");
        let n = line.field::<Option<Count>>("n", "回数", "Steps");
        line.flag(n, "n");
        let ids = line.field::<Vec<String>>("ids", "番号", "Name");
        line.flag(ids, "id");
        let usage = line.usage("app");
        assert!(usage.contains("--n <Steps>"), "{usage}");
        assert!(usage.contains("--id <Name>"), "{usage}");
    }

    // 仕上げた値は、そのまま返す。違反は、標準エラーに一行と、終了コード 64（RUSTCLI_REQ6）
    #[test]
    fn validate_passes_the_built_value_or_ends_with_64() {
        let args: Vec<String> = Vec::new();
        let env = |_: &str| None;
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut io = Io::new(&args, &env, &mut stdout, &mut stderr);
        assert_eq!(io.validate(Ok(Count(3))), Ok(Count(3)));
        let invalid = crate::ValidationError {
            violations: vec![crate::valid::Violation {
                path: "a".to_string(),
                constraint: "positive".to_string(),
            }],
        };
        assert_eq!(io.validate::<Count>(Err(invalid)), Err(64));
        let message = String::from_utf8(stderr).unwrap();
        assert!(message.ends_with(": invalid input: a: positive\n"), "{message}");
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
