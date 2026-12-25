package project

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/check"
	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/sema"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/main/internal/vocab"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、設定の projects: 別の
// プロジェクトを、その hozo.toml で解析し、相手の export の宣言と、署名の宣言だけを、読む側の解析に足す。

// other は、projects で読んだ相手のプロジェクト一つ。
type other struct {
	// root は、相手のルート（絶対パス）。dir は、読む側のルートからの相対パス（"/" 区切り。Program.projects の dir）。
	root string
	dir  string
	// proj は、相手の解析の結果（error は、ない）。
	proj *Project
	// direct は、読む側の設定の projects に、書いてあるか。偽なら、相手が読んでいる相手。
	direct bool
}

// readProjects は、設定の projects の相手を、それぞれの hozo.toml で解析して、p.others に置く（設定に書いた順。相手が読んでいる
// 相手は、その後ろに、見つけた順）。相手に hozo.toml がない、相手の解析に error があるのは CFG_REQ22（相手ごとに一つ。相手は、
// 読まない）。projects が輪になるのは CFG_REQ23（輪ごとに一つ）。同じディレクトリを二度書いていれば、一度だけ読む。
func (p *Project) readProjects(opts Options) []diag.Diagnostic {
	if p.NoConfig || len(p.Config.Hozo.Projects) == 0 {
		return nil
	}
	var diags []diag.Diagnostic
	errorf := func(code, format string, args ...any) {
		diags = append(diags, diag.Diagnostic{Severity: diag.Error, Code: code, File: p.Config.Path, Message: fmt.Sprintf(format, args...)})
	}
	stack := append(append([]string(nil), opts.loading...), p.Root)
	loaded := opts.loaded
	if loaded == nil {
		loaded = map[string]*Project{}
	}
	// 相手に渡す overlay は、絶対パスのものだけ（相対パスは、読む側のルートからのもの）
	overlay := map[string][]byte{}
	for key, content := range opts.Overlay {
		if filepath.IsAbs(key) {
			overlay[key] = content
		}
	}
	reported := map[string]bool{} // 報告した輪
	cycle := func(c []string) {
		p.cycles = append(p.cycles, c)
		if key := strings.Join(c, "\x00"); !reported[key] {
			reported[key] = true
			errorf("CFG_REQ23", "hozo.projects が、輪になっている: %s（プロジェクトは、自分を読めない。互いにも、読めない）", p.cycleText(c))
		}
	}
	seen := map[string]bool{}
	for _, dir := range p.Config.Hozo.Projects {
		// 絶対パスは、頭の / を落とした場所を探さない: 書いた場所と違うプロジェクトを、黙って読むことになる。
		if strings.HasPrefix(dir, "/") {
			errorf("CFG_REQ22", "hozo.projects の %q を読めない: 絶対パス（プロジェクトのルートからの相対パスで書く）", dir)
			continue
		}
		root := filepath.Clean(filepath.Join(p.Root, filepath.FromSlash(dir)))
		if seen[root] {
			continue
		}
		seen[root] = true
		if at := indexOf(stack, root); at >= 0 {
			cycle(append(append([]string(nil), stack[at:]...), root))
			continue
		}
		cfgPath := filepath.Join(root, config.FileName)
		if info, err := os.Stat(cfgPath); err != nil || !info.Mode().IsRegular() {
			errorf("CFG_REQ22", "hozo.projects の %s を読めない: そのディレクトリに %s がない", p.dirOf(root), config.FileName)
			continue
		}
		q := loaded[root]
		if q == nil {
			q = LoadWith(Options{Root: root, ConfigPath: cfgPath, Overlay: overlay, PluginPath: opts.PluginPath, Home: opts.Home,
				NoPlugins: true, loading: stack, loaded: loaded})
			loaded[root] = q
		}
		// 相手の先で見つかった輪のうち、このプロジェクトを通るものは、このプロジェクトの輪
		through := false
		for _, c := range q.cycles {
			if indexOf(c, p.Root) >= 0 {
				through = true
				cycle(c)
			}
		}
		if through {
			continue
		}
		if n := q.Errors(); n > 0 {
			errorf("CFG_REQ22", "hozo.projects の %s を読めない: 相手の解析に、error が %d 件ある（中身は、相手のプロジェクトで見る）", p.dirOf(root), n)
			continue
		}
		p.others = append(p.others, &other{root: root, dir: p.dirOf(root), proj: q, direct: true})
	}
	// 相手が読んでいる相手（その宣言も、読む）
	for _, o := range append([]*other(nil), p.others...) {
		for _, t := range o.proj.others {
			if p.otherAt(t.root) < 0 {
				p.others = append(p.others, &other{root: t.root, dir: p.dirOf(t.root), proj: t.proj})
			}
		}
	}
	return diags
}

// outerSignatures は、このプロジェクトの export の op の、その op の名前空間の外から見た署名（check.Checker.OuterSignatures）。
func (p *Project) outerSignatures() map[string]ir.Signature {
	if p.shown == nil {
		p.shown = map[string]ir.Signature{}
		if p.Sema != nil {
			p.shown = check.Checker{Outer: p.outer}.OuterSignatures(p.Sema.Program)
		}
	}
	return p.shown
}

// otherAt は、ルートが root の相手の、p.others の添字。なければ -1。
func (p *Project) otherAt(root string) int {
	for i, o := range p.others {
		if o.root == root {
			return i
		}
	}
	return -1
}

// dirOf は、絶対パス abs を、ルートからの相対パス（"/" 区切り。ルートの外なら ".." で始まる。ルートそのものは "."）にする。
// 相対にできなければ、そのまま。
func (p *Project) dirOf(abs string) string {
	rel, err := filepath.Rel(p.Root, abs)
	if err != nil {
		return filepath.ToSlash(abs)
	}
	return filepath.ToSlash(rel)
}

// cycleText は、輪 c（ルートの絶対パスの並び。最初と最後が同じ）を、このプロジェクトから始まる、ディレクトリの並びで書く
// （". → ../b → ."）。
func (p *Project) cycleText(c []string) string {
	ring := c[:len(c)-1]
	at := indexOf(ring, p.Root)
	if at < 0 {
		at = 0
	}
	var dirs []string
	for i := 0; i <= len(ring); i++ {
		dirs = append(dirs, p.dirOf(ring[(at+i)%len(ring)]))
	}
	return strings.Join(dirs, " → ")
}

func indexOf(list []string, s string) int {
	for i, x := range list {
		if x == s {
			return i
		}
	}
	return -1
}

// carried は、このプロジェクトが、projects で読む側に渡す、自分の宣言: FQN → 署名の宣言か。
//
//   - export の宣言（値は false）: export の op、型（model、scalar、union）、例外、分類、デコレータ。
//   - 署名の宣言（値は true）: export の op の署名（Op.signature と、外から見た署名の、effects と reads）が名指しする、効果と状態。効果が書き込む状態と、
//     遷移する状態も。read は、op の署名からは、読まない（署名の reads は、状態）。export のデコレータが運ぶ reads と effects、
//     その本体が名指しする効果と read（と、その read が読む状態）、状態、ambient、export の例外の本体が読む ambient、export の、状態の分類の対象の状態も、同じに数える
//     （読む側で、その宣言を解決するのに要る）。
//
// 語彙の宣言と、このプロジェクトが projects で読んだ宣言は、入らない（読む側が、自分で読む）。
func (p *Project) carried() map[string]bool {
	out := map[string]bool{}
	if p.Sema == nil || p.Sema.Program == nil {
		return out
	}
	prog := p.Sema.Program
	own := map[string]ir.Decl{}
	for i := range prog.Namespaces {
		for _, d := range prog.Namespaces[i].Decls {
			if b := ir.Base(d); b.Project == nil && !vocab.IsVocab(b.Span.File) {
				if _, dup := own[b.Name]; !dup {
					own[b.Name] = d
				}
			}
		}
	}
	var state func(fqn string)
	hide := func(fqn string) bool {
		if _, mine := own[fqn]; !mine {
			return false
		}
		if _, known := out[fqn]; known {
			return false
		}
		out[fqn] = true
		return true
	}
	state = func(fqn string) {
		if _, ok := own[fqn].(ir.State); ok {
			hide(fqn)
		}
	}
	effects := func(refs []ir.EffectRef) {
		for _, ref := range refs {
			switch e := ref.(type) {
			case ir.DirectEffect:
				state(e.State)
			case ir.NamedEffect:
				eff, ok := own[e.Effect].(ir.Effect)
				if !ok || !hide(e.Effect) {
					continue
				}
				for _, s := range eff.Writes {
					state(s)
				}
				switch t := eff.Target.(type) {
				case ir.BuiltinTarget:
					state(t.State)
				case ir.TransitionTarget:
					state(t.Of)
				}
			}
		}
	}
	reads := func(refs []ir.ReadRef) {
		for _, ref := range refs {
			switch r := ref.(type) {
			case ir.DirectRead:
				state(r.State)
			case ir.NamedRead:
				if rd, ok := own[r.Read].(ir.Read); ok && hide(r.Read) {
					state(ir.Val(rd.State))
				}
			}
		}
	}
	outer := p.outerSignatures()
	names := make([]string, 0, len(own))
	for name := range own {
		names = append(names, name)
	}
	sort.Strings(names)
	// export の宣言を先に入れる（署名の宣言は、export を持たない種類だけなので、重ならない）
	for _, name := range names {
		if exported(own[name]) {
			out[name] = false
		}
	}
	for _, name := range names {
		switch x := own[name].(type) {
		case ir.Op:
			if x.Exported {
				// 内から見た署名（Op.signature）と、外から見た署名（読む側は、名前空間の外から呼ぶ所で使う）
				for _, sig := range []ir.Signature{x.Signature, outer[name]} {
					effects(sig.Effects)
					for _, s := range sig.Reads {
						state(s)
					}
				}
			}
		case ir.Decorator:
			if x.Exported {
				effects(x.Effects)
				reads(x.Reads)
				// 本体が名指しする効果、read、状態、ambient（読む側は、デコレータの本体を、宣言のまま読む。呼ぶ op は、export）
				refs := check.DirectRefs(x.Body)
				effects(refs.Effects)
				reads(ir.NamedReads(refs.Reads...))
				for _, s := range refs.States {
					state(s)
				}
				for _, a := range refs.Ambients {
					if _, ok := own[a].(ir.Ambient); ok {
						hide(a)
					}
				}
			}
		case ir.Exception:
			if x.Exported {
				// 本体が読む ambient（読む側は、例外の本体を、宣言のまま読む）
				for _, a := range check.DirectRefs(x.Body).Ambients {
					if _, ok := own[a].(ir.Ambient); ok {
						hide(a)
					}
				}
			}
		case ir.Classify:
			if s, ok := x.Subject.(ir.StatesSubject); ok && x.Exported {
				for _, st := range s.States {
					state(st)
				}
			}
		}
	}
	return out
}

// exported は、宣言 d に export が付いているか（export を付けられない種類は false）。その場で書いた model は、持ち主の宣言の一部
// なので、数えない。
func exported(d ir.Decl) bool {
	switch x := d.(type) {
	case ir.Op:
		return x.Exported
	case ir.Model:
		return x.Exported && x.SynthesizedFrom == nil
	case ir.Scalar:
		return x.Exported
	case ir.Union:
		return x.Exported
	case ir.Exception:
		return x.Exported
	case ir.Classify:
		return x.Exported
	case ir.Decorator:
		return x.Exported
	}
	return false
}

// addOthers は、p.others の相手ごとに、渡される宣言（carried）のあるファイルを、読む側のルートからの相対パスで p.Files に足して
// 解析し、構文木を、渡される宣言だけに削って（prune）、add に渡す。返すのは、main/internal/sema に渡す、その扱い（どのファイルが、
// どの相手のものか。読む側のファイルから、名前で書けない宣言。Program.projects）。
func (p *Project) addOthers(add func(*ast.File)) sema.Options {
	opts := sema.Options{External: map[source.FileID]int{}, Hidden: map[string]bool{}, ConfigFile: p.Config.Path}
	p.external = opts.External
	for i, o := range p.others {
		keep := o.proj.carried()
		prog := o.proj.Sema.Program
		// 渡される宣言のあるファイル（相手のルートからの相対パス）と、名前空間
		files := map[string]bool{}
		namespaces := map[string]bool{}
		rows := map[string]string{} // 行の遷移を持つ効果の FQN から、行の引数の名前
		full := map[string]bool{}   // export のデコレータの本体が呼ぶ効果の FQN（引数を、すべて残す）
		for ni := range prog.Namespaces {
			for _, d := range prog.Namespaces[ni].Decls {
				if e, ok := d.(ir.Effect); ok && e.Row != nil {
					rows[e.Name] = e.Row.Param
				}
				if dec, ok := d.(ir.Decorator); ok && dec.Exported {
					for _, ef := range check.DirectRefs(dec.Body).Effects {
						if n, ok := ef.(ir.NamedEffect); ok {
							full[n.Effect] = true
						}
					}
				}
				b := ir.Base(d)
				if _, ok := keep[b.Name]; ok && b.Project == nil && !vocab.IsVocab(b.Span.File) {
					files[b.Span.File] = true
					namespaces[prog.Namespaces[ni].Name] = true
				}
			}
		}
		for fqn, signature := range keep {
			// 読む側が projects に書いていない相手の宣言は、どれも、名前で書けない
			if signature || !o.direct {
				opts.Hidden[fqn] = true
			}
		}
		for id := 0; id < o.proj.Files.Len(); id++ {
			path := o.proj.Files.Path(source.FileID(id))
			if !files[path] {
				continue
			}
			here := p.dirOf(filepath.Join(o.root, filepath.FromSlash(path)))
			nid := p.Files.Add(here, o.proj.Files.Content(source.FileID(id)))
			f, _ := syntax.Parse(p.Files, nid) // 相手の解析に error はないので、診断は、ない
			f.Decls = prune("", f.Decls, keep, rows, full)
			opts.External[nid] = i
			add(f)
		}
		// 相手の、名前空間ごとの単位の設定。out と dir は、読む側のルートから
		confs := ir.NamespaceConfigs{}
		for ns, list := range check.NamespaceConfigs(prog, o.proj.Config, o.proj.checkUnits()) {
			if !namespaces[ns] {
				continue
			}
			for _, c := range list {
				c.Out = p.dirOf(filepath.Join(o.root, filepath.FromSlash(c.Out)))
				c.Dir = p.dirOf(filepath.Join(o.root, filepath.FromSlash(c.Dir)))
				confs[ns] = append(confs[ns], c)
			}
		}
		opts.Projects = append(opts.Projects, ir.Project{Dir: o.dir, Direct: o.direct, Namespaces: confs})
	}
	return opts
}

// carrySignatures は、相手から読んだ op の Signature に、相手の解析が計算したものを置き、その op の
// 名前空間の外から見た署名を、p.outer に置く。検査の計算（main/internal/check）は、それを、そのまま使う: op の名前空間から
// 呼ぶ所では Signature、外から呼ぶ所では、外から見た署名。
func (p *Project) carrySignatures() {
	prog := p.Sema.Program
	p.outer = map[string]ir.Signature{}
	for ni := range prog.Namespaces {
		decls := prog.Namespaces[ni].Decls
		for di, d := range decls {
			o, ok := d.(ir.Op)
			if !ok || o.Project == nil || int(*o.Project) >= len(p.others) {
				continue
			}
			from := p.others[*o.Project].proj
			if src, ok := from.Sema.Program.Lookup(o.Name).(ir.Op); ok {
				o.Signature = src.Signature
				decls[di] = o
			}
			if sig, ok := from.outerSignatures()[o.Name]; ok {
				p.outer[o.Name] = sig
			}
		}
	}
}

// dropExternal は、診断のうち、相手から読んだ宣言のファイルが位置のものを除く: 相手の仕様の検査は、相手のプロジェクトがする。
// error があれば、その相手を、読む側では解析できない（相手の export の宣言が使う語彙を、読む側が読んでいない、など）ので、相手ごとに
// 一つの CFG_REQ22 にする。
func (p *Project) dropExternal(diags []diag.Diagnostic) []diag.Diagnostic {
	if len(p.external) == 0 {
		return diags
	}
	out := diags[:0:0]
	first := map[int]diag.Diagnostic{}
	for _, d := range diags {
		if d.Span == nil {
			out = append(out, d)
			continue
		}
		i, ext := p.external[d.Span.File]
		if !ext {
			out = append(out, d)
			continue
		}
		if _, seen := first[i]; !seen && d.Severity == diag.Error {
			first[i] = d
		}
	}
	for i, o := range p.others {
		d, failed := first[i]
		if !failed {
			continue
		}
		pos := p.Files.Position(d.Span.File, d.Span.Start)
		msg := fmt.Sprintf("hozo.projects の %s を読めない: 相手の宣言を、このプロジェクトでは、解析できない（%s:%d: %s）",
			o.dir, p.Files.Path(d.Span.File), pos.Line, d.Message)
		if missing := p.missingVocabularies(o); len(missing) > 0 {
			msg += fmt.Sprintf("。相手が読んでいて、このプロジェクトが読んでいない語彙: %s（hozo.vocabularies に足す）", strings.Join(missing, "、"))
		}
		out = append(out, diag.Diagnostic{Severity: diag.Error, Code: "CFG_REQ22", File: p.Config.Path, Message: msg})
	}
	return out
}

// missingVocabularies は、相手 o が語彙を読んでいるプラグインのうち、このプロジェクトが語彙を読んでいないものの名前（辞書順）。
func (p *Project) missingVocabularies(o *other) []string {
	mine := map[string]bool{}
	for _, pl := range p.vocabularyPlugins() {
		mine[pl.Name] = true
	}
	var out []string
	for _, pl := range o.proj.vocabularyPlugins() {
		if len(pl.Manifest.Vocabulary) > 0 && !mine[pl.Name] {
			out = append(out, pl.Name)
		}
	}
	sort.Strings(out)
	return out
}

// prune は、宣言の列 decls（名前空間 prefix の中）を、keep にある FQN の宣言だけに削る。残す宣言からは、デコレータの適用
// （宣言、フィールド、ケースのもの）と、op の本体と、op の reads / effects の節（throws の節は、残す）と、効果の引数を除く。
// 行の遷移を持つ効果（rows に FQN がある）は、行の引数（rows の値の名前）だけを残し、
// export のデコレータの本体が呼ぶ効果（full に FQN がある）は、引数を、すべて残す。
// 説明は、残す。残す宣言のない namespace のブロックと、bind は、除く。
func prune(prefix string, decls []ast.Decl, keep map[string]bool, rows map[string]string, full map[string]bool) []ast.Decl {
	var out []ast.Decl
	qualify := func(name string) string {
		if prefix == "" {
			return name
		}
		return prefix + "." + name
	}
	kept := func(name ast.Ident) bool {
		_, ok := keep[qualify(name.Name)]
		return ok
	}
	body := func(b *ast.ModelBody) {
		if b == nil {
			return
		}
		for _, f := range b.Fields {
			if f != nil {
				f.Decorators = nil
			}
		}
		for _, o := range b.Overrides {
			if o != nil {
				o.Decorators = nil
			}
		}
	}
	for _, d := range decls {
		switch d := d.(type) {
		case *ast.NamespaceDecl:
			fqn := prefix
			for _, seg := range d.Name.Segments {
				if fqn != "" {
					fqn += "."
				}
				fqn += seg.Name
			}
			if d.Decls = prune(fqn, d.Decls, keep, rows, full); len(d.Decls) > 0 {
				out = append(out, d)
			}
		case *ast.ModelDecl:
			if kept(d.Name) {
				d.Decorators = nil
				body(d.Body)
				out = append(out, d)
			}
		case *ast.ScalarDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.UnionDecl:
			if kept(d.Name) {
				d.Decorators = nil
				for _, m := range d.Members {
					if m != nil && m.Type != nil {
						body(m.Type.Body)
					}
				}
				out = append(out, d)
			}
		case *ast.StateDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.AmbientDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.ExceptionDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.EffectDecl:
			if kept(d.Name) {
				d.Decorators = nil
				var params []*ast.OpParam
				if full[qualify(d.Name.Name)] {
					params = d.Params
				} else if row, ok := rows[qualify(d.Name.Name)]; ok {
					for _, prm := range d.Params {
						if prm != nil && prm.Name.Name == row {
							params = append(params, prm)
						}
					}
				}
				d.Params = params
				out = append(out, d)
			}
		case *ast.ReadDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.ClassifyDecl:
			if kept(d.Name) {
				d.Decorators = nil
				for _, c := range d.Cases {
					if c != nil {
						c.Decorators = nil
					}
				}
				out = append(out, d)
			}
		case *ast.DecoratorDecl:
			if kept(d.Name) {
				d.Decorators = nil
				out = append(out, d)
			}
		case *ast.OpDecl:
			if kept(d.Name) {
				d.Decorators = nil
				d.Body = nil
				var clauses []ast.Clause
				for _, c := range d.Clauses {
					if _, throws := c.(*ast.ThrowsClause); throws {
						clauses = append(clauses, c)
					}
				}
				d.Clauses = clauses
				out = append(out, d)
			}
		}
	}
	return out
}
