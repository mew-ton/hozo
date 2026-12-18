package plugin

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"sync"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

var (
	ErrCrashed         = errors.New("hozo.compiler.Crashed")
	ErrMalformedOutput = errors.New("hozo.compiler.MalformedOutput")
)

// CrashedError はプラグイン起動失敗・WASM トラップ・非想定終了コードを表す。
type CrashedError struct {
	Plugin   string
	ExitCode int // 起動失敗・終了コードなしの場合は -1
	Err      error
}

func (e *CrashedError) Error() string {
	if e.Err != nil {
		return fmt.Sprintf("プラグイン %s を動かせない: %v", e.Plugin, e.Err)
	}
	return fmt.Sprintf("プラグイン %s が異常終了した（終了コード %d）", e.Plugin, e.ExitCode)
}

func (e *CrashedError) Unwrap() error { return ErrCrashed }

// MalformedOutputError はプラグイン出力がプロトコル JSON 規約を満たさないエラー。
type MalformedOutputError struct {
	Plugin   string
	ExitCode int
	Reason   string
	Err      error
}

func (e *MalformedOutputError) Error() string {
	s := fmt.Sprintf("プラグイン %s の出力が約束した形でない: %s", e.Plugin, e.Reason)
	if e.Err != nil {
		s += ": " + e.Err.Error()
	}
	return s
}

func (e *MalformedOutputError) Unwrap() error { return ErrMalformedOutput }

const (
	CodeProtocol    = "protocol"    // MAN_REQ1
	CodeUnsupported = "unsupported" // MAN_REQ4
)

// PluginError は終了コード 2 で返されたプロトコル拒否応答（protocol / unsupported）。
type PluginError struct {
	Plugin  string
	Code    string
	Message string
}

func (e *PluginError) Error() string {
	return fmt.Sprintf("プラグイン %s: %s: %s", e.Plugin, e.Code, e.Message)
}

// Diagnostic は PluginError を MAN_REQ1 / MAN_REQ4 の診断へ変換する。
func (e *PluginError) Diagnostic(file string) diag.Diagnostic {
	code := "MAN_REQ4"
	msg := fmt.Sprintf("プラグイン %s はこの direction かトランスパイラを実装していない: %s", e.Plugin, e.Message)
	if e.Code == CodeProtocol {
		code = "MAN_REQ1"
		msg = fmt.Sprintf("プラグイン %s の protocol が合わない: %s", e.Plugin, e.Message)
	}
	return diag.Diagnostic{Severity: diag.Error, Code: code, Message: msg, File: file}
}

type errorResponse struct {
	Error *struct {
		Code    string `json:"code"`
		Message string `json:"message"`
	} `json:"error"`
}

// Runner はプラグイン WASM の実行設定。
type Runner struct {
	// Stderr はプラグイン標準エラーの出力先（nil なら os.Stderr、行頭に "[<名前>] " を付与）。
	Stderr io.Writer
	// Context は途中中断用のコンテキスト。中断可能な Context を渡すと割込対応 WASM 実行を使うため低速になる。
	Context context.Context
	// CacheDir は WASM コンパイルキャッシュのベースディレクトリ（空なら os.UserCacheDir/hozo）。
	CacheDir string
}

// runMu はプラグイン起動の直列化と engines キャッシュの排他を兼ねる。
var runMu sync.Mutex

// Run は wasm をサンドボックス（stdio・固定時計・固定乱数のみ、FS/通信/環境変数なし）で実行し、
// req を JSON で渡して標準出力を resp へ読み込む。
func (r Runner) Run(name, wasm string, req any, resp any) error {
	runMu.Lock()
	defer runMu.Unlock()

	input, err := ir.Marshal(req)
	if err != nil {
		return fmt.Errorf("plugin: 要求を JSON にできない: %w", err)
	}
	ctx := r.Context
	if ctx == nil {
		ctx = context.Background()
	}
	if err := ctx.Err(); err != nil {
		return err
	}
	stderr := r.Stderr
	if stderr == nil {
		stderr = os.Stderr
	}
	var stdout bytes.Buffer
	errOut := &prefixWriter{w: stderr, prefix: "[" + name + "] "}
	exitCode, err := runWasm(ctx, r.CacheDir, wasm, bytes.NewReader(input), &stdout, errOut)
	errOut.flush()
	if err != nil {
		if ctxErr := ctx.Err(); ctxErr != nil {
			return ctxErr
		}
		return &CrashedError{Plugin: name, ExitCode: -1, Err: err}
	}
	switch exitCode {
	case 0:
		// encoding/json は欠損キーや null を黙って零値にするため、Unmarshal 前に JSON の形を検証する。
		var raw json.RawMessage
		if err := decodeOne(stdout.Bytes(), &raw); err != nil {
			return &MalformedOutputError{Plugin: name, ExitCode: 0, Reason: "標準出力を応答の JSON として読めない", Err: err}
		}
		if err := checkShape(raw, resp); err != nil {
			return &MalformedOutputError{Plugin: name, ExitCode: 0, Reason: "応答の形が違う", Err: err}
		}
		if err := json.Unmarshal(raw, resp); err != nil {
			return &MalformedOutputError{Plugin: name, ExitCode: 0, Reason: "標準出力を応答の JSON として読めない", Err: err}
		}
		return nil
	case 2:
		var er errorResponse
		if err := decodeOne(stdout.Bytes(), &er); err != nil || er.Error == nil {
			return &MalformedOutputError{Plugin: name, ExitCode: 2, Reason: "終了コード 2 だが標準出力が { \"error\": { \"code\", \"message\" } } でない", Err: err}
		}
		switch er.Error.Code {
		case CodeProtocol, CodeUnsupported:
			return &PluginError{Plugin: name, Code: er.Error.Code, Message: er.Error.Message}
		default:
			return &MalformedOutputError{Plugin: name, ExitCode: 2, Reason: fmt.Sprintf("終了コード 2 の error の code %q を知らない", er.Error.Code)}
		}
	default:
		return &CrashedError{Plugin: name, ExitCode: exitCode}
	}
}

// decodeOne は data を単一の JSON 値として読み、後続に余分なトークンがあればエラーにする。
func decodeOne(data []byte, v any) error {
	dec := json.NewDecoder(bytes.NewReader(data))
	if err := dec.Decode(v); err != nil {
		return err
	}
	if dec.More() {
		return errors.New("JSON の後ろに余計な内容がある")
	}
	var trailing json.RawMessage
	if err := dec.Decode(&trailing); err != io.EOF {
		return errors.New("JSON の後ろに余計な内容がある")
	}
	return nil
}

type prefixWriter struct {
	w      io.Writer
	prefix string
	buf    []byte
}

func (p *prefixWriter) Write(data []byte) (int, error) {
	p.buf = append(p.buf, data...)
	for {
		i := bytes.IndexByte(p.buf, '\n')
		if i < 0 {
			return len(data), nil
		}
		_, _ = io.WriteString(p.w, p.prefix+string(p.buf[:i+1]))
		p.buf = p.buf[i+1:]
	}
}

func (p *prefixWriter) flush() {
	if len(p.buf) > 0 {
		_, _ = io.WriteString(p.w, p.prefix+string(p.buf)+"\n")
		p.buf = nil
	}
}
