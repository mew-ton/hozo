// Package e2eapp は、フローが使うアプリと、アプリを出すドライバを決める（PLAYWRIGHT_REQ20）。playwright と、媒体のドライバが同じ決まりを使う。
package e2eapp

import (
	"path"
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ドライバの名前。
const (
	WebDriver  = "playwright-web-driver"
	HTTPDriver = "playwright-http-driver"
	CLIDriver  = "playwright-cli-driver"
)

// App は、フローが使うアプリ一つ。
type App struct {
	// Name は、アプリの名前: op の名前空間を出力する単位の namespace。
	Name string
	// Drivers は、アプリのユースケースの入口を解釈するドライバ（辞書順）。空なら、playwright が出す。
	Drivers []string
	// Usecases は、N のフローが呼ぶ、このアプリの操作の op の FQN（辞書順）。
	Usecases []string
}

// File は、アプリを出すファイルの、単位のディレクトリからのパス。
func (a App) File() string { return "apps/" + a.Name + ".ts" }

// Alias は、アプリのファイルを引く名前。
func (a App) Alias() string { return "$app$" + strings.ReplaceAll(a.Name, ".", "$") }

// Of は、view の名前空間のフロー（単位の対象のファイルの `@prd.business.flow`）が呼ぶ操作の op を、アプリごとにまとめる（名前の辞書順）。
func Of(view *ir.View) []App {
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return nil
	}
	files := map[string]bool{}
	for _, f := range view.Files {
		files[f] = true
	}
	byName := map[string]*App{}
	for _, d := range ns.Decls {
		flow, ok := ir.As[ir.Op](d)
		if !ok || !files[flow.Span.File] || flow.Body == nil || !has(flow.Decorators, "prd.business.flow") {
			continue
		}
		ir.WalkStatements(flow.Body.Statements, func(st ir.Statement) {
			expr, ok := ir.StatementExpr(st)
			if !ok {
				return
			}
			c, ok := expr.(ir.CallExpr)
			if !ok {
				return
			}
			oc, ok := c.Call.Callee.(ir.OpCallee)
			if !ok {
				return
			}
			op, ok := ir.As[ir.Op](view.Program.Lookup(oc.Op))
			if !ok || !has(op.Decorators, "prd.usecase.of") {
				return
			}
			name := appName(view, oc.Op[:strings.LastIndex(oc.Op, ".")])
			a := byName[name]
			if a == nil {
				a = &App{Name: name}
				byName[name] = a
			}
			if !slices.Contains(a.Usecases, oc.Op) {
				a.Usecases = append(a.Usecases, oc.Op)
			}
			if d := driverOf(op); d != "" && !slices.Contains(a.Drivers, d) {
				a.Drivers = append(a.Drivers, d)
			}
		})
	}
	out := make([]App, 0, len(byName))
	for _, a := range byName {
		slices.Sort(a.Usecases)
		slices.Sort(a.Drivers)
		out = append(out, *a)
	}
	slices.SortFunc(out, func(x, y App) int { return strings.Compare(x.Name, y.Name) })
	return out
}

// appName は、名前空間 ns を出力する単位（二つ以上あれば、最初の単位）の namespace。単位の namespace は、その単位の out に置かれる名前空間。
func appName(view *ir.View, ns string) string {
	var unit *ir.NamespaceConfig
	for i, c := range view.Namespaces[ns] {
		if unit == nil || c.Index < unit.Index {
			unit = &view.Namespaces[ns][i]
		}
	}
	if unit == nil {
		return ns
	}
	root := ns
	for name, list := range view.Namespaces {
		for _, c := range list {
			if c.Index == unit.Index && path.Clean(c.Dir) == path.Clean(c.Out) && strings.HasPrefix(ns+".", name+".") && len(name) < len(root) {
				root = name
			}
		}
	}
	return root
}

// driverOf は、op の入口のデコレータを解釈するドライバ。入口がなければ空。
func driverOf(op *ir.Op) string {
	for _, a := range op.Decorators {
		switch a.Decorator {
		case "ui.onClick", "ui.onSubmit", "ui.onLoad", "ui.onInput", "ui.onChange", "browser.onOpen":
			return WebDriver
		case "http.get", "http.post", "http.put", "http.patch", "http.delete":
			return HTTPDriver
		case "cli.command":
			return CLIDriver
		}
	}
	return ""
}

func has(d []ir.Application, decorator string) bool {
	for _, a := range d {
		if a.Decorator == decorator {
			return true
		}
	}
	return false
}
