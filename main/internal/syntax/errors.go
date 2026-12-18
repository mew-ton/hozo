package syntax

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
)

func syntaxError(span source.Span, message string) diag.Diagnostic {
	return codedError("SYN_REQ3", span, message)
}

// codedError は SYN_REQ3 以外のコード（リテラル桁あふれの LIT_REQ1 等）を付ける構文エラー。
func codedError(code string, span source.Span, message string) diag.Diagnostic {
	s := span
	return diag.Diagnostic{
		Severity: diag.Error,
		Code:     code,
		Message:  message,
		Span:     &s,
	}
}
