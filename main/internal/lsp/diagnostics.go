package lsp

import (
	"encoding/json"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/lsp/protocol"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
)

const diagnosticSource = "hozoc"

// LSP_REQ1: hozo.toml が見つからないときの warning。
const (
	codeNoConfig    = "LSP_REQ1"
	messageNoConfig = "hozo.toml が見つからない。設定の検査は行っていない"
)

// LSP_REQ2: プラグインの check が最後まで走らなかったときの warning。
const (
	codePluginCheck    = "LSP_REQ2"
	messagePluginCheck = "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: "
)

// lspDiagnostics は URI ごとの LSP 診断を返す。
// 診断が消えたことを検出できるよう、プロジェクト内の全ファイルと hozo.toml を空スライスで初期化する。
func (s *server) lspDiagnostics() map[string][]protocol.Diagnostic {
	p := s.diagnosticProject()
	out := map[string][]protocol.Diagnostic{}
	for i := 0; i < p.Files.Len(); i++ {
		out[pathToURI(p.Root, p.Files.Path(source.FileID(i)))] = []protocol.Diagnostic{}
	}
	out[configURIOf(p)] = []protocol.Diagnostic{}
	if p.RunErr != nil {
		out[configURIOf(p)] = append(out[configURIOf(p)], protocol.Diagnostic{
			Severity: protocol.SeverityWarning,
			Code:     codePluginCheck,
			Source:   diagnosticSource,
			Message:  messagePluginCheck + p.RunErr.Error(),
		})
	}
	if p.NoConfig {
		for _, src := range p.Sources {
			uri := pathToURI(p.Root, src)
			out[uri] = append(out[uri], protocol.Diagnostic{
				Severity: protocol.SeverityWarning,
				Code:     codeNoConfig,
				Source:   diagnosticSource,
				Message:  messageNoConfig,
			})
		}
	}
	for i := range p.Diags {
		uri, d := s.toLSP(p, &p.Diags[i])
		out[uri] = append(out[uri], d)
	}
	return out
}

func (s *server) toLSP(p *project.Project, d *diag.Diagnostic) (uri string, out protocol.Diagnostic) {
	out.Code = d.Code
	out.Message = d.Message
	out.Source = diagnosticSource
	switch d.Severity {
	case diag.Error:
		out.Severity = protocol.SeverityError
	case diag.Warning:
		out.Severity = protocol.SeverityWarning
	}
	switch {
	case d.Span != nil:
		uri = pathToURI(p.Root, p.Files.Path(d.Span.File))
		out.Range = s.enc.toRange(p.Files, *d.Span)
	case d.File != "":
		uri = pathToURI(p.Root, d.File)
	default:
		uri = configURIOf(p)
	}
	for _, r := range d.Related {
		out.RelatedInformation = append(out.RelatedInformation, protocol.DiagnosticRelatedInformation{
			Location: s.locationIn(p, r.Span),
			Message:  r.Message,
		})
	}
	if len(d.Data) > 0 {
		if b, err := json.Marshal(d.Data); err == nil {
			out.Data = b
		}
	}
	return uri, out
}
