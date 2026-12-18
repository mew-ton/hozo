package hozotest

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ErrorCode は @error デコレータが付いた仕様例外のメタデータ。
type ErrorCode struct {
	Exception   string
	Code        string
	Requirement string
	Warning     bool
}

// ErrorCodes は namespace 配下の例外から @error 付きのものを宣言順で返す。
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
