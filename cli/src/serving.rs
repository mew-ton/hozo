//! 言語サーバーの通信（状態 `hozo.cli.editor`。CLI_REQ24、CLI_REQ25、CLI_REQ26）。

use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_language_server::generated::{
    Incoming, OpenDocument, PositionEncoding, PublishDiagnosticsParams,
};
use hozo_runtime::{json, Error, Json};

use crate::files::Files;
use crate::generated::{self, EditorState};
use crate::Cli;

/// クライアントとの通信の、読む側と、書く側。
pub struct Channel {
    pub input: Box<dyn Read>,
    pub output: Box<dyn Write>,
}

impl Channel {
    /// 読むものがなく、書いたものを捨てる通信。
    pub fn closed() -> Channel {
        Channel {
            input: Box::new(io::empty()),
            output: Box::new(io::sink()),
        }
    }
}

/// クライアントとの通信と、診断を求めるのに使うツール。
pub(crate) struct Editor {
    pub(crate) cwd: PathBuf,
    pub(crate) analyzer: Rc<dyn generated::HozoAnalyzerOps>,
    pub(crate) linter: Rc<dyn generated::HozoLintOps>,
    pub(crate) host: Rc<dyn generated::HozoPluginHostOps>,
    pub(crate) channel: RefCell<Channel>,
}

/// 通信をしない `editor`。診断を求めるための op に持たせる。
struct Silent;

impl EditorState for Silent {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(Vec::new())
    }

    fn serve(&self, _: &Option<String>) -> Result<(), Error> {
        Ok(())
    }
}

/// 診断を出し直すときに、プラグインに頼むか（CLI_REQ26）。
#[derive(PartialEq)]
enum Plugins {
    /// いつも頼む。
    Asked,
    /// 今の中身の診断を、覚えていなければ、頼む。
    Missing,
    /// 頼まない。今の中身の診断を、覚えていれば、使う。
    Remembered,
}

/// `hozo.toml` と、仕様のファイルと、語彙のファイル。
type Content = (Option<SourceFile>, Vec<SourceFile>, Vec<SourceFile>);

struct Session {
    /// プラグインに頼んだ診断と、そのときの中身。
    checked: Option<(Content, Vec<Diagnostic>)>,
    root: String,
    encoding: PositionEncoding,
    documents: Vec<OpenDocument>,
    published: Vec<PublishDiagnosticsParams>,
}

impl EditorState for Editor {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(Vec::new())
    }

    fn serve(&self, plugin_path: &Option<String>) -> Result<(), Error> {
        let mut channel = self.channel.borrow_mut();
        let Channel { input, output } = &mut *channel;
        let mut input = BufReader::new(input);
        let server = hozo_language_server::ops();
        let cwd = self.cwd.to_string_lossy().into_owned();
        let mut session = Session {
            root: cwd.clone(),
            encoding: PositionEncoding::Utf16,
            documents: Vec::new(),
            published: Vec::new(),
            checked: None,
        };
        while let Some(body) = frame(&mut input).map_err(Error::other)? {
            let root = session.root.clone();
            let plugins = match server.received(&body)? {
                Incoming::Initialize(message) => {
                    session.root = server.root_of(&message.params)?.unwrap_or(cwd.clone());
                    session.encoding = server.encoding(&message.params)?;
                    let result = server.capabilities(&session.encoding)?;
                    answer(output, &message.id, "result", &text(&result)?)?;
                    continue;
                }
                Incoming::Shutdown(message) => {
                    answer(output, &message.id, "result", "null")?;
                    continue;
                }
                Incoming::Unsupported(message) => {
                    if let Some(id) = message.id {
                        let error = r#"{"code":-32601,"message":"method not found"}"#;
                        answer(output, &id, "error", error)?;
                    }
                    continue;
                }
                Incoming::Symbols(message) => {
                    let uri = &message.params.text_document.uri;
                    let found = match server.open_at(&session.documents, &root, uri)? {
                        Some(open) => {
                            let file = SourceFile {
                                path: open.path,
                                content: open.content,
                            };
                            let outline = self.tools(&session).outlined(&file)?;
                            server.symbols(&session.encoding, &file.content, &outline)?
                        }
                        None => Vec::new(),
                    };
                    answer(output, &message.id, "result", &text(&found)?)?;
                    continue;
                }
                Incoming::Definition(message) => {
                    let found = self.tools(&session).referenced(plugin_path).ok();
                    let found = match found {
                        Some(found) => server.definition(
                            &root,
                            &session.encoding,
                            &message.params,
                            &found.references,
                            &[found.sources, found.vocabulary].concat(),
                        )?,
                        None => None,
                    };
                    let result = match found {
                        Some(location) => text(&location)?,
                        None => "null".to_string(),
                    };
                    answer(output, &message.id, "result", &result)?;
                    continue;
                }
                Incoming::Hover(message) => {
                    let found = self.tools(&session).explained(plugin_path).ok();
                    let found = match found {
                        Some(found) => server.hover(
                            &root,
                            &session.encoding,
                            &message.params,
                            &found.known.references,
                            &found.program,
                            &[found.known.sources, found.known.vocabulary].concat(),
                        )?,
                        None => None,
                    };
                    let result = match found {
                        Some(hover) => text(&hover)?,
                        None => "null".to_string(),
                    };
                    answer(output, &message.id, "result", &result)?;
                    continue;
                }
                Incoming::Vocabulary(message) => {
                    let found = self.tools(&session).referenced(plugin_path).ok();
                    let found = match found {
                        Some(found) => server.vocabulary(&message.params, &found.vocabulary)?,
                        None => None,
                    };
                    let result = match found {
                        Some(result) => text(&result)?,
                        None => "null".to_string(),
                    };
                    answer(output, &message.id, "result", &result)?;
                    continue;
                }
                Incoming::Exit(_) => break,
                Incoming::Initialized(_) => Plugins::Remembered,
                Incoming::Saved(_) => Plugins::Asked,
                Incoming::Watched(_) => Plugins::Missing,
                Incoming::Opened(message) => {
                    session.documents =
                        server.opened(&session.documents, &root, &message.params)?;
                    Plugins::Missing
                }
                Incoming::Changed(message) => {
                    session.documents =
                        server.changed(&session.documents, &root, &message.params)?;
                    Plugins::Remembered
                }
                Incoming::Closed(message) => {
                    session.documents =
                        server.closed(&session.documents, &root, &message.params)?;
                    Plugins::Remembered
                }
            };
            self.republish(&server, &mut session, plugin_path, plugins, output)?;
        }
        Ok(())
    }
}

impl Editor {
    /// 開いている文書を、ディスクより優先して読む op。
    fn tools(&self, session: &Session) -> generated::Impl {
        let open = session.documents.iter();
        let open: Vec<(String, String)> = open
            .map(|each| (each.path.clone(), each.content.clone()))
            .collect();
        generated::Impl::new(
            Rc::new(Cli),
            Rc::new(Files::overlaid(&PathBuf::from(&session.root), &open)),
            Rc::new(Silent),
            Rc::new(Cli),
            Rc::new(Cli),
            Rc::new(Cli),
            self.analyzer.clone(),
            Rc::new(hozo_config::ops()),
            Rc::new(hozo_coverage::ops()),
            self.linter.clone(),
            self.host.clone(),
            Rc::new(hozo_transpile::ops()),
        )
    }

    /// 診断を出し直す（CLI_REQ25）。
    fn republish(
        &self,
        server: &hozo_language_server::generated::Impl,
        session: &mut Session,
        plugin_path: &Option<String>,
        plugins: Plugins,
        output: &mut dyn Write,
    ) -> Result<(), Error> {
        let tools = self.tools(session);
        let Ok(inspection) = tools.inspected(plugin_path) else {
            return Ok(());
        };
        let content = (inspection.config, inspection.sources, inspection.vocabulary);
        let remembered = session.checked.as_ref();
        let remembered = remembered.filter(|(checked, _)| *checked == content);
        let diagnostics = match (plugins, remembered) {
            (Plugins::Asked, _) | (Plugins::Missing, None) => {
                let found = match tools.diagnosed(plugin_path) {
                    Ok(found) => found,
                    Err(error) => {
                        let mut own = inspection.diagnostics;
                        own.push(server.interrupted(&crate::text::told(&error))?);
                        own
                    }
                };
                session.checked = Some((content.clone(), found.clone()));
                found
            }
            (_, Some((_, found))) => found.clone(),
            (Plugins::Remembered, None) => inspection.diagnostics,
        };
        let files = [content.1, content.2].concat();
        let outbox = server.published(
            &session.root,
            &session.encoding,
            &diagnostics,
            &files,
            &session.published,
        )?;
        for params in &outbox.send {
            let params = text(params)?;
            let body = format!(
                r#"{{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{params}}}"#
            );
            write(output, &body)?;
        }
        session.published = outbox.current;
        Ok(())
    }
}

/// メッセージ一つの本文。入力が終わったか、`Content-Length` を読めなければ、ない。
fn frame(input: &mut dyn BufRead) -> io::Result<Option<String>> {
    let mut length: Option<usize> = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length:") {
            length = value.trim().parse().ok();
        }
    }
    let Some(length) = length else {
        return Ok(None);
    };
    let mut body = vec![0; length];
    match input.read_exact(&mut body) {
        Ok(()) => Ok(Some(String::from_utf8_lossy(&body).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

fn text<T: Json>(value: &T) -> Result<String, Error> {
    json::to_string(value).map_err(Error::other)
}

/// 要求 `id` への答えを書く。`key` は `result` か `error`。
fn answer(output: &mut dyn Write, id: &str, key: &str, value: &str) -> Result<(), Error> {
    write(
        output,
        &format!(r#"{{"jsonrpc":"2.0","id":{id},"{key}":{value}}}"#),
    )
}

fn write(output: &mut dyn Write, body: &str) -> Result<(), Error> {
    let sent = write!(output, "Content-Length: {}\r\n\r\n{body}", body.len());
    sent.and_then(|()| output.flush()).map_err(Error::other)
}
