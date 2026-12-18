package lsp

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"os"
	"strconv"
	"time"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/lsp/protocol"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
)

// pluginChecks は裏で実行するプラグイン check の状態（run の goroutine のみが触る）。
// 既定の allowed は false で、クライアントの明示許可があるまで起動しない。
type pluginChecks struct {
	allowed  bool
	content  string // 直近の解析の fingerprint
	answer   *project.Project
	answerOf string // answer に対応する fingerprint（content と一致する間のみ使用）

	running   bool
	runningOf string
	cancel    context.CancelFunc
	// queued は実行中の check が終わった後に開始する最新 1 件の要求。
	queued *checkRequest

	results chan checkResult
	quit    chan struct{}
}

type checkRequest struct {
	content string
	overlay map[string][]byte
}

type checkResult struct {
	proj     *project.Project
	content  string
	canceled bool
}

// fingerprint は解析 p が読んだ全ファイル（語彙含む）と hozo.toml の内容ハッシュ。
func fingerprint(p *project.Project) string {
	h := sha256.New()
	put := func(name string, content []byte) {
		h.Write([]byte(strconv.Itoa(len(name)) + ":" + name + ":" + strconv.Itoa(len(content)) + ":"))
		h.Write(content)
	}
	for i := 0; i < p.Files.Len(); i++ {
		id := source.FileID(i)
		put(p.Files.Path(id), p.Files.Content(id))
	}
	if p.Config != nil && p.Config.Path != "" {
		if b, err := os.ReadFile(p.Config.Path); err == nil {
			put("hozo.toml", b)
		}
	}
	return hex.EncodeToString(h.Sum(nil))
}

// diagnosticProject は現在の内容に対応するプラグイン check 結果があればそれを、なければ直近の通常解析を返す。
func (s *server) diagnosticProject() *project.Project {
	if c := &s.checks; c.answer != nil && c.answerOf == c.content {
		return c.answer
	}
	return s.proj
}

func (s *server) contentChanged(content string) {
	c := &s.checks
	c.content = content
	if c.running && c.runningOf != content {
		c.cancel()
	}
	if c.queued != nil && c.queued.content != content {
		c.queued = nil
	}
}

func (s *server) needsPluginChecks() bool {
	p := s.proj
	if !s.checks.allowed || p == nil || p.NoConfig {
		return false
	}
	if errs, _ := diag.Count(p.Diags); errs > 0 {
		return false
	}
	return p.NeedsPlugins()
}

// requestPluginChecks は現在の内容に対するプラグイン check を要求する。
// force（didSave）はキャッシュ済みの同一内容でも再実行する。
func (s *server) requestPluginChecks(force bool) {
	c := &s.checks
	if s.shutdown || !s.needsPluginChecks() {
		return
	}
	if c.running && c.runningOf == c.content {
		return
	}
	if c.queued != nil && c.queued.content == c.content {
		return
	}
	if !force && c.answer != nil && c.answerOf == c.content {
		return
	}
	overlay := make(map[string][]byte, len(s.overlay))
	for k, v := range s.overlay {
		overlay[k] = v
	}
	req := &checkRequest{content: c.content, overlay: overlay}
	if c.running {
		c.cancel()
		c.queued = req
		return
	}
	s.startPluginChecks(req)
}

func (s *server) startPluginChecks(req *checkRequest) {
	c := &s.checks
	ctx, cancel := context.WithCancel(context.Background())
	c.running, c.runningOf, c.cancel = true, req.content, cancel
	s.log.Printf("plugin check: start")
	opts := s.loadOptions(req.overlay, ctx)
	results, quit := c.results, c.quit
	go func() {
		p := project.LoadWith(opts)
		r := checkResult{proj: p, content: fingerprint(p), canceled: ctx.Err() != nil}
		select {
		case results <- r:
		case <-quit:
		}
	}()
}

func (s *server) pluginCheckDone(r checkResult) {
	c := &s.checks
	c.running, c.runningOf = false, ""
	c.cancel()
	c.cancel = nil
	if r.canceled {
		s.log.Printf("plugin check: canceled")
	} else if !c.allowed {
		s.log.Printf("plugin check: 許されていないので、答えを捨てる")
	} else {
		if r.proj.RunErr != nil {
			s.log.Printf("plugin check: %v", r.proj.RunErr)
		}
		s.log.Printf("plugin check: done, %d diagnostics", len(r.proj.Diags))
		c.answer, c.answerOf = r.proj, r.content
		if r.content == c.content && s.initialized && !s.shutdown {
			s.publishAll()
		}
	}
	if req := c.queued; req != nil {
		c.queued = nil
		if req.content == c.content && !s.shutdown {
			s.startPluginChecks(req)
		}
	}
}

func (s *server) stopPluginChecks() {
	c := &s.checks
	c.queued = nil
	if c.running {
		c.cancel()
		// exitWait <= 0 で select に入ると両方準備済みのときに非決定になるため、待機自体を省く。
		stopped := false
		if exitWait > 0 {
			select {
			case <-c.results:
				stopped = true
			case <-time.After(exitWait):
			}
		}
		if !stopped {
			s.log.Printf("plugin check: 止まるのを、待ちきれなかった")
		}
		c.running = false
	}
	close(c.quit)
}

func pluginChecksOption(raw json.RawMessage) (allowed, ok bool) {
	var obj map[string]json.RawMessage
	if err := json.Unmarshal(raw, &obj); err != nil || obj == nil {
		return false, false
	}
	v, has := obj["pluginChecks"]
	if !has {
		return false, false
	}
	if err := json.Unmarshal(v, &allowed); err != nil || string(v) == "null" {
		return false, false
	}
	return allowed, true
}

func (s *server) setPluginChecksAllowed(allowed bool) {
	c := &s.checks
	if c.allowed == allowed {
		return
	}
	c.allowed = allowed
	s.log.Printf("plugin check: allowed=%v", allowed)
	if allowed {
		if s.proj != nil {
			s.requestPluginChecks(false)
		}
		return
	}
	if c.running {
		c.cancel()
	}
	c.queued = nil
	c.answer, c.answerOf = nil, ""
	if s.proj != nil && !s.shutdown {
		s.publishAll()
	}
}

func (s *server) didChangeConfiguration(p protocol.DidChangeConfigurationParams) {
	var settings map[string]json.RawMessage
	if err := json.Unmarshal(p.Settings, &settings); err != nil || settings == nil {
		return
	}
	if allowed, ok := pluginChecksOption(settings["hozo"]); ok {
		s.setPluginChecksAllowed(allowed)
	}
}
