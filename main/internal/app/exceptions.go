package app

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	"github.com/mew-ton/hozo/main/internal/source"
)

// carried は診断を運ぶ 6 例外共通の型変換用構造体（GO_REQ4）。
// 生成例外のフィールド名変更時にコンパイルエラーで検知できるよう、フィールド名の参照をこの型と carriedBy に閉じ込める。
type carried struct{ Diagnostics []compiler.Diagnostic }

func checkFailed(diags []diag.Diagnostic, fs *source.FileSet) error {
	return compiler.CheckFailed(carried{toDiagnostics(diags, fs)})
}

func configInvalid(diags []diag.Diagnostic, fs *source.FileSet) error {
	return compiler.ConfigInvalid(carried{toDiagnostics(diags, fs)})
}

func languageMismatch(diags []diag.Diagnostic, fs *source.FileSet) error {
	return compiler.LanguageMismatch(carried{toDiagnostics(diags, fs)})
}

func outputConflict(diags []diag.Diagnostic, fs *source.FileSet) error {
	return compiler.OutputConflict(carried{toDiagnostics(diags, fs)})
}

func testsNotRun(diags []compiler.Diagnostic) error {
	return compiler.TestsNotRun(carried{diags})
}

func coverageUnusable(diags []compiler.Diagnostic) error {
	return compiler.CoverageUnusable(carried{diags})
}

// carriedBy は v が診断を運ぶ仕様例外であればその診断列を返す。
func carriedBy(v any) ([]compiler.Diagnostic, bool) {
	var c carried
	switch e := v.(type) {
	case compiler.CheckFailed:
		c = carried(e)
	case compiler.ConfigInvalid:
		c = carried(e)
	case compiler.LanguageMismatch:
		c = carried(e)
	case compiler.OutputConflict:
		c = carried(e)
	case compiler.TestsNotRun:
		c = carried(e)
	case compiler.CoverageUnusable:
		c = carried(e)
	default:
		return nil, false
	}
	return c.Diagnostics, true
}
