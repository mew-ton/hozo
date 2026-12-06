package rustbase

import (
	"fmt"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// 仕様を断るエラーコード: plugins/rust/spec/rust.hozo の、断る要求のケースの名前（例外が、デコレータ error で指す。TestErrorCodes が、
// 仕様と突き合わせる）。codeInternal だけは、要求ではない: 生成器の不具合と、まだ実装していない形（unimplemented.go）。
const (
	codeCollision   = "RUST_REQ16"    // 生成する名前が当たる
	codeModuleName  = "RUST_REQ17"    // 出力先のディレクトリの名前が、Rust のモジュールの名前にならない
	codeOverlap     = "RUST_REQ18"    // 基底のファイルか相乗りのモジュールが、子の名前空間の出力先と重なる
	codeOption      = "RUST_REQ19"    // トランスパイラ rust へのオプションに、知らないキーがある
	codeSourceDir   = "RUST_REQ20"    // 出力先が、source_dir の下にない
	codeLiteralType = "RUST_REQ21"    // 宣言が、リテラルの型を、Rust の形のない位置に使う
	codeNoForm      = "RUST_REQ22"    // 基底が、まだ Rust の形を持たない宣言
	codeInternal    = "RUST-INTERNAL" // 生成器の不具合と、まだ実装していない形
)

// 基底のファイル名（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ2 の「ファイル」）。baseModules は、拡張子を除いた名前（mod.rs が
// 宣言するモジュールの名前）の、辞書順。
const (
	fileMod    = "mod.rs"
	fileTypes  = "types.rs"
	fileOps    = "ops.rs"
	fileStates = "states.rs"
	fileWiring = "wiring.rs"
)

var baseModules = []string{"classify", "ops", "states", "types", "wiring"}

// crateNames は、基底のファイルが、完全なパスの頭に書くクレートの名前（Requirement.RUST_REQ17）。
var crateNames = map[string]bool{"std": true, "hozo_runtime": true, "serde": true, "serde_json": true}

// optionSourceDir は、トランスパイラ rust へのオプションの、ただ一つのキー（Requirement.RUST_REQ19）。defaultSourceDir は、その既定の値。
const (
	optionSourceDir  = "source_dir"
	defaultSourceDir = "src"
)

// moduleNameRE は、Rust のモジュールの名前にできるディレクトリの名前（Requirement.RUST_REQ17）: ASCII の小文字か `_` で始まり、
// ASCII の小文字と数字と `_` が続く。`_` だけの名前と、予約語と、クレートの名前は、別に除く。
var moduleNameRE = regexp.MustCompile(`^[a-z_][a-z0-9_]*$`)

// Emit は、要求の View の出力 (U, N) のファイルを作る（plugins/rust/spec/rust.hozo）。読むのは、要求だけ（ファイルも、環境変数も、読まない）。
// 診断があれば、ファイルは返さない。ファイルはパスの辞書順。
func Emit(req *sdk.TranspileRequest) ([]plugin.File, []plugin.Diagnostic) {
	view := req.View
	e := &emitter{view: view, transpiler: req.Transpiler}
	if view.Program.Namespace(view.Viewer) == nil {
		e.errorf(codeInternal, "", "View に、名前空間 %s の Program がない", view.Viewer)
		return nil, e.errs
	}
	e.checkOptions()
	e.checkLayout()
	if len(e.errs) > 0 {
		return nil, e.errs
	}
	e.prepare()
	e.checkNoForm()
	e.checkLiteralTypes()
	e.checkUnimplemented()
	e.checkIdentifiers()
	e.checkNames()
	if len(e.errs) > 0 {
		// 配線の本体が持つ、RUST_REQ22 の書き方（try、型を unknown にそろえる式）は、本体を書くときに分かる: 宣言を断ったときも、
		// それだけは、足す（ほかの診断は、断った宣言から生じたものでありうるので、足さない）
		declared := e.errs
		e.errs = nil
		e.genWiring()
		for _, d := range e.errs {
			if d.Code == codeNoForm {
				declared = append(declared, d)
			}
		}
		return nil, declared
	}
	files := e.generate()
	if len(e.errs) > 0 {
		return nil, e.errs
	}
	sort.Slice(files, func(i, j int) bool { return files[i].Path < files[j].Path })
	return files, nil
}

// emitter は一つの出力 (U, N) を作る状態。
type emitter struct {
	view       *ir.View
	transpiler string
	p          *ir.Program
	ns         *ir.Namespace // N

	// dir は Dir(U, N)。mods は、出力のパスの、crate より後ろのモジュールの名前（Requirement.RUST_REQ2 の「モジュールとパス」）。
	dir  string
	mods []string
	// sourceDir は、オプション source_dir（整えたもの）。
	sourceDir string
	// children は、mod.rs の「子孫の名前空間」の段の木。piggybacks は、相乗りのモジュールの名前（辞書順）。
	children   *modTree
	piggybacks []string

	declNS map[string]string // 宣言の FQN → 宣言した名前空間
	// units は、状態の単位（基底の状態。宣言順）。unitOf は、N の read と効果の FQN → それをメソッドに持つ単位。
	units  []*unit
	unitOf map[string]*unit
	// ops は、N の op のうち、出すもの（単位の対象の op。宣言順）。
	ops []*ir.Op

	errs []plugin.Diagnostic
	seen map[string]bool
}

// unit は、状態の単位一つ（Requirement.RUST_REQ7 の「状態の単位」）: trait `<状態>State`。
type unit struct {
	state    *ir.State
	typeName string // trait の名前
	param    string // Impl::new の引数（= Impl のフィールド）の名前
	reads    []*ir.Read
	effects  []*ir.Effect
}

func (e *emitter) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if e.seen == nil {
		e.seen = map[string]bool{}
	}
	if e.seen[key] {
		return
	}
	e.seen[key] = true
	e.errs = append(e.errs, d)
}

// sourceDirOf は、出力の設定 cfg の、オプション source_dir を、整えたもの（`/` 区切り、path.Clean）。書かれていなければ、既定の src。
// 文字列でない、空、絶対パス、`..` を含むなら、ok は偽（Requirement.RUST_REQ20）。
func sourceDirOf(cfg ir.NamespaceConfig, transpiler string) (dir string, raw any, ok bool) {
	v, written := cfg.Options[transpiler][optionSourceDir]
	if !written {
		return defaultSourceDir, defaultSourceDir, true
	}
	s, isString := v.(string)
	if !isString || s == "" {
		return "", v, false
	}
	s = filepath.ToSlash(s)
	if strings.HasPrefix(s, "/") || (len(s) >= 2 && s[1] == ':') {
		return "", v, false
	}
	for _, seg := range strings.Split(s, "/") {
		if seg == ".." {
			return "", v, false
		}
	}
	return path.Clean(s), v, true
}

// modulesOf は、出力先 dir の、source_dir より下のディレクトリの名前の並び。dir が source_dir の下になければ（source_dir そのものでも）、ok は偽。
func modulesOf(sourceDir, dir string) (mods []string, ok bool) {
	dir = path.Clean(filepath.ToSlash(dir))
	rest := dir
	if sourceDir != "." {
		var under bool
		rest, under = strings.CutPrefix(dir, sourceDir+"/")
		if !under {
			return nil, false
		}
	}
	if rest == "" || rest == "." || rest == ".." || strings.HasPrefix(rest, "../") || strings.HasPrefix(rest, "/") {
		return nil, false
	}
	return strings.Split(rest, "/"), true
}

// checkOptions は RUST_REQ19: オプションのキーは source_dir だけ。位置なし。
func (e *emitter) checkOptions() {
	var keys []string
	for key := range e.view.Config.Options[e.transpiler] {
		if key != optionSourceDir {
			keys = append(keys, key)
		}
	}
	sort.Strings(keys)
	for _, key := range keys {
		e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ rust へのオプションに、知らないキー %s がある（あるのは %s）", int(e.view.Config.Index), key, optionSourceDir)
	}
}

// checkLayout は、出力のパスを求め、RUST_REQ20（出力先は、source_dir の下）、RUST_REQ17（出力先のディレクトリの名前は、Rust の
// モジュールの名前になる）、RUST_REQ18（基底のファイルと相乗りのモジュールは、子の名前空間の出力先と、重ならない）を確かめる。位置なし。
func (e *emitter) checkLayout() {
	cfg := e.view.Config
	e.dir = path.Clean(filepath.ToSlash(cfg.Dir))
	sourceDir, raw, ok := sourceDirOf(cfg, e.transpiler)
	if !ok {
		e.errorf(codeSourceDir, "", "トランスパイラ rust へのオプション %s（%v）から、出力のパスを作れない: 空でない文字列で、プロジェクトのルートからの相対パス（.. を含まない）を書く（名前空間 %s の出力先は %s）",
			optionSourceDir, raw, e.view.Viewer, e.dir)
		return
	}
	e.sourceDir = sourceDir
	mods, ok := modulesOf(sourceDir, e.dir)
	if !ok {
		e.errorf(codeSourceDir, "", "名前空間 %s の出力先 %s が、トランスパイラ rust へのオプション %s のディレクトリ %s の下にない（クレートのルートのファイルがあるディレクトリの下に出力する。%s そのものにも、出力できない）",
			e.view.Viewer, e.dir, optionSourceDir, sourceDir, sourceDir)
		return
	}
	e.mods = mods
	for _, name := range mods {
		var why string
		switch {
		case !moduleNameRE.MatchString(name) || name == "_":
			why = "ASCII の小文字か _ で始まり、ASCII の小文字と数字と _ が続く名前でない"
		case keywords[name]:
			why = "Rust の予約語"
		case crateNames[name]:
			why = "基底のファイルが、完全なパスの頭に書くクレートの名前"
		default:
			continue
		}
		e.errorf(codeModuleName, "", "名前空間 %s の出力先 %s の、ディレクトリの名前 %s は、Rust のモジュールの名前にできない（%s）。単位の out か、名前空間の名前を直す",
			e.view.Viewer, e.dir, name, why)
	}

	// 相乗りのモジュール（Requirement.RUST_REQ2 の「相乗りのファイル」）: 単位の transpilers のうち、rust 自身を除いたもの
	for _, t := range cfg.Transpilers {
		if t == e.transpiler {
			continue
		}
		name := strings.ReplaceAll(t, "-", "_")
		e.piggybacks = append(e.piggybacks, name)
		if isBaseModule(name) || crateNames[name] {
			e.errorf(codeOverlap, "", "%d 番目の [[emit]] のトランスパイラ %s の、相乗りのモジュールの名前 %s が、基底のファイルの名前か、基底のファイルが書くクレートの名前と同じ",
				int(cfg.Index), t, name)
		}
	}
	sort.Strings(e.piggybacks)

	// 子孫の名前空間（Requirement.RUST_REQ2 の「mod.rs」）: 同じ単位が出力する、N の子孫の名前空間のうち、N との間に、同じ単位が出力する
	// 名前空間を挟まないもの
	descendants := map[string]string{} // 名前空間 → 出力先
	for name, list := range e.view.Namespaces {
		if !strings.HasPrefix(name, e.view.Viewer+".") {
			continue
		}
		for _, c := range list {
			if int(c.Index) == int(cfg.Index) {
				descendants[name] = path.Clean(filepath.ToSlash(c.Dir))
			}
		}
	}
	var names []string
	for name := range descendants {
		names = append(names, name)
	}
	sort.Strings(names)
	e.children = &modTree{}
	for _, name := range names {
		between := false
		for _, other := range names {
			between = between || strings.HasPrefix(name, other+".")
		}
		if between {
			continue
		}
		rest, under := strings.CutPrefix(descendants[name], e.dir+"/")
		if !under || rest == "" {
			e.errorf(codeInternal, name, "子孫の名前空間 %s の出力先 %s が、名前空間 %s の出力先 %s の下にない（mod.rs に、モジュールを宣言できない）", name, descendants[name], e.view.Viewer, e.dir)
			continue
		}
		segs := strings.Split(rest, "/")
		if isBaseModule(segs[0]) {
			e.errorf(codeOverlap, "", "名前空間 %s の基底のファイル %s.rs が、同じ単位（%d 番目の [[emit]]）が出力する子孫の名前空間 %s の出力先 %s と重なる", e.view.Viewer, segs[0], int(cfg.Index), name, descendants[name])
		}
		for _, pb := range e.piggybacks {
			if pb == segs[0] {
				e.errorf(codeOverlap, "", "名前空間 %s の相乗りのモジュール %s が、同じ単位（%d 番目の [[emit]]）が出力する子孫の名前空間 %s の出力先 %s と重なる", e.view.Viewer, pb, int(cfg.Index), name, descendants[name])
			}
		}
		e.children.add(segs)
	}
}

func isBaseModule(name string) bool {
	for _, b := range baseModules {
		if b == name {
			return true
		}
	}
	return false
}

// modTree は、mod.rs の「子孫の名前空間」の段の、モジュールの木: 葉は、ファイルを指す `pub mod <名前>;`、途中は、中身を書いた
// `pub mod <名前> { … }`。
type modTree struct {
	kids map[string]*modTree
}

func (t *modTree) add(segs []string) {
	if len(segs) == 0 {
		return
	}
	if t.kids == nil {
		t.kids = map[string]*modTree{}
	}
	k := t.kids[segs[0]]
	if k == nil {
		k = &modTree{}
		t.kids[segs[0]] = k
	}
	k.add(segs[1:])
}

// render は、木を、字下げ indent で書く。名前の辞書順。
func (t *modTree) render(indent string) string {
	var names []string
	for name := range t.kids {
		names = append(names, name)
	}
	sort.Strings(names)
	var b strings.Builder
	for _, name := range names {
		if k := t.kids[name]; len(k.kids) > 0 {
			b.WriteString(indent + "pub mod " + name + " {\n" + k.render(indent+"    ") + indent + "}\n")
			continue
		}
		b.WriteString(indent + "#[rustfmt::skip]\n" + indent + "pub mod " + name + ";\n")
	}
	return b.String()
}

// prepare は、View から、生成の間ずっと使う表を作る。
func (e *emitter) prepare() {
	e.p = &e.view.Program
	e.ns = e.p.Namespace(e.view.Viewer)
	e.declNS = map[string]string{}
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := e.declNS[ir.NameOf(d)]; !dup {
				e.declNS[ir.NameOf(d)] = e.p.Namespaces[i].Name
			}
		}
	}
	files := map[string]bool{}
	for _, f := range e.view.Files {
		files[f] = true
	}
	// 状態の単位（基底の状態。宣言順）と、Impl::new の引数の名前（予約語なら末尾に _。先に並んだ引数と当たれば、当たらなくなるまで _ を足す）
	byState := map[string]*unit{}
	taken := map[string]bool{}
	for _, d := range e.ns.Decls {
		st, ok := ir.As[ir.State](d)
		if !ok {
			continue
		}
		u := &unit{state: st, typeName: unitTypeName(st.Name), param: ident(short(st.Name))}
		for taken[u.param] {
			u.param += "_"
		}
		taken[u.param] = true
		byState[st.Name] = u
		e.units = append(e.units, u)
	}
	e.unitOf = map[string]*unit{}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Read:
			if u := byState[x.State]; u != nil {
				r := x
				u.reads = append(u.reads, &r)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "read %s の読む状態 %s の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, x.State, e.view.Viewer)
			}
		case ir.Effect:
			t, builtin := x.Target.(ir.BuiltinTarget)
			if !builtin {
				continue // 宛先が分類の遷移の効果は、まだ実装していない（checkUnimplemented が断る）
			}
			if u := byState[t.State]; u != nil {
				x := x
				u.effects = append(u.effects, &x)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "effect %s の宛先の状態 %s の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, t.State, e.view.Viewer)
			}
		case ir.Op:
			if files[x.Span.File] {
				o := x
				e.ops = append(e.ops, &o)
			}
		}
	}
}

// lookup は FQN の宣言。なければ nil。
func (e *emitter) lookup(fqn string) ir.Decl { return e.p.Lookup(fqn) }

// typeName は宣言 fqn の Rust の型の名前（修飾なし）。
func (e *emitter) typeName(fqn string) string { return typeNameOf(fqn, e.declNS[fqn]) }

// typeDecl は、N の宣言 d が、types.rs に出す宣言か（Requirement.RUST_REQ1）: model（View が見る側のために合成したものを除く）、scalar、
// union（arms）、exception、effect。
func (e *emitter) typeDecl(d ir.Decl) bool {
	switch x := d.(type) {
	case ir.Model:
		if x.SynthesizedFrom == nil {
			return true
		}
		_, fromOp := ir.As[ir.Op](e.lookup(ir.Val(x.SynthesizedFrom)))
		return !fromOp
	case ir.Union:
		return x.Variant == ir.UnionArms
	case ir.Scalar, ir.Exception, ir.Effect:
		return true
	}
	return false
}

// generate は、すべてのファイルを作る。
func (e *emitter) generate() []plugin.File {
	bodies := map[string]string{
		fileTypes:  e.genTypes(),
		fileStates: e.genStates(),
		fileOps:    e.genOps(),
		fileWiring: e.genWiring(),
	}
	var files []plugin.File
	made := map[string]bool{}
	for _, name := range []string{fileOps, fileStates, fileTypes, fileWiring} {
		body := strings.TrimRight(bodies[name], "\n")
		if body == "" {
			continue
		}
		made[strings.TrimSuffix(name, ".rs")] = true
		files = append(files, plugin.File{Path: path.Join(e.dir, name), Content: header() + "\n#![allow(dead_code, unused_imports)]\n\nuse super::*;\n\n" + body + "\n"})
	}
	files = append(files, plugin.File{Path: path.Join(e.dir, fileMod), Content: e.genMod(made)})
	return files
}

// header は、ファイルの頭の一行（Requirement.RUST_REQ2 の「ファイル」）。
func header() string {
	return "// Code generated by hozoc rust " + sdk.Version + "; DO NOT EDIT.\n"
}

// genMod は mod.rs（Requirement.RUST_REQ2 の「mod.rs」）。made は、作った基底のファイルの、モジュールの名前。段の間は一行空け、
// 当たるものがない段は、書かない。
func (e *emitter) genMod(made map[string]bool) string {
	sections := []string{header()}
	description := "名前空間 " + e.view.Viewer + "。"
	if b := body(e.ns.Description); b != "" {
		description = b
	}
	sections = append(sections, comment("//!", description, ""))
	var mods, uses string
	for _, name := range baseModules {
		if !made[name] {
			continue
		}
		mods += "#[rustfmt::skip]\nmod " + name + ";\n"
		if name != "wiring" {
			uses += "pub use " + name + "::*;\n"
		}
	}
	var piggybacks string
	for _, name := range e.piggybacks {
		piggybacks += "#[rustfmt::skip]\npub mod " + name + ";\n"
	}
	for _, s := range []string{mods, uses, e.children.render(""), piggybacks} {
		if s != "" {
			sections = append(sections, s)
		}
	}
	return strings.Join(sections, "\n")
}
