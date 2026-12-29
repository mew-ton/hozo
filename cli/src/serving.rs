//! 言語サーバーの通信（状態 `hozo.cli.editor`。CLI_REQ24、CLI_REQ25、CLI_REQ26）。

use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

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
    pub input: Box<dyn Read + Send>,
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

/// 解析、リンター、プラグインの実行。
pub struct Workers {
    pub analyzer: Rc<dyn generated::HozoAnalyzerOps>,
    pub linter: Rc<dyn generated::HozoLintOps>,
    pub host: Rc<dyn generated::HozoPluginHostOps>,
}

/// 別のスレッドで使う [`Workers`] を作る。`Rc` はスレッドをまたげないので、使うスレッドの中で呼ぶ。
pub type Background = Arc<dyn Fn() -> Workers + Send + Sync>;

/// クライアントとの通信と、診断を求めるのに使うツール。
pub(crate) struct Editor {
    pub(crate) cwd: PathBuf,
    pub(crate) workers: Workers,
    pub(crate) background: Background,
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

/// 読むスレッドと、プラグインに頼むスレッドが、送るもの。
enum Event {
    Message(String),
    /// 入力が終わった。読めなかったときは、その誤り。
    Ended(Option<io::Error>),
    /// プラグインに頼んだ答え: 頼んだ中身と、診断か、配線 `diagnosed` の誤りの文。配線 `inspected` が誤りで終われば、ない。
    Checked(Option<(Content, Result<Vec<Diagnostic>, String>)>),
}

struct Session {
    /// プラグインに頼んだ診断と、そのときの中身。
    checked: Option<(Content, Vec<Diagnostic>)>,
    /// プラグインに頼んでいる中身。
    asking: Option<Content>,
    /// 今の答えが来た後で、もう一度頼む。
    owed: bool,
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

    #[allow(clippy::too_many_lines)]
    fn serve(&self, plugin_path: &Option<String>) -> Result<(), Error> {
        let mut channel = self.channel.borrow_mut();
        let input = std::mem::replace(&mut channel.input, Box::new(io::empty()));
        let output = &mut channel.output;
        let (events, inbox) = mpsc::channel();
        let read = events.clone();
        thread::spawn(move || {
            let mut input = BufReader::new(input);
            loop {
                let event = match frame(&mut input) {
                    Ok(Some(body)) => Event::Message(body),
                    Ok(None) => Event::Ended(None),
                    Err(error) => Event::Ended(Some(error)),
                };
                let ended = matches!(event, Event::Ended(_));
                if read.send(event).is_err() || ended {
                    return;
                }
            }
        });
        let server = hozo_language_server::ops();
        let cwd = self.cwd.to_string_lossy().into_owned();
        let mut session = Session {
            root: cwd.clone(),
            encoding: PositionEncoding::Utf16,
            documents: Vec::new(),
            published: Vec::new(),
            checked: None,
            asking: None,
            owed: false,
        };
        let asker = Asker {
            background: self.background.clone(),
            plugin_path: plugin_path.clone(),
            events,
        };
        loop {
            let body = match inbox.recv().map_err(Error::other)? {
                Event::Message(body) => body,
                Event::Ended(Some(error)) => return Err(Error::other(error)),
                Event::Ended(None) => break,
                Event::Checked(found) => {
                    self.checked(&server, &mut session, &asker, found, output)?;
                    continue;
                }
            };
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
                Incoming::Exit(_) => return Ok(()),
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
            self.republish(&server, &mut session, &asker, plugins, output)?;
        }
        while session.asking.is_some() {
            if let Event::Checked(found) = inbox.recv().map_err(Error::other)? {
                self.checked(&server, &mut session, &asker, found, output)?;
            }
        }
        Ok(())
    }
}

/// 開いている文書を、ディスクより優先して読む op。
fn tools(root: &str, documents: &[OpenDocument], workers: &Workers) -> generated::Impl {
    let open: Vec<(String, String)> = documents
        .iter()
        .map(|each| (each.path.clone(), each.content.clone()))
        .collect();
    generated::Impl::new(
        Rc::new(Cli),
        Rc::new(Files::overlaid(&PathBuf::from(root), &open)),
        Rc::new(Silent),
        Rc::new(Cli),
        Rc::new(Cli),
        Rc::new(Cli),
        workers.analyzer.clone(),
        Rc::new(hozo_config::ops()),
        Rc::new(hozo_coverage::ops()),
        workers.linter.clone(),
        workers.host.clone(),
        Rc::new(hozo_transpile::ops()),
    )
}

/// プラグインに、裏で頼む（CLI_REQ26）。
struct Asker {
    background: Background,
    plugin_path: Option<String>,
    events: Sender<Event>,
}

impl Asker {
    /// 今の文書の中身で頼む。答えは、`Event::Checked` で届く。
    fn ask(&self, session: &Session) {
        let background = self.background.clone();
        let plugin_path = self.plugin_path.clone();
        let events = self.events.clone();
        let root = session.root.clone();
        let documents = session.documents.clone();
        thread::spawn(move || {
            let tools = tools(&root, &documents, &background());
            let found = tools.inspected(&plugin_path).ok().map(|inspection| {
                let content = (inspection.config, inspection.sources, inspection.vocabulary);
                let found = tools.diagnosed(&plugin_path);
                (content, found.map_err(|error| crate::text::told(&error)))
            });
            let _ = events.send(Event::Checked(found));
        });
    }
}

impl Editor {
    fn tools(&self, session: &Session) -> generated::Impl {
        tools(&session.root, &session.documents, &self.workers)
    }

    /// 診断を出し直す（CLI_REQ25）。出した後で、`plugins` に従って、プラグインに頼む（CLI_REQ26）。
    fn republish(
        &self,
        server: &hozo_language_server::generated::Impl,
        session: &mut Session,
        asker: &Asker,
        plugins: Plugins,
        output: &mut dyn Write,
    ) -> Result<(), Error> {
        let Ok(inspection) = self.tools(session).inspected(&asker.plugin_path) else {
            return Ok(());
        };
        let content = (inspection.config, inspection.sources, inspection.vocabulary);
        let remembered = session.checked.as_ref();
        let remembered = remembered.filter(|(checked, _)| *checked == content);
        let wanted = match plugins {
            Plugins::Asked => true,
            Plugins::Missing => remembered.is_none(),
            Plugins::Remembered => false,
        };
        let diagnostics = match remembered {
            Some((_, found)) => found.clone(),
            None => inspection.diagnostics,
        };
        self.publish(server, session, &diagnostics, &content, output)?;
        if wanted {
            match &session.asking {
                None => {
                    asker.ask(session);
                    session.asking = Some(content);
                }
                Some(asking) if *asking == content && plugins != Plugins::Asked => {}
                Some(_) => session.owed = true,
            }
        }
        Ok(())
    }

    /// プラグインに頼んだ答え `found` を受け取る（CLI_REQ26）。
    fn checked(
        &self,
        server: &hozo_language_server::generated::Impl,
        session: &mut Session,
        asker: &Asker,
        found: Option<(Content, Result<Vec<Diagnostic>, String>)>,
        output: &mut dyn Write,
    ) -> Result<(), Error> {
        session.asking = None;
        let now = self.tools(session).inspected(&asker.plugin_path).ok();
        if let (Some((content, found)), Some(now)) = (found, &now) {
            let current = (
                now.config.clone(),
                now.sources.clone(),
                now.vocabulary.clone(),
            );
            if content == current {
                let found = match found {
                    Ok(found) => found,
                    Err(reason) => {
                        let mut own = now.diagnostics.clone();
                        own.push(server.interrupted(&reason)?);
                        own
                    }
                };
                self.publish(server, session, &found, &content, output)?;
                session.checked = Some((content, found));
            }
        }
        if session.owed {
            session.owed = false;
            if let Some(now) = now {
                asker.ask(session);
                session.asking = Some((now.config, now.sources, now.vocabulary));
            }
        }
        Ok(())
    }

    /// 診断 `diagnostics` を、前に出したものとの違いだけ、書く。
    fn publish(
        &self,
        server: &hozo_language_server::generated::Impl,
        session: &mut Session,
        diagnostics: &[Diagnostic],
        content: &Content,
        output: &mut dyn Write,
    ) -> Result<(), Error> {
        let files = [content.1.clone(), content.2.clone()].concat();
        let outbox = server.published(
            &session.root,
            &session.encoding,
            &diagnostics.to_vec(),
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
