package diag

import (
	"encoding/json"
	"fmt"
	"io"

	"github.com/mew-ton/hozo/main/internal/source"
)

// Rendered は位置を 1 始まりの行・列へ解決した表示・JSON 出力用の診断 1 件。
type Rendered struct {
	Severity string            `json:"severity"`
	Code     string            `json:"code"`
	Message  string            `json:"message"`
	File     string            `json:"file,omitempty"`
	Start    *RenderedPos      `json:"start,omitempty"`
	End      *RenderedPos      `json:"end,omitempty"`
	Related  []RenderedRelated `json:"related,omitempty"`
	Data     map[string]any    `json:"data,omitempty"`
}

// RenderedPos は 1 始まりの行番号とコードポイント単位の列番号。
type RenderedPos struct {
	Line int `json:"line"`
	Col  int `json:"col"`
}

type RenderedRelated struct {
	File    string      `json:"file"`
	Start   RenderedPos `json:"start"`
	End     RenderedPos `json:"end"`
	Message string      `json:"message"`
}

// Report は JSON 出力用の診断一覧と件数。
type Report struct {
	Diagnostics []Rendered `json:"diagnostics"`
	Errors      int        `json:"errors"`
	Warnings    int        `json:"warnings"`
}

// Render は診断列を Rendered へ変換する（空でも非 nil スライスを返す）。
func Render(diags []Diagnostic, fs *source.FileSet) []Rendered {
	out := make([]Rendered, 0, len(diags))
	for i := range diags {
		d := &diags[i]
		r := Rendered{Severity: d.Severity.String(), Code: d.Code, Message: d.Message, File: d.Path(fs), Data: d.Data}
		if d.Span != nil {
			start, end := renderSpan(fs, *d.Span)
			r.Start, r.End = &start, &end
		}
		for _, rel := range d.Related {
			start, end := renderSpan(fs, rel.Span)
			r.Related = append(r.Related, RenderedRelated{File: fs.Path(rel.Span.File), Start: start, End: end, Message: rel.Message})
		}
		out = append(out, r)
	}
	return out
}

func renderSpan(fs *source.FileSet, s source.Span) (start, end RenderedPos) {
	sp := fs.Position(s.File, s.Start)
	ep := fs.Position(s.File, s.End)
	return RenderedPos{Line: sp.Line, Col: sp.Col}, RenderedPos{Line: ep.Line, Col: ep.Col}
}

// NewReport は Rendered 列から件数付き Report を組み立てる。
func NewReport(diags []Rendered) Report {
	r := Report{Diagnostics: diags}
	if r.Diagnostics == nil {
		r.Diagnostics = []Rendered{}
	}
	r.Errors, r.Warnings = CountRendered(diags)
	return r
}

// CountRendered は Rendered 列の error と warning 件数を返す。
func CountRendered(diags []Rendered) (errors, warnings int) {
	for i := range diags {
		switch diags[i].Severity {
		case Error.String():
			errors++
		case Warning.String():
			warnings++
		}
	}
	return errors, warnings
}

// WriteText は診断を text 形式で w へ書き出す。
func WriteText(w io.Writer, diags []Diagnostic, fs *source.FileSet) error {
	return WriteRenderedText(w, Render(diags, fs))
}

// WriteRenderedText は Rendered 列を色なし text 形式で w へ書き出す。
func WriteRenderedText(w io.Writer, diags []Rendered) error {
	for i := range diags {
		d := &diags[i]
		if _, err := fmt.Fprintf(w, "%s%s[%s]: %s\n", location(d), d.Severity, d.Code, d.Message); err != nil {
			return err
		}
		for _, r := range d.Related {
			if _, err := fmt.Fprintf(w, "  %s:%d:%d: note: %s\n", r.File, r.Start.Line, r.Start.Col, r.Message); err != nil {
				return err
			}
		}
	}
	errors, warnings := CountRendered(diags)
	_, err := fmt.Fprintf(w, "%s, %s\n", plural(errors, "error"), plural(warnings, "warning"))
	return err
}

func location(d *Rendered) string {
	switch {
	case d.Start != nil:
		return fmt.Sprintf("%s:%d:%d: ", d.File, d.Start.Line, d.Start.Col)
	case d.File != "":
		return d.File + ": "
	}
	return "hozoc: "
}

func plural(n int, unit string) string {
	if n == 1 {
		return fmt.Sprintf("1 %s", unit)
	}
	return fmt.Sprintf("%d %ss", n, unit)
}

// WriteJSON は診断を JSON 形式で w へ書き出す。
func WriteJSON(w io.Writer, diags []Diagnostic, fs *source.FileSet) error {
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	return enc.Encode(NewReport(Render(diags, fs)))
}
