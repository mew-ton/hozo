package hozotest

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ErrorCode は、仕様が、誤りとして断る決まり一つ: デコレータ error の付いた例外（plugins/language/spec/error.hozo。書き方は
// plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）。
type ErrorCode struct {
	// Exception は、例外の FQN。
	Exception string
	// Code は、表示するエラーコード: error が指す要求のケースの名前（"GOVALID_REQ8"）。
	Code string
	// Requirement は、error が指す要求のケースの FQN。
	Requirement string
	// Warning は、重さが error.Severity.Warning（知らせるだけ）か。書いていなければ、偽（失敗にする）。
	Warning bool
}

// ErrorCodes は、仕様 spec の、名前空間 namespace（と、その下）の例外のうち、デコレータ error の付いたものを、宣言順に返す。
// プラグインの統合テストが、自分の仕様（Spec で読んだもの）から、返してよいエラーコードを引くのに使う。
func ErrorCodes(spec *ir.Spec, namespace string) []ErrorCode {
	var out []ErrorCode
	for _, ns := range spec.Program.Namespaces {
		if ns.Name != namespace && !strings.HasPrefix(ns.Name, namespace+".") {
			continue
		}
		for _, d := range ns.Decls {
			e, ok := ir.As[ir.Exception](d)
			if !ok {
				continue
			}
			for _, app := range e.Decorators {
				if app.Decorator != "error" {
					continue
				}
				c := ErrorCode{Exception: e.Name}
				for _, a := range app.Args {
					v, ok := a.Value.(ir.CaseValue)
					if !ok {
						continue
					}
					switch a.Param {
					case "requirement":
						c.Requirement = v.Classify + "." + v.Case
						c.Code = v.Case
					case "severity":
						c.Warning = v.Classify == "error.Severity" && v.Case == "Warning"
					}
				}
				out = append(out, c)
			}
		}
	}
	return out
}
