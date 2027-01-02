package gobase

import (
	"errors"
	"fmt"
	"go/format"
	"io"
	"path"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// 仕様を断るエラーコード（TestErrorCodes で仕様と照合する。codeInternal のみ生成器不具合）。
const (
	codeCollision   = "GO_REQ16"    // 生成する名前が当たる
	codeImportCycle = "GO_REQ17"    // 型のパッケージどうしの import が循環する
	codeInnerDir    = "GO_REQ18"    // 基底が作るディレクトリ（inner、types、テストのパッケージ）が、子の名前空間の出力先と重なる
	codeOption      = "GO_REQ19"    // トランスパイラ go へのオプションに、知らないキーがある
	codeVariant     = "GO_REQ20"    // variant の絞り込みの as の型と等しい型のアームが、union に二つ以上ある
	codeSeamOnBody  = "GO_REQ21"    // 単位のトランスパイラが、本体のあるデコレータに、継ぎ目を宣言している
	codeNoModule    = "GO_REQ22"    // オプション module が、書かれていない、文字列でない、空
	codeLiteralType = "GO_REQ23"    // 宣言が、リテラルの型を、Go の形のない位置に使う（基底は、まだ、その Go の形を持たない）
	codeNoGoName    = "GO_REQ24"    // Go の名前を作る位置の名前が、Go の名前にならない（_ で始まる名前、_ だけの変数）
	codeJudgedMatch = "GO_REQ25"    // 例外の本体の match の分類が、述語で決まる分類
	codeWrappedCall = "GO_REQ26"    // 呼び出しに付けた decorator fn が、本体か継ぎ目を持つ
	codeInternal    = "GO-INTERNAL" // 生成器の不具合
)

const runtimePath = "github.com/mew-ton/hozo/plugins/go/runtime"

const (
	fileDoc      = "doc.go"
	fileTypes    = "types.go"
	fileOps      = "ops.go"
	fileStates   = "states.go"
	fileClassify = "classify.go"
	fileWiring   = "wiring.go"
)

// Emit は View の出力 (U, N) の Go ファイルを生成する（診断があれば Files は空、パスの辞書順）。
func Emit(req *sdk.TranspileRequest, stderr io.Writer) ([]plugin.File, []plugin.Diagnostic) {
	view := req.View
	e := &emitter{view: view, stderr: stderr}
	if view.Program.Namespace(view.Viewer) == nil {
		e.errorf(codeInternal, "", "View に、名前空間 %s の Program がない", view.Viewer)
		return nil, e.errs
	}
	// GO_REQ19: 受け付けるオプションは module のみ（値の検証は ModuleOf の GO_REQ22）
	var known struct {
		Module any `json:"module"`
	}
	unknown, err := sdk.Options(req, &known)
	if err != nil {
		e.errorf(codeOption, "", "トランスパイラ go へのオプションを読めない: %v", err)
	}
	for _, key := range unknown {
		e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ go へのオプションに、知らないキー %s がある（あるのは module）", int(view.Config.Index), key)
	}
	layout, err := golang.LayoutOf(view)
	if err != nil {
		if errors.Is(err, golang.ErrNoModule) {
			e.errorf(codeNoModule, "", "名前空間 %s の出力（%d 番目の [[emit]]）に、Go のモジュールの名前がない: hozo.toml の [options.go] に、module = \"<go.mod の module と同じ名前>\" を書く（%v）", view.Viewer, int(view.Config.Index), err)
		} else {
			e.errorf(codeInternal, "", "名前空間 %s の出力先 %q の import パスを求められない: %v", view.Viewer, view.Config.Dir, err)
		}
		return nil, e.errs
	}
	e.layout = layout
	kit, err := golang.TestKitOf(view)
	if err != nil {
		e.errorf(codeInternal, "", "名前空間 %s の、テストの中の組み立てに使う出力の import パスを求められない: %v", view.Viewer, err)
		return nil, e.errs
	}
	e.kit = kit
	e.prepare()
	e.checkInnerDir()
	e.checkTestDir()
	e.checkNames()
	e.checkTestNames()
	e.checkImportCycle()
	e.checkLiteralTypes()
	e.checkGoNames()
	e.checkExceptionBodies()
	e.checkWrappedCalls()
	if len(e.errs) > 0 {
		return nil, e.errs
	}
	files := e.generate()
	if len(e.errs) > 0 {
		return nil, e.errs
	}
	sort.Slice(files, func(i, j int) bool { return files[i].Path < files[j].Path })
	return files, nil
}

type emitter struct {
	view   *ir.View
	stderr io.Writer
	layout *golang.Layout
	shape  *golang.Shape
	kit    *golang.TestKit
	p      *ir.Program
	ns     *ir.Namespace // N

	declNS map[string]string           // 宣言の FQN → 宣言した名前空間
	ops    map[string]golang.OpShape   // N の op（Shape.Ops）を FQN で引く
	units  map[string]golang.StateUnit // 状態の単位を FQN で引く
	// unitOf は N の read / effect の FQN → 所属する状態単位。
	unitOf map[string]golang.StateUnit
	fields fieldNames // New の引数（= 構造体 ops のフィールド）の名前

	// reserved は局所名が避ける識別子（o / ctx / err / ptr と定義パッケージの import 名: GO_REQ3）。
	reserved map[string]bool
	// imports は 1 パス目で確定したファイル別の正規化済み Imports。
	imports map[string]*golang.Imports

	errs []plugin.Diagnostic
	seen map[string]bool // 同じ診断を二度出さない（生成を二度走らせるため）
}

type fieldNames struct {
	leaves, ambient, seams string
	classify               map[string]string // 分類の FQN → 引数の名前
	deps                   map[string]string // 別の名前空間の FQN → 引数の名前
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

func (e *emitter) prepare() {
	e.p = &e.view.Program
	e.ns = e.p.Namespace(e.view.Viewer)
	e.shape = golang.ShapeOf(e.view)
	e.declNS = map[string]string{}
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := e.declNS[ir.Base(d).Name]; !dup {
				e.declNS[ir.Base(d).Name] = e.p.Namespaces[i].Name
			}
		}
	}
	e.ops = map[string]golang.OpShape{}
	for _, o := range e.shape.Ops {
		e.ops[o.FQN] = o
	}
	e.units = map[string]golang.StateUnit{}
	e.unitOf = map[string]golang.StateUnit{}
	for _, u := range e.shape.States {
		e.units[u.FQN] = u
		for _, fqn := range u.Reads {
			e.unitOf[fqn] = u
		}
		for _, fqn := range u.Effects {
			e.unitOf[fqn] = u
		}
	}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Read, ir.Effect:
			if r, ok := x.(ir.Read); ok && r.Implicit {
				continue // implicit read fn と implicit effect fn は、何も出さない（GO_REQ1）
			}
			if fx, ok := x.(ir.Effect); ok && fx.Implicit {
				continue
			}
			if _, placed := e.unitOf[ir.Base(d).Name]; !placed {
				e.errorf(codeInternal, ir.Base(d).Name, "%s %s の宛先の状態の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", ir.KindOf(d), ir.Base(d).Name, e.view.Viewer)
			}
		}
	}
	e.fields = fieldNames{classify: map[string]string{}, deps: map[string]string{}}
	i := 0
	next := func() string { name := e.shape.New[i].Name; i++; return name }
	if len(e.shape.Leaves) > 0 {
		e.fields.leaves = next()
	}
	i += len(e.shape.States)
	for _, fqn := range e.shape.Classify {
		e.fields.classify[fqn] = next()
	}
	for _, d := range e.shape.Deps {
		e.fields.deps[d.Namespace] = next()
	}
	if len(e.shape.Ambient) > 0 {
		e.fields.ambient = next()
	}
	if len(e.shape.Seams) > 0 {
		e.fields.seams = next()
	}
	e.reserved = baseReserved()
	e.imports = map[string]*golang.Imports{}
	// GO_REQ21: 継ぎ目宣言とデコレータ本体の重複（GO_REQ11）
	var seamed []string
	for fqn := range e.view.Config.Seams {
		seamed = append(seamed, fqn)
	}
	sort.Strings(seamed)
	for _, fqn := range seamed {
		if d, ok := golang.OpDecorator(e.p, fqn); ok && d.Body != nil {
			e.errorf(codeSeamOnBody, fqn, "デコレータ %s は、本体を持つ（包み方が、仕様にある）のに、トランスパイラ %s が、継ぎ目を宣言している。本体をなくすか、継ぎ目の宣言をやめる", fqn, e.view.Config.Seams[fqn])
		}
	}
}

func baseReserved() map[string]bool {
	return map[string]bool{"o": true, "ctx": true, "err": true, "ptr": true}
}

func (e *emitter) lookup(fqn string) ir.Decl { return e.p.Lookup(fqn) }

func (e *emitter) op(fqn string) *ir.Op {
	o, _ := ir.As[ir.Op](e.lookup(fqn))
	return o
}

func (e *emitter) read(fqn string) *ir.Read {
	r, _ := ir.As[ir.Read](e.lookup(fqn))
	return r
}

func (e *emitter) effect(fqn string) *ir.Effect {
	x, _ := ir.As[ir.Effect](e.lookup(fqn))
	return x
}

func (e *emitter) inUnit(o *ir.Op) bool {
	for _, f := range e.view.Files {
		if f == o.Span.File {
			return true
		}
	}
	return false
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

func (e *emitter) typeName(fqn string) string { return golang.TypeName(fqn, e.declNS[fqn]) }

// checkInnerDir は inner / types ディレクトリが子名前空間の出力先と衝突する GO_REQ18 を検査する。
func (e *emitter) checkInnerDir() {
	if e.layout.HasTypes {
		child := e.view.Viewer + ".types"
		for _, c := range e.view.Namespaces[child] {
			if int(c.Index) == int(e.view.Config.Index) {
				e.errorf(codeInnerDir, "", "名前空間 %s は関数を持つので、型を、型のパッケージのフォルダ %s に置くが、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
					e.view.Viewer, e.layout.TypesDir, int(c.Index), child)
				break
			}
		}
	}
	if !e.layout.HasInner {
		return
	}
	child := e.view.Viewer + ".inner"
	for _, c := range e.view.Namespaces[child] {
		if int(c.Index) != int(e.view.Config.Index) {
			continue
		}
		at := ""
		for _, o := range e.shape.Ops {
			if !o.Exported {
				at = o.FQN
				break
			}
		}
		e.errorf(codeInnerDir, at, "名前空間 %s は内部の op を持つので、定義を内側のフォルダ %s に置くが、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
			e.view.Viewer, e.layout.DefDir, int(c.Index), child)
		return
	}
}

// generate は 2 パスで全ファイルを生成する（1 パス目で import 集合を集めて Canonical 化し、2 パス目で確定名を使って出力する: GO_REQ2 / GO_REQ3）。
func (e *emitter) generate() []plugin.File {
	e.build()
	if len(e.errs) > 0 {
		return nil
	}
	for key, im := range e.imports {
		e.imports[key] = im.Canonical()
	}
	e.reserved = baseReserved()
	for _, name := range []string{fileOps, fileWiring} {
		if im := e.imports["def/"+name]; im != nil {
			for _, n := range im.Names() {
				e.reserved[n] = true
			}
		}
	}
	return e.build()
}

func (e *emitter) build() []plugin.File {
	var files []plugin.File
	add := func(dir string, f *fileGen) {
		if f == nil {
			return
		}
		content, ok := f.render()
		if !ok {
			return
		}
		files = append(files, plugin.File{Path: path.Join(dir, f.name), Content: content})
	}
	def := e.layout.DefDir
	add(def, e.genDoc(true))
	if e.layout.HasTypes {
		types, classify := e.genTypes(), e.genClassify(classifyTypes)
		if types != nil || classify != nil {
			add(e.layout.TypesDir, e.genTypesDoc())
		}
		add(e.layout.TypesDir, types)
		add(e.layout.TypesDir, classify)
		add(def, e.genReexportTypes(true))
		add(def, e.genOps())
		add(def, e.genStates())
		add(def, e.genClassify(classifyDef))
	} else {
		add(def, e.genTypes())
		add(def, e.genOps())
		add(def, e.genStates())
		add(def, e.genClassify(classifyAll))
	}
	add(def, e.genWiring())
	if e.layout.HasInner {
		entry := e.layout.Dir
		add(entry, e.genDoc(false))
		add(entry, e.genReexportTypes(false))
		add(entry, e.genEntryOps())
		add(entry, e.genEntryStates())
		add(entry, e.genEntryClassify())
	}
	test := e.layout.TestDir
	add(test, e.genTestDoc())
	add(test, e.genTestLeaves())
	add(test, e.genTestClassify())
	add(test, e.genTestSeams())
	add(test, e.genTestFakes())
	var tests []plugin.RequiredTest
	for _, f := range files {
		if path.Dir(f.Path) != test {
			continue
		}
		entries, err := golang.TestMap(f.Path, f.Content)
		if err != nil {
			e.errorf(codeInternal, "", "テストの対応表を作れない（生成器の不具合）: %v", err)
			continue
		}
		tests = append(tests, entries...)
	}
	if len(tests) > 0 {
		files = append(files, sdk.TestMapFile(test, TranspilerName, tests))
	}
	return files
}

type fileGen struct {
	e       *emitter
	name    string
	key     string // "def/<name>" か "entry/<name>" か "test/<name>"
	inDef   bool
	inTest  bool
	inTypes bool
	pkg     string
	doc     string // パッケージのコメント（doc.go だけ）
	im      *golang.Imports
	body    strings.Builder
	usesPtr bool
}

func (e *emitter) newFile(name string, inDef bool) *fileGen {
	f := &fileGen{e: e, name: name, inDef: inDef, pkg: e.layout.DefName, key: "def/" + name}
	if !inDef {
		f.pkg, f.key = e.layout.EntryName, "entry/"+name
	}
	f.im = e.imports[f.key]
	if f.im == nil {
		f.im = golang.NewImports(e.view, e.layout, inDef)
		f.im.Reserve(bodyNames...)
		e.imports[f.key] = f.im
	}
	return f
}

// newTypesFile は HasTypes 時は types パッケージ、そうでなければ定義パッケージにファイルを作る。
func (e *emitter) newTypesFile(name string) *fileGen {
	if !e.layout.HasTypes {
		return e.newFile(name, true)
	}
	f := &fileGen{e: e, name: name, inDef: true, inTypes: true, pkg: e.layout.TypesName, key: "types/" + name}
	f.im = e.imports[f.key]
	if f.im == nil {
		f.im = golang.NewTypesImports(e.view, e.layout)
		f.im.Reserve(bodyNames...)
		e.imports[f.key] = f.im
	}
	return f
}

func (e *emitter) genTypesDoc() *fileGen {
	f := e.newTypesFile(fileDoc)
	f.doc = fmt.Sprintf("// Package types は名前空間 %s の型: 別の名前空間の出力は、ここを import する。使う側は入口のパッケージ %s を import する（入口は、同じ型を、同じ名前で持つ）。\n",
		e.view.Viewer, e.layout.EntryPath)
	return f
}

// bodyNames は生成メソッド内で固定使用し名前空間パッケージを隠す恐れがあるため import 名から除外する識別子（GO_REQ2）。
var bodyNames = []string{"o", "ctx", "err"}

func (f *fileGen) printf(format string, args ...any) { fmt.Fprintf(&f.body, format, args...) }
func (f *fileGen) print(s string)                    { f.body.WriteString(s) }

func (f *fileGen) goType(t ir.Type) string { return golang.GoType(t, f.im) }

func (f *fileGen) zero(t ir.Type) string { return golang.Zero(t, f.im) }

func (f *fileGen) ptr(expr string) string {
	f.usesPtr = true
	return "ptr(" + expr + ")"
}

// render はファイルを組み立てて go/format で整形する（失敗時は GO-INTERNAL として整形前を stderr へ出力: GO_REQ2）。
func (f *fileGen) render() (string, bool) {
	if len(f.e.errs) > 0 {
		// 既に診断が出ている場合は中途半端な本体を整形失敗として重ね報告しない
		return "", false
	}
	if err := f.im.Err(); err != nil {
		f.e.errorf(codeInternal, "", "%s: %v（CFG_REQ15 が通したはずのもの）", path.Join(f.dir(), f.name), err)
		return "", false
	}
	var b strings.Builder
	b.WriteString("// Code generated by hozoc go " + sdk.Version + "; DO NOT EDIT.\n\n")
	b.WriteString(f.doc)
	b.WriteString("package " + f.pkg + "\n")
	if imports := f.im.Render(); imports != "" {
		b.WriteString("\n" + imports)
	}
	if body := strings.TrimRight(f.body.String(), "\n"); body != "" {
		b.WriteString("\n" + body + "\n")
	}
	src, err := format.Source([]byte(b.String()))
	if err != nil {
		f.e.errorf(codeInternal, "", "生成した %s を整形できない（生成器の不具合）: %v", path.Join(f.dir(), f.name), err)
		if f.e.stderr != nil {
			fmt.Fprintf(f.e.stderr, "---- %s（整形前）----\n%s\n", path.Join(f.dir(), f.name), b.String())
		}
		return "", false
	}
	return string(src), true
}

func (f *fileGen) dir() string {
	if f.inTest {
		return f.e.layout.TestDir
	}
	if f.inTypes {
		return f.e.layout.TypesDir
	}
	if f.inDef {
		return f.e.layout.DefDir
	}
	return f.e.layout.Dir
}

func (e *emitter) genDoc(def bool) *fileGen {
	f := e.newFile(fileDoc, def)
	if def && e.layout.HasInner {
		f.doc = fmt.Sprintf("// Package inner は名前空間 %s の定義: 型と、内部の op を含むすべての op。使う側は入口のパッケージ %s を import する。テストは、内部の op をここから呼ぶ。\n",
			e.view.Viewer, e.layout.EntryPath)
		return f
	}
	f.doc = comment(describe("Package "+e.layout.EntryName, e.ns.Description, "名前空間 "+e.view.Viewer+"。"))
	return f
}
