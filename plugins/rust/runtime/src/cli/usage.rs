use super::*;

/// 使い方誤りの終了コード。
pub(super) const USAGE: i32 = 64;
/// 例外・表示失敗の終了コード。
pub(super) const SOFTWARE: i32 = 70;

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

pub(super) fn overall_usage<O: ?Sized>(prog: &str, commands: &[Command<O>]) -> String {
    let mut b = format!("usage: {prog} <command> [flags]\n\ncommands:\n");
    let width = commands.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for c in commands {
        row(&mut b, c.name, c.summary, width);
    }
    b
}

/// 左欄を `width + 3` 幅に揃えた 1 行（右欄が空なら左欄のみ）。
pub(super) fn row(b: &mut String, left: &str, right: &str, width: usize) {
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
    pub(super) args: &'a [String],
    pub(super) start: usize,
    pub(super) env: &'a dyn Fn(&str) -> Option<String>,
    pub(super) stdout: &'a mut dyn Write,
    pub(super) stderr: &'a mut dyn Write,
    pub(super) prog: String,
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

    pub(super) fn broken(&mut self, e: &std::io::Error) -> i32 {
        let _ = writeln!(self.stderr, "{}: {e}", self.prog);
        SOFTWARE
    }

    pub(super) fn usage_error(&mut self, message: &str, usage: &str) -> i32 {
        let _ = write!(self.stderr, "{}: {message}\n\n{usage}", self.prog);
        USAGE
    }

    // 環境変数の値（空文字列は未設定扱い）。
    pub(super) fn lookup(&self, name: &str) -> Option<String> {
        (self.env)(name).filter(|v| !v.is_empty())
    }
}

/// 入力フィールド 1 つを指す型付きハンドル。
pub struct Slot<T>(pub(super) usize, pub(super) PhantomData<fn() -> T>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Slot<T> {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Text,
    Int,
    Float,
    Bool,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Bool => "boolean",
        }
    }
}

// 引数文字列をフィールド型の値へ変換する関数（`None` は零値）。
pub(super) type Decode = fn(Option<&[String]>, &str, bool) -> Result<Box<dyn Any>, String>;

pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) summary: &'static str,
    pub(super) flag: Option<&'static str>,
    pub(super) env: Option<&'static str>,
    pub(super) position: usize,
    pub(super) required: bool,
    pub(super) fallback: Option<&'static str>,
    pub(super) kind: Kind,
    // 残りの位置引数をすべて受け取る `Vec` か。
    pub(super) rest: bool,
    pub(super) type_label: &'static str,
    pub(super) decode: Decode,
}

impl Field {
    // 位置引数の表示名（camelCase を大文字スネークケースへ変換）。
    pub(super) fn label(&self) -> String {
        let mut b = String::new();
        for (i, c) in self.name.chars().enumerate() {
            if i > 0 && c.is_ascii_uppercase() {
                b.push('_');
            }
            b.extend(c.to_uppercase());
        }
        b
    }

    pub(super) fn source(&self) -> String {
        if self.position > 0 {
            format!("argument {}", self.label())
        } else if let Some(flag) = self.flag {
            format!("flag --{flag}")
        } else {
            format!("environment variable {}", self.env.unwrap_or_default())
        }
    }

    pub(super) fn shown(&self) -> String {
        if self.rest {
            format!("{}...", self.label())
        } else {
            self.label()
        }
    }
}

/// コマンドライン引数の定義と解釈。
pub struct Line {
    pub(super) command: &'static str,
    pub(super) summary: &'static str,
    pub(super) fields: Vec<Field>,
}
