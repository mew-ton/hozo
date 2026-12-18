package app

import (
	"encoding/json"
	"fmt"
	"io"

	"github.com/mew-ton/hozo/main/internal/diag"
	hozocli "github.com/mew-ton/hozo/main/internal/gen/hozo/cli"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/cli/cli"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
)

// Presenter は CLI の結果・例外を format 指定（text / json）に従って整形出力する（GOCLI_REQ4）。
type Presenter struct{}

var _ cli.Presenter = Presenter{}

// Present は成功結果を w へ書き出す。未対応型は cli.JSONPresenter に委譲する。
func (Presenter) Present(w io.Writer, command string, input any, result any) error {
	switch r := result.(type) {
	case compiler.BuildResult:
		if in, ok := input.(hozocli.BuildInput); ok && in.NoEmit {
			if isJSON(input) {
				return writeJSON(w, struct {
					Warnings []diag.Rendered `json:"warnings"`
				}{rendered(r.Warnings)})
			}
			return diag.WriteRenderedText(w, rendered(r.Warnings))
		}
		if isJSON(input) {
			return writeJSON(w, struct {
				Warnings []diag.Rendered `json:"warnings"`
				Written  []compiler.Path `json:"written"`
				Removed  []compiler.Path `json:"removed"`
			}{rendered(r.Warnings), orEmpty(r.Written), orEmpty(r.Removed)})
		}
		if len(r.Warnings) > 0 {
			if err := diag.WriteRenderedText(w, rendered(r.Warnings)); err != nil {
				return err
			}
		}
		for _, p := range r.Written {
			if _, err := fmt.Fprintf(w, "written: %s\n", p); err != nil {
				return err
			}
		}
		for _, p := range r.Removed {
			if _, err := fmt.Fprintf(w, "removed: %s\n", p); err != nil {
				return err
			}
		}
		return nil
	case compiler.TestsResult:
		ran := r.Ran
		if ran == nil {
			ran = []string{}
		}
		if isJSON(input) {
			return writeJSON(w, struct {
				Warnings []diag.Rendered `json:"warnings"`
				Ran      []string        `json:"ran"`
			}{rendered(r.Warnings), ran})
		}
		if len(r.Warnings) > 0 {
			if err := diag.WriteRenderedText(w, rendered(r.Warnings)); err != nil {
				return err
			}
		}
		for _, name := range ran {
			if _, err := fmt.Fprintf(w, "ran: %s\n", name); err != nil {
				return err
			}
		}
		_, err := fmt.Fprintf(w, "%d tests ran\n", len(ran))
		return err
	}
	return cli.JSONPresenter{}.Present(w, command, input, result)
}

// PresentError は例外を w へ書き出す（GOCLI_REQ3）。
func (Presenter) PresentError(w io.Writer, command string, input any, f cli.Failure) error {
	diags, carries := carriedBy(f.Value)
	if isJSON(input) {
		if !carries {
			return cli.JSONPresenter{}.PresentError(w, command, input, f)
		}
		return writeJSON(w, struct {
			Error string      `json:"error"`
			Value diag.Report `json:"value"`
		}{f.Name, diag.NewReport(rendered(diags))})
	}
	if carries {
		return diag.WriteRenderedText(w, rendered(diags))
	}
	msg := f.Name
	if f.Err != nil {
		msg = f.Err.Error()
	}
	_, err := fmt.Fprintf(w, "hozoc: %s\n", msg)
	return err
}

func isJSON(input any) bool {
	switch in := input.(type) {
	case hozocli.BuildInput:
		return in.Format != nil && *in.Format == "json"
	case hozocli.TestsInput:
		return in.Format != nil && *in.Format == "json"
	}
	return false
}

func rendered(diags []compiler.Diagnostic) []diag.Rendered {
	out := make([]diag.Rendered, 0, len(diags))
	for i := range diags {
		d := &diags[i]
		r := diag.Rendered{Severity: d.Severity, Code: d.Code, Message: d.Message}
		if d.File != nil {
			r.File = string(*d.File)
		}
		if d.Start != nil {
			r.Start = &diag.RenderedPos{Line: int(d.Start.Line), Col: int(d.Start.Col)}
		}
		if d.End != nil {
			r.End = &diag.RenderedPos{Line: int(d.End.Line), Col: int(d.End.Col)}
		}
		for _, rel := range d.Related {
			r.Related = append(r.Related, diag.RenderedRelated{File: string(rel.File),
				Start: diag.RenderedPos{Line: int(rel.Start.Line), Col: int(rel.Start.Col)},
				End:   diag.RenderedPos{Line: int(rel.End.Line), Col: int(rel.End.Col)}, Message: rel.Message})
		}
		if len(d.Data) > 0 {
			r.Data = make(map[string]any, len(d.Data))
			for k, v := range d.Data {
				r.Data[k] = v
			}
		}
		out = append(out, r)
	}
	return out
}

func orEmpty(paths []compiler.Path) []compiler.Path {
	if paths == nil {
		return []compiler.Path{}
	}
	return paths
}

func writeJSON(w io.Writer, v any) error {
	b, err := json.MarshalIndent(v, "", "  ")
	if err != nil {
		return err
	}
	_, err = fmt.Fprintln(w, string(b))
	return err
}
