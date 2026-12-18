package lsp

import (
	"github.com/mew-ton/hozo/main/internal/lsp/protocol"
	"github.com/mew-ton/hozo/main/internal/sema"
)

// definition は textDocument/definition を処理し、解決先の Location を返す（名前空間は最初のブロック）。
func (s *server) definition(p protocol.TextDocumentPositionParams) *protocol.Location {
	id, ok := s.fileOf(p.TextDocument.URI)
	if !ok {
		return nil
	}
	off := s.enc.toOffset(s.proj.Files.Content(id), p.Position)
	t, _, ok := s.targetAt(id, off)
	if !ok {
		return nil
	}
	span := t.Span
	if t.Kind == sema.TargetNamespace {
		if span, ok = s.namespaceBlock(t.Decl); !ok {
			return nil
		}
	}
	loc := s.location(span)
	return &loc
}
