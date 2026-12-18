// Package diag は診断の表現・ソート・text/JSON 出力を担う。
package diag

import (
	"github.com/mew-ton/hozo/main/internal/source"
)

// Severity は診断の重さ。
type Severity int

const (
	Error Severity = iota
	Warning
)

func (s Severity) String() string {
	switch s {
	case Error:
		return "error"
	case Warning:
		return "warning"
	}
	return "unknown"
}

func (s Severity) MarshalText() ([]byte, error) {
	return []byte(s.String()), nil
}

// Diagnostic は診断 1 件。
type Diagnostic struct {
	Severity Severity
	Code     string
	Message  string
	Span     *source.Span
	// File は Span が nil のときの対象ファイル（空ならプロジェクト全体）。
	File    string
	Related []Related
	// Data は JSON 出力専用の構造化補足データ。
	Data map[string]any
}

type Related struct {
	Span    source.Span
	Message string
}

// Path は Span 由来パスまたは File を返す（どちらもなければ空文字列）。
func (d *Diagnostic) Path(fs *source.FileSet) string {
	if d.Span != nil && fs != nil {
		return fs.Path(d.Span.File)
	}
	return d.File
}

// Count は診断列内の error と warning の件数を返す。
func Count(diags []Diagnostic) (errors, warnings int) {
	for _, d := range diags {
		switch d.Severity {
		case Error:
			errors++
		case Warning:
			warnings++
		}
	}
	return errors, warnings
}
