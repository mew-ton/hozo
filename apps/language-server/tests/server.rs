//! 公開する関数ごとのテスト。

use hozo_analyzer::generated::{Declared, Reference, Symbol, SymbolKind, Token};
use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};
use hozo_ir::generated::Program;
use hozo_language_server as server;
use hozo_language_server::types::{
    Diagnostic, Incoming, InitializeParams, Outbox, Position, PositionEncoding,
    PublishDiagnosticsParams, Range, TextDocumentIdentifier, TextDocumentPositionParams,
    VocabularyParams,
};
use hozo_runtime::testing::Suite;

mod drives;
mod hover;
mod members;
mod messages;
use messages::*;

mod cases;
use cases::*;
