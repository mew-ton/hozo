package app

import (
	"context"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
)

// Check はプロジェクトを解析し、error があれば種別に応じた例外、なければ warning を返す。
func (a *App) Check(ctx context.Context, in compiler.CheckInput) (compiler.CheckResult, error) {
	if err := ctx.Err(); err != nil {
		return compiler.CheckResult{}, err
	}
	a.checked, a.planned = nil, nil
	a.pluginPath = str(in.PluginPath)
	a.cacheDir = str(in.CacheDir)
	p := project.LoadWith(project.Options{Root: a.Dir, ConfigPath: str(in.Config), Stderr: a.Stderr, CacheDir: a.cacheDir,
		PluginPath: a.pluginPath, Home: a.Home})
	if p.RunErr != nil {
		return compiler.CheckResult{}, asProc(p.RunErr)
	}
	diags := p.Diags
	if err := classify(diags, p.Files); err != nil {
		return compiler.CheckResult{}, err
	}
	a.checked = p
	return compiler.CheckResult{Warnings: toDiagnostics(diags, p.Files)}, nil
}

// classify は診断列に error があれば例外種別（LanguageMismatch / ConfigInvalid / CheckFailed）へ振り分ける。
func classify(diags []diag.Diagnostic, fs *source.FileSet) error {
	errs, _ := diag.Count(diags)
	if errs == 0 {
		return nil
	}
	cfgErrors, mismatchOnly := 0, true
	for _, d := range diags {
		if d.Severity != diag.Error || !isConfigCode(d.Code) {
			continue
		}
		cfgErrors++
		if d.Code != "CFG_REQ9" {
			mismatchOnly = false
		}
	}
	switch {
	case cfgErrors > 0 && mismatchOnly:
		return languageMismatch(diags, fs)
	case cfgErrors > 0:
		return configInvalid(diags, fs)
	}
	return checkFailed(diags, fs)
}

// isConfigCode は設定・マニフェスト系エラーか返す（CFG_REQ1 は OutputConflict 扱いなので除外）。
func isConfigCode(code string) bool {
	if code == "CFG_REQ1" {
		return false
	}
	return strings.HasPrefix(code, "CFG_REQ") || strings.HasPrefix(code, "MAN_REQ")
}
