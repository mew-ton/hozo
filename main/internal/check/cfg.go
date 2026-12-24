package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkConfig はプログラム全体が必要な設定検査（CFG_REQ4）を行う。
func checkConfig(ix *index, cfg *config.Config, r *reporter) {
	file := cfg.Path
	if file == "" {
		file = config.FileName
	}
	for _, name := range cfg.UnitNamespaces() {
		checkCfg10(ix, name, file, r)
	}
}

// checkCfg10 は CFG_REQ4（単位の namespace に一致する名前空間が .hozo にない）。
func checkCfg10(ix *index, name, file string, r *reporter) {
	for i := range ix.p.Namespaces {
		ns := &ix.p.Namespaces[i]
		if ns.Name != "" && isDescendant(ns.Name, name) {
			return
		}
	}
	r.reportFile(diag.Error, "CFG_REQ4", file, sprintf("hozo.toml の単位の namespace に %s があるが、その名前空間は .hozo にない", name))
}

// checkUnsupported は CFG_REQ2（warning: マニフェストの unsupported に含まれるデコレータの適用）。
func checkUnsupported(ix *index, nsName string, files []string, unsupported []string, r *reporter) {
	ns := ix.p.Namespace(nsName)
	if ns == nil || len(unsupported) == 0 {
		return
	}
	report := func(apps []ir.Application, target string) {
		for ai := range apps {
			app := &apps[ai]
			name := app.Decorator
			if !contains(unsupported, name) {
				if app.Via == nil || !contains(unsupported, ir.Val(app.Via)) {
					continue
				}
				name = ir.Val(app.Via)
			}
			r.warnAt("CFG_REQ2", app.Span, sprintf("@%s は名前空間 %s の単位のトランスパイラが対応していない（%s）", shortName(name), nsName, target))
		}
	}
	for _, d := range ns.Decls {
		if d == nil || files != nil && !contains(files, ir.Base(d).Span.File) {
			continue
		}
		report(ir.Base(d).Decorators, ir.Base(d).Name)
		if m, ok := ir.As[ir.Model](d); ok {
			for _, f := range m.Fields {
				report(f.Decorators, m.Name+"."+f.Name)
			}
		}
		if o, ok := ir.As[ir.Op](d); ok && o.Body != nil {
			mapCalls(o.Body, func(c *ir.Call) {
				report(c.Decorators, o.Name)
			})
		}
		if dec, ok := ir.As[ir.Decorator](d); ok && dec.Body != nil {
			mapCalls(dec.Body, func(c *ir.Call) {
				report(c.Decorators, dec.Name)
			})
		}
	}
}

// checkUninterpreted は CFG_REQ19（warning: 本体も @hint もないデコレータが interpreted に含まれない）。
// 汎用デコレータと名前付きデコレータ（Application.Via）の両方の FQN で照合する。
func checkUninterpreted(ix *index, nsName string, files []string, interpreted map[string]bool, r *reporter) {
	ns := ix.p.Namespace(nsName)
	if ns == nil {
		return
	}
	report := func(apps []ir.Application) {
		for ai := range apps {
			app := &apps[ai]
			if interpreted[app.Decorator] || app.Via != nil && interpreted[ir.Val(app.Via)] {
				continue
			}
			dec, _ := ix.decorator(app.Decorator)
			if dec == nil || dec.Body != nil || dec.Hint {
				continue
			}
			name := app.Decorator
			if app.Via != nil {
				name = ir.Val(app.Via)
			}
			// 解消手段の案内: 本体を書けるのは decorator fn のみ、@hint 不可は DEC_REQ22
			var ways []string
			if dec.Fn {
				ways = append(ways, "デコレータの宣言に本体を書く")
			}
			ways = append(ways, "解釈するトランスパイラを、hozo.toml の単位の transpilers に並べる")
			if !dec.Entry && len(dec.Throws)+len(dec.OuterThrows)+len(dec.Catches)+len(dec.Reads)+len(dec.Effects)+len(dec.ImplicitCalls) == 0 {
				ways = append(ways, "解釈されなくてよい印なら、デコレータの宣言に @hint を付ける")
			}
			r.warnAt("CFG_REQ19", app.Span, sprintf("@%s を解釈するトランスパイラが、hozo.toml のどの単位にもない（何も生成されない）。%s", name, strings.Join(ways, "。または、")))
		}
	}
	for _, d := range ns.Decls {
		if d == nil || files != nil && !contains(files, ir.Base(d).Span.File) {
			continue
		}
		report(ir.Base(d).Decorators)
		switch x := d.(type) {
		case ir.Model:
			for i := range x.Fields {
				report(x.Fields[i].Decorators)
			}
		case ir.Classify:
			for i := range x.Cases {
				report(x.Cases[i].Decorators)
			}
		case ir.Op:
			if x.Body != nil {
				mapCalls(x.Body, func(c *ir.Call) {
					report(c.Decorators)
				})
			}
		case ir.Decorator:
			if x.Body != nil {
				mapCalls(x.Body, func(c *ir.Call) {
					report(c.Decorators)
				})
			}
		}
	}
}
