package tsbase

import (
	"fmt"
	"path"
	"slices"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// 仕様を断るエラーコード。codeInternal だけは、生成器の不具合と、まだ実装していない形。
const (
	codeCollision = "TS_REQ4"     // 生成する名前が当たる
	codeOption    = "TS_REQ5"     // トランスパイラ ts へのオプションに、キーがある
	codeTarget    = "TS_REQ9"     // 対象が食い違う
	codeInternal  = "TS-INTERNAL" // 生成器の不具合と、まだ実装していない形
)

// Emit は View の出力 (U, N) の TypeScript ファイルを生成する（診断があれば Files は空）。
func Emit(req *sdk.TranspileRequest) ([]plugin.File, []plugin.Diagnostic, error) {
	view := req.View
	target, declared, err := tslang.TargetOf(view.Config)
	if err != nil {
		return nil, nil, err
	}
	async, err := tslang.AsyncOf(view)
	if err != nil {
		return nil, nil, err
	}
	e := &emitter{view: view, p: &view.Program, target: target, async: async, imports: map[string]string{}, declNS: map[string]string{}}
	e.ns = e.p.Namespace(view.Viewer)
	if e.ns == nil {
		e.errorf(codeInternal, "", "View に、名前空間 %s の Program がない", view.Viewer)
		return nil, e.errs, nil
	}
	for _, ns := range e.p.Namespaces {
		for _, d := range ns.Decls {
			e.declNS[ir.NameOf(d)] = ns.Name
		}
	}
	e.checkOptions()
	e.checkTargets(declared)
	e.checkUnimplemented()
	e.checkNames()
	var ops *opsModel
	if len(e.errs) == 0 {
		ops = e.collectOps()
		e.checkOpsNames(ops)
	}
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	dir := path.Clean(view.Config.Dir)
	e.imports = map[string]string{}
	content, err := e.typesFile()
	if err != nil {
		return nil, nil, err
	}
	files := []plugin.File{{Path: path.Join(dir, tslang.TypesFile), Content: content}}
	if ops != nil {
		content, err := e.opsFile(ops)
		if err != nil {
			return nil, nil, err
		}
		files = append(files, plugin.File{Path: path.Join(dir, tslang.OpsFile), Content: content})
	}
	if tests := e.testsFile(ops); tests != "" {
		p := path.Join(dir, tslang.TestsFile)
		files = append(files, plugin.File{Path: p, Content: tests}, sdk.TestMapFile(dir, TranspilerName, testMap(p, tests)))
	}
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	return files, nil, nil
}

type emitter struct {
	view   *ir.View
	p      *ir.Program
	ns     *ir.Namespace
	target tslang.Target
	async  tslang.Async
	// declNS は、宣言の FQN から、宣言した名前空間。
	declNS map[string]string
	// imports は、いま作っているファイルが使う、別の名前空間の FQN から、import のパス。
	imports map[string]string
	// qualify は、N の宣言も、別の名前空間と同じに、名前空間の名前で引くか（tests.ts。TS_REQ26）。
	qualify bool
	// runner は、テストの道具のモジュール（TS_REQ26）。
	runner string
	// local と values は、ops.ts が使う N の名前と、そのうち値として使う名前。
	local  map[string]bool
	values map[string]bool
	// crash は、生成中に見つけた、マニフェストの誤り（異常終了: TS_REQ8）。
	crash error
	errs  []plugin.Diagnostic
	seen  map[string]bool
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

// checkOptions は TS_REQ5（オプションのキーと値）を検査し、テストの道具を決める。
func (e *emitter) checkOptions() {
	options := e.view.Config.Options[TranspilerName]
	keys := make([]string, 0, len(options))
	for key := range options {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	e.runner = tslang.TestRunners[0]
	for _, key := range keys {
		if key != tslang.TestOption {
			e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ ts へのオプションに、知らないキー %s がある（ts のオプションは %s だけ）", int(e.view.Config.Index), key, tslang.TestOption)
			continue
		}
		v, _ := options[key].(string)
		if !slices.Contains(tslang.TestRunners, v) {
			e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ ts へのオプション %s の値 %v は、%s のどれでもない", int(e.view.Config.Index), key, options[key], strings.Join(tslang.TestRunners, "、"))
			continue
		}
		e.runner = v
	}
}

// checkTargets は TS_REQ9 の、単位のアドオンが違う target を宣言する設定を検査する。
func (e *emitter) checkTargets(declared []tslang.Declared) {
	for _, d := range declared[min(1, len(declared)):] {
		if d.Target != declared[0].Target {
			e.errorf(codeTarget, "", "%d 番目の [[emit]] の、トランスパイラ %s の target %q と、トランスパイラ %s の target %q が、食い違う。対象ごとに、単位を分ける",
				int(e.view.Config.Index), declared[0].Transpiler, declared[0].Target, d.Transpiler, d.Target)
			return
		}
	}
}

// notYet は、まだ TypeScript の形を持たない宣言を TS-INTERNAL で断る（TS_REQ1）。
func (e *emitter) notYet(name, what string) {
	e.errorf(codeInternal, name, "まだ実装していない: %s（%s）", what, name)
}

// checkUnimplemented は、この段で形を持たない対象を断る（TS_REQ1）。
func (e *emitter) checkUnimplemented() {
	for _, d := range e.ns.Decls {
		name := ir.NameOf(d)
		if ir.Base(d).Project != nil {
			e.notYet(name, "別のプロジェクトから読んだ宣言")
			continue
		}
		switch x := d.(type) {
		case ir.Op:
			if !x.Implicit && x.Extern == nil && e.view.InUnit(x.Name) {
				e.checkUnitOp(&x)
			}
		case ir.Classify:
			if byPredicate(&x) && ofStates(&x) && narrows(&x) {
				e.notYet(name, "型で決まる絞り込みの as を持つケースのある、述語で決まる状態の分類")
			}
		case ir.Ambient:
			e.notYet(name, "ambient の値")
		case ir.Scalar:
			if x.Ambient != nil && *x.Ambient {
				e.notYet(name, "ambient の型")
			}
		case ir.Exception:
			if x.Shape != nil {
				e.notYet(name, "形を持つ例外")
			}
		}
	}
}

// emitted は、types.ts に出す宣言（宣言の順）。見る側のために op の引数から合成した model は、出さない（TS_REQ1）。
func (e *emitter) emitted() []ir.Decl {
	var out []ir.Decl
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if _, fromOp := ir.As[ir.Op](e.p.Lookup(ir.Val(x.SynthesizedFrom))); !fromOp {
				out = append(out, d)
			}
		case ir.Scalar, ir.Exception:
			out = append(out, d)
		case ir.Union:
			if _, arms := x.Variant.(ir.UnionVariantArms); arms {
				out = append(out, d)
			}
		case ir.Classify:
			if byPredicate(&x) {
				out = append(out, d)
			}
		}
	}
	return out
}

// narrows は、c に、型で決まる絞り込みの as を持つケースがあるか。
func narrows(c *ir.Classify) bool {
	for _, k := range c.Cases {
		for _, a := range k.As {
			switch a.By.(type) {
			case ir.NarrowByPresence, ir.NarrowByVariant, ir.NarrowByLiteral:
				return true
			}
		}
	}
	return false
}

// checkNames は TS_REQ4（生成する名前が当たる）を検査する。
func (e *emitter) checkNames() {
	file := e.names(tslang.TypesFile)
	for _, d := range e.emitted() {
		fqn := ir.NameOf(d)
		name := tslang.DeclName(fqn, e.ns.Name)
		file.add(name, fqn, fqn)
		if c, ok := d.(ir.Classify); ok && !ofStates(&c) {
			file.add(tslang.CasesIface(name), "分類 "+fqn+" の述語", fqn)
			file.add(tslang.ClassifyFunc(name), "分類 "+fqn+" の判定の関数", fqn)
		}
	}
	if len(e.effects()) > 0 {
		file.add(tslang.EffectsConst, "効果を名指す値", "")
	}
}

// checkUnitOp は、単位の対象の op の、この段で形を持たない書き方を断る（TS_REQ1）。
func (e *emitter) checkUnitOp(o *ir.Op) {
	if o.Body != nil {
		e.checkWiring(o)
	}
}
