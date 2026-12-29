package gobase

import (
	"reflect"
	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (b *bodyGen) armBody(p *matchPlan, a *ir.MatchArm, mode matchMode, x string, t ir.Type) {
	if b.armEntered(a, a.Body, mode, x) {
		return
	}
	switch body := a.Body.(type) {
	case ir.BlockBody:
		// ブロック末尾の値の式も未使用判定（markUnused）に含める
		all := body.Statements
		if body.Value != nil {
			all = append(append([]ir.Statement(nil), body.Statements...), ir.ArmValueStmt{Expr: body.Value, Span: a.Span})
		}
		for i, st := range body.Statements {
			b.stmt(st, all[i+1:])
		}
		if body.Value == nil || mode == modeStmt {
			return
		}
		var states []string
		switch v := body.Value.(type) {
		case ir.CallExpr:
			statesOfCall(&v.Call, &states)
		case ir.AtomExpr:
			statesOfAtom(v.Atom, &states)
		case ir.MatchExpr:
			switch mode {
			case modeReturn:
				b.match(&v.Match, modeReturn, "", nil, nil)
			case modeConst:
				if b.matchNever(&v.Match) {
					// 全アーム非復帰の match は x へ代入せず modeReturn として書く（modeStmt だと内側ブロックの value が落ちる）
					b.match(&v.Match, modeReturn, "", nil, nil)
					return
				}
				tmp := b.temp()
				b.matchInto(&v.Match, tmp, t)
				b.line(x + " = " + tmp)
			}
			return
		}
		b.read(states, nil)
		if b.armEntered(a, body.Value, mode, x) {
			return
		}
		b.armValue(body.Value, mode, x, t)
	default:
		b.armValue(a.Body, mode, x, t)
	}
}

func (b *bodyGen) matchNever(m *ir.Match) bool {
	for i := range m.Arms {
		switch body := m.Arms[i].Body.(type) {
		case ir.ThrowBody:
		case ir.BlockBody:
			if !body.Never {
				return false
			}
		case ir.CallExpr:
			if tg, ok := b.targetOf(&body.Call); !ok || !tg.never {
				return false
			}
		default:
			return false
		}
	}
	return true
}

func (b *bodyGen) armEntered(a *ir.MatchArm, value any, mode matchMode, x string) bool {
	if a.Arm == nil || (mode != modeReturn && mode != modeConst) {
		return false
	}
	switch v := value.(type) {
	case ir.CallExpr:
		if tg, ok := b.targetOf(&v.Call); ok && !tg.never {
			b.assignOrReturn(mode, x, b.entered(ir.CallExpr{Call: v.Call}, a.Arm))
			return true
		}
	case ir.AtomExpr:
		b.assignOrReturn(mode, x, b.placed(v.Atom, nil, a.Arm, nil, nil))
		return true
	}
	return false
}

func (b *bodyGen) armValue(body any, mode matchMode, x string, t ir.Type) {
	switch body := body.(type) {
	case ir.CallExpr:
		ci := b.call(&body.Call)
		switch {
		case ci.never:
			b.returnNever(ci)
		case mode == modeReturn:
			b.returnCall(ci)
		case mode == modeConst:
			if ci.ret == nil {
				b.callStmt(ci)
				return
			}
			v := b.temp()
			b.line(v + ", err := " + ci.expr)
			b.fail()
			b.line(x + " = " + b.convert(v, ci.ret, t))
		default:
			b.callStmt(ci)
		}
	case ir.AtomExpr:
		switch mode {
		case modeReturn:
			expr, _ := b.atom(body.Atom, b.ret)
			b.returnValue(expr)
		case modeConst:
			if _, none := body.Atom.(ir.NoneAtom); none {
				return
			}
			expr, _ := b.atom(body.Atom, t)
			b.line(x + " = " + expr)
		}
	case ir.NoneBody:
		if mode == modeReturn {
			b.returnValue("nil")
		}
	case ir.ThrowBody:
		b.returnErr(b.throwValue(&body))
	}
}

// branch はアーム 1 件の枝本体を生成してテキストと終端有無を返す。
func (b *bodyGen) branch(p *matchPlan, a *ir.MatchArm, mode matchMode, x string, t ir.Type, withComment bool) (text string, terminated bool) {
	saved, savedOverrides := b.buf, b.overrides
	b.buf = &strings.Builder{}
	b.push()
	// アーム本体専用の状態は枝内で読み、match が既に読んだ状態は読み直さない
	savedPinned := b.pinned
	b.pinned = map[string]bool{}
	for s := range savedPinned {
		b.pinned[s] = true
	}
	if p.subjectState != "" {
		b.pinned[p.subjectState] = true
	}
	states := armStates(a)
	// 述語状態分類の絞り込み状態は枝冒頭で先に読み、その直後を MustNarrow 挿入位置とする
	checkAt := map[string]int{}
	for _, n := range a.Narrowed {
		if s := ir.Val(n.State); s != "" && !b.pinned[s] && (slices.Contains(states, s) || usesState(reflect.ValueOf(a.Body), s)) {
			b.read([]string{s}, nil)
			b.pinned[s] = true
			checkAt[s] = b.buf.Len()
		}
	}
	b.read(states, nil)
	narrowed := b.narrow(p, a)
	b.terminated = false
	b.armBody(p, a, mode, x, t)
	terminated = b.terminated
	// 絞り込み対象を使ったアームには MustNarrow* を後ろから差し込む（前方位置のずれを防ぐため）
	arm := b.overrides[len(savedOverrides):]
	for i := len(arm) - 1; i >= 0; i-- {
		ov := arm[i]
		if ov.check == "" || !*ov.used {
			continue
		}
		at := checkAt[ov.state] // なければ 0
		body := b.buf.String()
		b.buf = &strings.Builder{}
		b.buf.WriteString(body[:at] + strings.Repeat("\t", b.depth) + b.f.im.Add(runtimePath, "runtime") + "." + ov.check + "\n" + body[at:])
	}
	b.pop()
	text = b.buf.String()
	b.buf, b.overrides, b.pinned = saved, savedOverrides, savedPinned
	if text != "" && withComment {
		head := armCasesText(a)
		if narrowed != "" {
			head += ": " + narrowed
		}
		text = strings.Repeat("\t", b.depth) + "// " + head + "\n" + text
	}
	return text, terminated
}

func usesState(v reflect.Value, fqn string) bool {
	switch v.Kind() {
	case reflect.Interface, reflect.Pointer:
		return !v.IsNil() && usesState(v.Elem(), fqn)
	case reflect.Slice, reflect.Array:
		for i := 0; i < v.Len(); i++ {
			if usesState(v.Index(i), fqn) {
				return true
			}
		}
	case reflect.Struct:
		if a, ok := v.Interface().(ir.StateAtom); ok {
			return a.State == fqn
		}
		for i := 0; i < v.NumField(); i++ {
			if v.Type().Field(i).IsExported() && usesState(v.Field(i), fqn) {
				return true
			}
		}
	}
	return false
}

func armFor(m *ir.Match, name string) *ir.MatchArm {
	for i := range m.Arms {
		for _, c := range m.Arms[i].Cases {
			if c == name {
				return &m.Arms[i]
			}
		}
	}
	return nil
}

func (b *bodyGen) classificationError(classify string) string {
	return "&" + b.f.im.Add(runtimePath, "runtime") + ".ClassificationError{Classify: " + strconv.Quote(classify) + "}"
}

func (b *bodyGen) errorBranch(classify string) string {
	saved, terminated := b.buf, b.terminated
	b.buf = &strings.Builder{}
	b.returnErr(b.classificationError(classify))
	text := b.buf.String()
	b.buf, b.terminated = saved, terminated
	return text
}
