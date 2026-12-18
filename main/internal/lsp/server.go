package lsp

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"log"
	"path/filepath"
	"sort"
	"sync"
	"time"

	"github.com/mew-ton/hozo/main/internal/lsp/jsonrpc"
	"github.com/mew-ton/hozo/main/internal/lsp/protocol"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/main/internal/vocab"
)

// Options は Serve の設定。
type Options struct {
	// Root はクライアントが rootUri / workspaceFolders を送らないときのワークスペース（空なら作業ディレクトリ）。
	Root string
	// ConfigPath は hozo.toml のパス（空ならワークスペースから親へ探索、相対ならワークスペース基準）。
	ConfigPath string
	// Log はログ出力先（nil なら破棄。標準エラーには書かない）。
	Log io.Writer
	// CacheDir はプラグイン WASM のコンパイルキャッシュ先（空なら既定の場所）。
	CacheDir string
	// PluginPath と Home はプラグイン探索に使う外部パス（空なら探索しない）。
	PluginPath string
	Home       string
}

// テストから短縮できるよう変数にしている。
var (
	debounceDelay = 150 * time.Millisecond
	exitWait      = 5 * time.Second
)

// Serve は exit を受けるか in が閉じるまで LSP サーバーを動かす。
// 要求・タイマー・プラグイン check 結果は単一の goroutine で順に処理し、読み書きエラーはログに残して常に nil を返す。
func Serve(in io.Reader, out io.Writer, opts Options) error {
	s := newServer(in, out, opts)
	s.run()
	return nil
}

// server は 1 接続の状態（run の goroutine のみが触る）。
type server struct {
	reader *jsonrpc.Reader
	writer *jsonrpc.Writer
	log    *log.Logger
	logW   io.Writer
	opts   Options

	initialized  bool
	shutdown     bool
	enc          encoding
	root         string
	dynamicWatch bool
	nextID       int64

	// overlay は開いている文書の最新内容（キーは絶対パス）。docs は URI → overlay キー。
	overlay map[string][]byte
	docs    map[string]string
	proj    *project.Project
	fileIDs map[string]source.FileID

	// 解析ごとに破棄するキャッシュ群。
	asts        map[source.FileID]*ast.File
	declIdx     map[source.FileID][]declEntry
	pendingTags map[source.FileID][]pendingTag
	docRefIdx   map[source.FileID][]declEntry
	declNS      map[string]string

	// published は URI ごとに直近で送った診断 JSON（重複送信の抑止用）。
	published map[string]string

	timer   *time.Timer
	pending bool

	checks pluginChecks
}

func newServer(in io.Reader, out io.Writer, opts Options) *server {
	logW := opts.Log
	if logW == nil {
		logW = io.Discard
	}
	// 裏のプラグイン check の標準エラー出力と競合しないよう直列化する。
	logW = &lockedWriter{w: logW}
	return &server{
		reader:    jsonrpc.NewReader(in),
		writer:    jsonrpc.NewWriter(out),
		log:       log.New(logW, "", log.Ltime|log.Lmicroseconds),
		logW:      logW,
		checks:    pluginChecks{results: make(chan checkResult, 1), quit: make(chan struct{})},
		opts:      opts,
		enc:       encUTF16,
		overlay:   map[string][]byte{},
		docs:      map[string]string{},
		published: map[string]string{},
	}
}

type lockedWriter struct {
	mu sync.Mutex
	w  io.Writer
}

func (l *lockedWriter) Write(p []byte) (int, error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	return l.w.Write(p)
}

type incoming struct {
	msg *jsonrpc.Message
	err error
}

func (s *server) run() {
	msgs := make(chan incoming)
	done := make(chan struct{})
	defer close(done)
	defer s.stopPluginChecks()
	go func() {
		for {
			m, err := s.reader.ReadMessage()
			select {
			case msgs <- incoming{m, err}:
			case <-done:
				return
			}
			var rpcErr *jsonrpc.Error
			if err != nil && !errors.As(err, &rpcErr) {
				return
			}
		}
	}()
	for {
		select {
		case in := <-msgs:
			if in.err != nil {
				var rpcErr *jsonrpc.Error
				if errors.As(in.err, &rpcErr) {
					s.send(jsonrpc.NewErrorResponse(jsonrpc.ID{}, rpcErr))
					continue
				}
				if in.err != io.EOF {
					s.log.Printf("read: %v", in.err)
				}
				s.stopTimer()
				return
			}
			if s.handle(in.msg) {
				s.stopTimer()
				return
			}
		case <-s.timerC():
			s.pending = false
			s.reanalyze()
		case r := <-s.checks.results:
			s.pluginCheckDone(r)
		}
	}
}

func (s *server) send(m *jsonrpc.Message) {
	if err := s.writer.WriteMessage(m); err != nil {
		s.log.Printf("write: %v", err)
	}
}

func (s *server) reply(id jsonrpc.ID, result any) {
	m, err := jsonrpc.NewResponse(id, result)
	if err != nil {
		s.replyError(id, jsonrpc.NewError(jsonrpc.CodeInternalError, "%v", err))
		return
	}
	s.send(m)
}

func (s *server) replyError(id jsonrpc.ID, e *jsonrpc.Error) {
	s.send(jsonrpc.NewErrorResponse(id, e))
}

func (s *server) notify(method string, params any) {
	m, err := jsonrpc.NewNotification(method, params)
	if err != nil {
		s.log.Printf("notify %s: %v", method, err)
		return
	}
	s.send(m)
}

func (s *server) request(method string, params any) {
	s.nextID++
	m, err := jsonrpc.NewRequest(jsonrpc.NumberID(s.nextID), method, params)
	if err != nil {
		s.log.Printf("request %s: %v", method, err)
		return
	}
	s.send(m)
}

func (s *server) handle(m *jsonrpc.Message) (exit bool) {
	switch {
	case m.IsResponse():
		if m.Error != nil {
			s.log.Printf("response %s: error %d %s", m.ID, m.Error.Code, m.Error.Message)
		}
		return false
	case m.IsRequest():
		s.handleRequest(m)
		return false
	default:
		return s.handleNotification(m)
	}
}

func (s *server) handleRequest(m *jsonrpc.Message) {
	s.log.Printf("request %s %s", m.ID, m.Method)
	if m.Method == protocol.MethodInitialize {
		if s.initialized {
			s.replyError(m.ID, jsonrpc.NewError(jsonrpc.CodeInvalidRequest, "already initialized"))
			return
		}
		s.initialize(m)
		return
	}
	if !s.initialized {
		s.replyError(m.ID, jsonrpc.NewError(jsonrpc.CodeServerNotInitialized, "not initialized"))
		return
	}
	if s.shutdown && m.Method != protocol.MethodShutdown {
		s.replyError(m.ID, jsonrpc.NewError(jsonrpc.CodeInvalidRequest, "shutting down"))
		return
	}
	switch m.Method {
	case protocol.MethodShutdown:
		s.shutdown = true
		s.stopTimer()
		if s.checks.running {
			s.checks.cancel() // 完了待ちは終了時の stopPluginChecks に任せる。
		}
		s.checks.queued = nil
		s.reply(m.ID, nil)
	case protocol.MethodDefinition:
		var params protocol.TextDocumentPositionParams
		if !s.params(m, &params) {
			return
		}
		s.reply(m.ID, s.definition(params))
	case protocol.MethodHover:
		var params protocol.TextDocumentPositionParams
		if !s.params(m, &params) {
			return
		}
		s.reply(m.ID, s.hover(params))
	case protocol.MethodDocumentSymbol:
		var params protocol.DocumentSymbolParams
		if !s.params(m, &params) {
			return
		}
		s.reply(m.ID, s.documentSymbols(params))
	case protocol.MethodVocabulary:
		var params protocol.VocabularyParams
		if !s.params(m, &params) {
			return
		}
		res, err := s.vocabulary(params)
		if err != nil {
			s.replyError(m.ID, err)
			return
		}
		s.reply(m.ID, res)
	default:
		s.replyError(m.ID, jsonrpc.NewError(jsonrpc.CodeMethodNotFound, "unknown method %s", m.Method))
	}
}

func (s *server) params(m *jsonrpc.Message, v any) bool {
	if err := m.UnmarshalParams(v); err != nil {
		s.replyError(m.ID, jsonrpc.NewError(jsonrpc.CodeInvalidParams, "%s: %v", m.Method, err))
		return false
	}
	return true
}

func (s *server) handleNotification(m *jsonrpc.Message) (exit bool) {
	s.log.Printf("notification %s", m.Method)
	if m.Method == protocol.MethodExit {
		return true
	}
	if !s.initialized || m.Method == protocol.MethodCancelRequest {
		return false // $/cancelRequest は受理して無視する
	}
	var err error
	switch m.Method {
	case protocol.MethodInitialized:
		s.initializedNotification()
	case protocol.MethodDidOpen:
		var p protocol.DidOpenTextDocumentParams
		if err = m.UnmarshalParams(&p); err == nil {
			s.didOpen(p)
		}
	case protocol.MethodDidChange:
		var p protocol.DidChangeTextDocumentParams
		if err = m.UnmarshalParams(&p); err == nil {
			s.didChange(p)
		}
	case protocol.MethodDidClose:
		var p protocol.DidCloseTextDocumentParams
		if err = m.UnmarshalParams(&p); err == nil {
			s.didClose(p)
		}
	case protocol.MethodDidSave:
		var p protocol.DidSaveTextDocumentParams
		if err = m.UnmarshalParams(&p); err == nil {
			s.didSave(p)
		}
	case protocol.MethodDidChangeWatchedFiles:
		s.reanalyze()
		s.requestPluginChecks(false)
	case protocol.MethodDidChangeConfiguration:
		var p protocol.DidChangeConfigurationParams
		if err = m.UnmarshalParams(&p); err == nil {
			s.didChangeConfiguration(p)
		}
	}
	if err != nil {
		s.log.Printf("%s: bad params: %v", m.Method, err)
	}
	return false
}

func (s *server) initialize(m *jsonrpc.Message) {
	var params protocol.InitializeParams
	if !s.params(m, &params) {
		return
	}
	root := ""
	if params.RootURI != nil && *params.RootURI != "" {
		if p, ok := uriToFilePath(*params.RootURI); ok {
			root = p
		}
	}
	if root == "" && len(params.WorkspaceFolders) > 0 {
		if p, ok := uriToFilePath(params.WorkspaceFolders[0].URI); ok {
			root = p
		}
	}
	if root == "" && params.RootPath != nil {
		root = *params.RootPath
	}
	if root == "" {
		root = s.opts.Root
	}
	if root == "" {
		root = "."
	}
	if abs, err := filepath.Abs(root); err == nil {
		root = abs
	}
	s.root = root
	if g := params.Capabilities.General; g != nil {
		s.enc = negotiate(g.PositionEncodings)
	}
	if w := params.Capabilities.Workspace; w != nil && w.DidChangeWatchedFiles != nil {
		s.dynamicWatch = w.DidChangeWatchedFiles.DynamicRegistration
	}
	if len(params.InitializationOptions) > 0 {
		allowed, ok := pluginChecksOption(params.InitializationOptions)
		if !ok && string(params.InitializationOptions) != "null" {
			s.log.Printf("initialize: initializationOptions に、真偽値の pluginChecks がない（プラグインは、起動しない）")
		}
		s.checks.allowed = allowed
	}
	s.initialized = true
	s.log.Printf("initialize: root=%s encoding=%s pluginChecks=%v", s.root, s.enc, s.checks.allowed)
	s.reply(m.ID, protocol.InitializeResult{
		Capabilities: protocol.ServerCapabilities{
			PositionEncoding: string(s.enc),
			TextDocumentSync: &protocol.TextDocumentSyncOptions{
				OpenClose: true,
				Change:    protocol.SyncFull,
				Save:      &protocol.SaveOptions{IncludeText: false},
			},
			DefinitionProvider:     true,
			HoverProvider:          true,
			DocumentSymbolProvider: true,
		},
		ServerInfo: &protocol.ServerInfo{Name: "hozoc"},
	})
}

func (s *server) initializedNotification() {
	if s.dynamicWatch {
		s.request(protocol.MethodRegisterCapability, protocol.RegistrationParams{
			Registrations: []protocol.Registration{{
				ID:     "hozo-watched-files",
				Method: protocol.MethodDidChangeWatchedFiles,
				RegisterOptions: protocol.DidChangeWatchedFilesRegistrationOptions{
					Watchers: []protocol.FileSystemWatcher{
						{GlobPattern: "**/hozo.toml", Kind: protocol.WatchCreate | protocol.WatchChange | protocol.WatchDelete},
						{GlobPattern: "**/*.hozo", Kind: protocol.WatchCreate | protocol.WatchChange | protocol.WatchDelete},
					},
				},
			}},
		})
	}
	s.reanalyze()
}

func (s *server) didOpen(p protocol.DidOpenTextDocumentParams) {
	key, ok := s.overlayKey(p.TextDocument.URI)
	if !ok {
		return
	}
	s.overlay[key] = []byte(p.TextDocument.Text)
	s.docs[p.TextDocument.URI] = key
	s.reanalyze()
	s.requestPluginChecks(false)
}

func (s *server) didChange(p protocol.DidChangeTextDocumentParams) {
	key, ok := s.docs[p.TextDocument.URI]
	if !ok {
		if key, ok = s.overlayKey(p.TextDocument.URI); !ok {
			return
		}
		s.docs[p.TextDocument.URI] = key
	}
	text := s.overlay[key]
	if text == nil {
		if id, ok := s.fileOf(p.TextDocument.URI); ok {
			text = s.proj.Files.Content(id)
		}
	}
	for _, c := range p.ContentChanges {
		text = s.enc.applyChange(text, c)
	}
	s.overlay[key] = text
	s.schedule()
}

func (s *server) didClose(p protocol.DidCloseTextDocumentParams) {
	key, ok := s.docs[p.TextDocument.URI]
	if !ok {
		return
	}
	delete(s.docs, p.TextDocument.URI)
	delete(s.overlay, key)
	s.reanalyze()
}

func (s *server) didSave(p protocol.DidSaveTextDocumentParams) {
	if p.Text != nil {
		if key, ok := s.docs[p.TextDocument.URI]; ok {
			s.overlay[key] = []byte(*p.Text)
		}
	}
	s.reanalyze()
	s.requestPluginChecks(true)
}

// overlayKey は URI を overlay キー（絶対パス）にする。読み取り専用の語彙文書は対象外。
func (s *server) overlayKey(uri string) (string, bool) {
	if vocab.IsVocab(uri) {
		return "", false
	}
	return uriToFilePath(uri)
}

func (s *server) schedule() {
	if s.timer == nil {
		s.timer = time.NewTimer(debounceDelay)
	} else {
		if !s.timer.Stop() && s.pending {
			select {
			case <-s.timer.C:
			default:
			}
		}
		s.timer.Reset(debounceDelay)
	}
	s.pending = true
}

func (s *server) timerC() <-chan time.Time {
	if s.timer == nil || !s.pending {
		return nil
	}
	return s.timer.C
}

func (s *server) stopTimer() {
	if s.timer != nil && s.pending {
		if !s.timer.Stop() {
			select {
			case <-s.timer.C:
			default:
			}
		}
	}
	s.pending = false
}

func (s *server) reanalyze() {
	s.stopTimer()
	if !s.initialized {
		return
	}
	overlay := make(map[string][]byte, len(s.overlay))
	for k, v := range s.overlay {
		overlay[k] = v
	}
	start := time.Now()
	// 打鍵ごとの応答性を保つため、通常解析ではプラグインを起動しない。
	s.proj = project.LoadWith(s.loadOptions(overlay, nil))
	s.fileIDs = make(map[string]source.FileID, s.proj.Files.Len())
	for i := 0; i < s.proj.Files.Len(); i++ {
		s.fileIDs[s.proj.Files.Path(source.FileID(i))] = source.FileID(i)
	}
	s.asts = map[source.FileID]*ast.File{}
	s.declIdx = map[source.FileID][]declEntry{}
	s.pendingTags = map[source.FileID][]pendingTag{}
	s.docRefIdx = map[source.FileID][]declEntry{}
	s.declNS = namespaceIndex(s.proj.Sema)
	s.log.Printf("analyzed %d files, %d diagnostics in %s", s.proj.Files.Len(), len(s.proj.Diags), time.Since(start))
	s.contentChanged(fingerprint(s.proj))
	s.publishAll()
}

// loadOptions は project.LoadWith の設定を返す。ctx == nil ならプラグイン無効の通常解析、非 nil なら裏の check。
func (s *server) loadOptions(overlay map[string][]byte, ctx context.Context) project.Options {
	return project.Options{
		Root:       s.root,
		ConfigPath: s.opts.ConfigPath,
		Overlay:    overlay,
		Stderr:     s.logW,
		CacheDir:   s.opts.CacheDir,
		PluginPath: s.opts.PluginPath,
		Home:       s.opts.Home,
		NoPlugins:  ctx == nil,
		Context:    ctx,
	}
}

// publishAll は前回送信と変化のあるファイルについてのみ publishDiagnostics を送る。
// 一度も診断を送っていないファイルへの空通知は、語彙や正常ファイルで初回通知が大量に並ぶのを避けるため省略する。
func (s *server) publishAll() {
	byURI := s.lspDiagnostics()
	uris := make([]string, 0, len(byURI)+len(s.published))
	seen := map[string]bool{}
	for uri := range byURI {
		seen[uri] = true
		uris = append(uris, uri)
	}
	for uri := range s.published {
		if !seen[uri] {
			uris = append(uris, uri)
		}
	}
	sort.Strings(uris)
	for _, uri := range uris {
		diags := byURI[uri]
		if diags == nil {
			diags = []protocol.Diagnostic{}
		}
		b, err := json.Marshal(diags)
		if err != nil {
			s.log.Printf("diagnostics %s: %v", uri, err)
			continue
		}
		prev, ok := s.published[uri]
		if !ok && len(diags) == 0 {
			continue
		}
		if ok && prev == string(b) {
			continue
		}
		s.published[uri] = string(b)
		s.notify(protocol.MethodPublishDiagnostics, protocol.PublishDiagnosticsParams{URI: uri, Diagnostics: diags})
	}
}

func (s *server) fileOf(uri string) (source.FileID, bool) {
	if s.proj == nil {
		return 0, false
	}
	path, ok := uriToPath(s.proj.Root, uri)
	if !ok {
		return 0, false
	}
	id, ok := s.fileIDs[path]
	return id, ok
}

func (s *server) location(sp source.Span) protocol.Location { return s.locationIn(s.proj, sp) }

func (s *server) locationIn(p *project.Project, sp source.Span) protocol.Location {
	fs := p.Files
	return protocol.Location{URI: pathToURI(p.Root, fs.Path(sp.File)), Range: s.enc.toRange(fs, sp)}
}

// vocabulary は hozo/vocabulary 要求に対し、プロジェクトに読み込まれた `hozo:` 語彙の内容を返す。
func (s *server) vocabulary(p protocol.VocabularyParams) (protocol.VocabularyResult, *jsonrpc.Error) {
	if !vocab.IsVocab(p.URI) {
		return protocol.VocabularyResult{}, jsonrpc.NewError(jsonrpc.CodeInvalidParams, "not a hozo: URI: %s", p.URI)
	}
	if id, ok := s.fileOf(p.URI); ok {
		return protocol.VocabularyResult{Content: string(s.proj.Files.Content(id))}, nil
	}
	return protocol.VocabularyResult{}, jsonrpc.NewError(jsonrpc.CodeInvalidParams, "unknown vocabulary: %s", p.URI)
}

func (s *server) configURI() string { return configURIOf(s.proj) }

func configURIOf(p *project.Project) string {
	if p.Config != nil && p.Config.Path != "" {
		return fileURI(p.Config.Path)
	}
	return fileURI(filepath.Join(p.Root, "hozo.toml"))
}

func (e encoding) String() string { return string(e) }
