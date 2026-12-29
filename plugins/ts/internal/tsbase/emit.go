package tsbase

import (
	"fmt"
	"path"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// 仕様を断るエラーコード（TestErrorCodes で仕様と照合する。codeInternal だけは、生成器の不具合と、まだ実装していない形）。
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
	e := &emitter{view: view, p: &view.Program, target: target, imports: map[string]string{}, declNS: map[string]string{}}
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
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	content, err := e.typesFile()
	if err != nil {
		return nil, nil, err
	}
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	return []plugin.File{{Path: path.Join(path.Clean(view.Config.Dir), tslang.TypesFile), Content: content}}, nil, nil
}

type emitter struct {
	view   *ir.View
	p      *ir.Program
	ns     *ir.Namespace
	target tslang.Target
	// declNS は、宣言の FQN から、宣言した名前空間。
	declNS map[string]string
	// imports は、types.ts が使う、別の名前空間の FQN から、import のパス。
	imports map[string]string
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

// checkOptions は TS_REQ5（オプションのキー）を検査する。
func (e *emitter) checkOptions() {
	keys := make([]string, 0, len(e.view.Config.Options[TranspilerName]))
	for key := range e.view.Config.Options[TranspilerName] {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ ts へのオプションに、知らないキー %s がある（ts は、オプションを持たない）", int(e.view.Config.Index), key)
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
				e.notYet(name, "op")
			}
		case ir.Read:
			if !x.Implicit {
				e.notYet(name, "read")
			}
		case ir.Effect:
			if !x.Implicit {
				e.notYet(name, "効果")
			}
		case ir.State:
			e.notYet(name, "状態")
		case ir.Classify:
			if _, predicate := x.DecidedBy.(ir.DecidedByPredicate); predicate {
				e.notYet(name, "述語で決まる分類")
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

// emitted は、types.ts に出す宣言（宣言の順）。
func (e *emitter) emitted() []ir.Decl {
	var out []ir.Decl
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model, ir.Scalar, ir.Exception:
			out = append(out, d)
		case ir.Union:
			if _, arms := x.Variant.(ir.UnionVariantArms); arms {
				out = append(out, d)
			}
		}
	}
	return out
}

// checkNames は TS_REQ4（生成する名前が当たる）を検査する。
func (e *emitter) checkNames() {
	first := map[string]string{}
	for _, d := range e.emitted() {
		fqn := ir.NameOf(d)
		name := tslang.DeclName(fqn, e.ns.Name)
		if prev, dup := first[name]; dup {
			e.errorf(codeCollision, fqn, "%s と %s が、どちらも TypeScript の名前 %s になる。どちらかの名前を変える", prev, fqn, name)
			continue
		}
		first[name] = fqn
	}
}
