package pwweb

import (
	"fmt"
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// finders は、@html.by* と、Playwright の Locator のメソッド。
var finders = map[string]string{
	"html.byRole":            "getByRole",
	"html.byLabelText":       "getByLabel",
	"html.byPlaceholderText": "getByPlaceholder",
	"html.byText":            "getByText",
	"html.byAltText":         "getByAltText",
	"html.byTitle":           "getByTitle",
	"html.byTestId":          "getByTestId",
	"html.bySelector":        "locator",
	"html.byXPath":           "locator",
}

// locator は、要素 fqn の Locator の式（頭は page）を組み、覚える。組めなければ空（診断は g.errs に）。
func (g *generator) locator(fqn string, path []string) string {
	if l, ok := g.locators[fqn]; ok {
		return l
	}
	if i := slices.Index(path, fqn); i >= 0 {
		g.cycle(path[i:])
		return ""
	}
	amb, ok := ir.As[ir.Ambient](g.p.Lookup(fqn))
	if !ok {
		g.errorf(codeInternal, fqn, "まだ実装していない: ambient でない要素 %s", fqn)
		return ""
	}
	var by []ir.Application
	for _, a := range amb.Decorators {
		if _, ok := finders[a.Decorator]; ok {
			by = append(by, a)
		}
	}
	if len(by) != 1 {
		g.errorf(codeLocator, fqn, "要素 %s の見分け方 @html.by* が %d 個ある（一つのはず）", fqn, len(by))
		return ""
	}
	call, err := finderCall(by[0])
	if err != nil {
		g.errorf(codeInternal, fqn, "まだ実装していない: 要素 %s の @%s の、%v", fqn, by[0].Decorator, err)
		return ""
	}
	g.finders[fqn] = call
	base := "page"
	for _, a := range applications(amb.Decorators, within) {
		ref, _ := argOf(a, "container").(ir.RefValue)
		g.withins[fqn] = ref.Target
		if base = g.locator(ref.Target, append(path, fqn)); base == "" {
			return ""
		}
	}
	l := base + "." + call
	g.locators[fqn] = l
	return l
}

// cycle は、輪 ring を、FQN のいちばん小さい要素から回して報告する（どこから入っても、同じ診断）。
func (g *generator) cycle(ring []string) {
	start := slices.Index(ring, slices.Min(ring))
	r := append(slices.Clone(ring[start:]), ring[:start]...)
	g.errorf(codeWithin, r[0], "@%s が輪になる: %s → %s", within, strings.Join(r, " → "), r[0])
}

func finderCall(a ir.Application) (string, error) {
	method := finders[a.Decorator]
	var first string
	switch a.Decorator {
	case "html.byRole":
		first = "role"
	case "html.byTestId":
		first = "id"
	case "html.bySelector":
		first = "selector"
	case "html.byXPath":
		first = "path"
	default:
		first = "text"
	}
	s, ok := stringArg(a, first)
	if !ok {
		return "", fmt.Errorf("文字列でない引数 %s", first)
	}
	if a.Decorator == "html.byXPath" {
		s = "xpath=" + s
	}
	args := []string{jsString(s)}
	if opts, ok := argOf(a, "options").(ir.RecordValue); ok && len(opts.Fields) > 0 {
		o, err := options(opts)
		if err != nil {
			return "", err
		}
		args = append(args, o)
	}
	return method + "(" + strings.Join(args, ", ") + ")", nil
}

func options(r ir.RecordValue) (string, error) {
	parts := make([]string, len(r.Fields))
	for i, f := range r.Fields {
		if f.Name == "lang" {
			return "", fmt.Errorf("選択肢 lang")
		}
		l, ok := f.Value.(ir.LiteralValue)
		if !ok {
			return "", fmt.Errorf("値の書き方でない選択肢 %s", f.Name)
		}
		var v string
		switch x := l.Literal.(type) {
		case ir.StringLiteral:
			v = jsString(x.Value)
		case ir.IntLiteral:
			v = fmt.Sprint(x.Value)
		case ir.BooleanLiteral:
			v = fmt.Sprint(x.Value)
		default:
			return "", fmt.Errorf("選択肢 %s の値", f.Name)
		}
		parts[i] = f.Name + ": " + v
	}
	return "{ " + strings.Join(parts, ", ") + " }", nil
}

// relative は、要素 fqn を、入れ物 container の中で探す呼び出しの並び（"." で始まる）。@html.within をたどって container に着かなければ、false。
func (g *generator) relative(fqn, container string) (string, bool) {
	if g.locator(fqn, nil) == "" {
		return "", false
	}
	chain := "." + g.finders[fqn]
	for cur := g.withins[fqn]; cur != container; cur = g.withins[cur] {
		if cur == "" {
			return "", false
		}
		chain = "." + g.finders[cur] + chain
	}
	return chain, true
}
