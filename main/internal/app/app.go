// Package app は生成コードの口（compiler.Leaves・状態単位・cli.Presenter）を満たす hozoc 本体の実装。
package app

import (
	"context"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	hozocli "github.com/mew-ton/hozo/main/internal/gen/hozo/cli"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	"github.com/mew-ton/hozo/main/internal/lsp"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
)

// App は hozoc のコマンド実行状態を保持する。零値で使用でき、並行利用は想定しない。
// 境界 model には内部表現を持たせないため、op をまたぐ解析結果と出力予定をここに保持する。
type App struct {
	// Dir は作業ディレクトリ（空なら os.Getwd）。
	Dir string
	// Stderr はプラグインの標準エラー出力先（nil なら os.Stderr）。
	Stderr io.Writer
	// Home はホームディレクトリ（空ならホーム配下のプラグインは探索しない）。
	Home string
	// Stdin・Stdout は lsp の入出力先（nil なら os.Stdin / os.Stdout）。
	Stdin  io.Reader
	Stdout io.Writer

	pluginPath string
	cacheDir   string

	// checked は直前の Check の解析結果（失敗時は nil）。
	checked *project.Project
	// planned は直前の CollectOutputs の出力予定（失敗時は nil）。
	planned *outputPlan
}

var _ compiler.Leaves = (*App)(nil)

// Ops はコマンド層（hozo.cli）の Ops を組み立てる。
func (a *App) Ops() hozocli.Ops {
	return hozocli.New(a.Usecases())
}

// Usecases はユースケース層（hozo.compiler）の Ops を組み立てる。
func (a *App) Usecases() compiler.Ops {
	return compiler.New(a, a.Sources(), a.Config(), a.Outputs(), a.OutputsSync())
}

// Serve は言語サーバーを標準入出力で起動し、クライアントの exit までブロックする。
// ログ指定先を開けない場合は非仕様例外（終了コード 70）として返す。
func (a *App) Serve(ctx context.Context, in compiler.ServeInput) error {
	if err := ctx.Err(); err != nil {
		return err
	}
	a.pluginPath = str(in.PluginPath)
	a.cacheDir = str(in.CacheDir)
	opts := lsp.Options{Root: a.Dir, CacheDir: a.cacheDir, PluginPath: a.pluginPath, Home: a.Home}
	if in.Config != nil && *in.Config != "" {
		opts.ConfigPath = string(*in.Config)
		if !filepath.IsAbs(opts.ConfigPath) && a.Dir != "" {
			opts.ConfigPath = filepath.Join(a.Dir, opts.ConfigPath)
		}
	}
	if in.Log != nil && *in.Log != "" {
		f, err := os.OpenFile(string(*in.Log), os.O_CREATE|os.O_WRONLY|os.O_APPEND, 0o644)
		if err != nil {
			return fmt.Errorf("hozoc lsp: ログを開けない: %w", err)
		}
		defer f.Close()
		opts.Log = f
	}
	var stdin io.Reader = a.Stdin
	if stdin == nil {
		stdin = os.Stdin
	}
	var stdout io.Writer = a.Stdout
	if stdout == nil {
		stdout = os.Stdout
	}
	return lsp.Serve(stdin, stdout, opts)
}

func toDiagnostics(diags []diag.Diagnostic, fs *source.FileSet) []compiler.Diagnostic {
	out := make([]compiler.Diagnostic, 0, len(diags))
	for i := range diags {
		out = append(out, toDiagnostic(&diags[i], fs))
	}
	return out
}

func toDiagnostic(d *diag.Diagnostic, fs *source.FileSet) compiler.Diagnostic {
	out := compiler.Diagnostic{Severity: d.Severity.String(), Code: d.Code, Message: d.Message}
	if p := d.Path(fs); p != "" {
		file := compiler.Path(p)
		out.File = &file
	}
	if d.Span != nil {
		start, end := positions(fs, *d.Span)
		out.Start, out.End = &start, &end
	}
	for _, r := range d.Related {
		start, end := positions(fs, r.Span)
		out.Related = append(out.Related, compiler.RelatedInfo{File: compiler.Path(fs.Path(r.Span.File)), Start: start, End: end, Message: r.Message})
	}
	if len(d.Data) > 0 {
		out.Data = map[string][]string{}
		for k, v := range d.Data {
			out.Data[k] = stringList(v)
		}
	}
	return out
}

func positions(fs *source.FileSet, s source.Span) (compiler.Position, compiler.Position) {
	sp, ep := fs.Position(s.File, s.Start), fs.Position(s.File, s.End)
	return compiler.Position{Line: int64(sp.Line), Col: int64(sp.Col)}, compiler.Position{Line: int64(ep.Line), Col: int64(ep.Col)}
}

func stringList(v any) []string {
	switch x := v.(type) {
	case []string:
		return x
	case []any:
		out := make([]string, len(x))
		for i, e := range x {
			out[i] = fmt.Sprint(e)
		}
		return out
	case nil:
		return nil
	}
	return []string{fmt.Sprint(v)}
}

// unknownNamespace は引数を持たない compiler.UnknownNamespace に表示用名前を添えるラッパ。
type unknownNamespace struct{ names []string }

func (e *unknownNamespace) Error() string {
	return fmt.Sprintf("名前空間 %s も、その子孫も、hozo.toml のどの単位の対象でもない（仕様にない名前空間も同じ）", strings.Join(e.names, "、"))
}

func (e *unknownNamespace) Unwrap() error { return compiler.UnknownNamespace{} }

// procError は plugin 層の実行エラーを compiler.Crashed / MalformedOutput としても識別可能にするラッパ。
type procError struct {
	exc   error
	cause error
}

func (e *procError) Error() string   { return e.cause.Error() }
func (e *procError) Unwrap() []error { return []error{e.exc, e.cause} }

func asProc(err error) error {
	switch {
	case err == nil:
		return nil
	case errors.Is(err, hostplugin.ErrCrashed):
		return &procError{exc: compiler.Crashed{}, cause: err}
	case errors.Is(err, hostplugin.ErrMalformedOutput):
		return &procError{exc: compiler.MalformedOutput{}, cause: err}
	}
	return err
}

func str[T ~string](p *T) string {
	if p == nil {
		return ""
	}
	return string(*p)
}
