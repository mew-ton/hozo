use super::*;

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

    pub(super) fn parse(&self, io: &Io<'_>) -> Result<Option<Values>, String> {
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
    pub(super) fn usage(&self, prog: &str) -> String {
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

pub(super) fn section(b: &mut String, title: &str, fields: &[&Field], left: impl Fn(&Field) -> String) {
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
    pub(super) values: Values,
}

pub(super) type Values = Vec<Option<Box<dyn Any>>>;

impl Read {
    /// フィールドの値を取り出す（二重取得や別 [`Line`] のスロットは panic）。
    pub fn take<T: 'static>(&mut self, field: Slot<T>) -> T {
        let value = self.values[field.0].take().expect("フィールドの値を、二度取り出した");
        *value.downcast::<T>().expect("フィールドの値の型が、行の型と違う")
    }
}

/// 例外 `E` の照合と終了コード・ペイロード JSON の生成。
pub struct Thrown {
    pub(super) code: i32,
    pub(super) value: Box<Match>,
}

pub(super) type Match = dyn Fn(&crate::Error, &mut Fields) -> Option<&'static str>;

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
    pub(super) entries: Vec<(&'static str, String)>,
    // `field` が一度でも呼ばれたか（引数を持つ例外か）。
    pub(super) called: bool,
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
    pub(super) fn object(&self) -> Option<String> {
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

pub(super) fn quote(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

// 2 行目以降を空白 2 つで字下げする。
pub(super) fn indent(s: &str) -> String {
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
