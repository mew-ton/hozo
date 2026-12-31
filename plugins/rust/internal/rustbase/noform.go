package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"reflect"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Rust 表現を持たない宣言（RUST_REQ22）、非対応位置のリテラル型（RUST_REQ21）、語のない名前（RUST_REQ23）の検査。

const noFormTail = "。トランスパイラ rust は、まだ、その Rust の形を持たない"

// checkNoForm は宣言時点で判定できる RUST_REQ22（本体付きデコレータ適用・呼び出しに付けた本体か継ぎ目のあるデコレータ・形付き例外・ambient・bind・他プロジェクト宣言）を検査する。
func (e *emitter) checkNoForm() {
	for _, d := range e.ns.Decls {
		if project := ir.Base(d).Project; project != nil {
			dir := ""
			if i := int(*project); i >= 0 && i < len(e.p.Projects) {
				dir = " " + e.p.Projects[i].Dir
			}
			e.errorf(codeNoForm, ir.NameOf(d), "%s %s は、別のプロジェクト%s から読んだ宣言（出力する名前空間 %s にある）%s", ir.KindOf(d), ir.NameOf(d), dir, e.view.Viewer, noFormTail)
			break
		}
	}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Exception:
			if x.Shape != nil {
				e.errorf(codeNoForm, x.Name, "exception %s は、形と本体を持つ例外%s", x.Name, noFormTail)
			}
		case ir.Ambient:
			e.errorf(codeNoForm, x.Name, "ambient %s は、ambient の宣言%s", x.Name, noFormTail)
		}
	}
	for _, o := range e.ops {
		if !e.inUnit[o.Name] {
			continue
		}
		for _, app := range o.Decorators {
			if dec, ok := e.opDecorator(app.Decorator); ok && dec.Body != nil {
				e.errorf(codeNoForm, o.Name, "op %s は、本体のあるデコレータ @%s を付けた op%s", o.Name, app.Decorator, noFormTail)
				break
			}
		}
		if o.Body != nil {
			e.checkCallLayers(o)
		}
	}
	for _, b := range e.p.Binds {
		if b.Namespace == e.view.Viewer {
			e.errorf(codeNoForm, b.State, "state %s は、bind の宣言（bind %s to %s）で埋める状態%s", b.State, short(b.State), bindTarget(b.Target), noFormTail)
		}
	}
}

func bindTarget(t ir.BindTarget) string {
	if t.Deep {
		return t.Namespace + ".**"
	}
	return t.Namespace + ".*"
}

// checkLiteralTypes は RUST_REQ21（Rust 表現のない位置でのリテラル型と、状態分類の literal 絞り込み）を検査する。
func (e *emitter) checkLiteralTypes() {
	for _, d := range e.ns.Decls {
		name := ir.NameOf(d)
		if c, ok := ir.As[ir.Classify](d); ok && hasLiteralNarrowing(c) {
			if _, ofStates := c.SubjectStates(); ofStates {
				e.errorf(codeLiteralType, name, "classify %s は、リテラルの型で決まる絞り込み（literal）を持つ、状態の分類%s", name, noFormTail)
				continue
			}
		}
		if usesLiteralType(reflect.ValueOf(d)) {
			e.errorf(codeLiteralType, name, "%s %s は、リテラルの型を、Rust の形のない位置に使う（形があるのは、model のフィールドの型そのものと、union のアームの型そのものと、分類のケースの as の型）%s", ir.KindOf(d), name, noFormTail)
		}
	}
}

func hasLiteralNarrowing(c *ir.Classify) bool {
	for _, cs := range c.Cases {
		for _, as := range cs.As {
			if as.By == ir.NarrowLiteral {
				return true
			}
		}
	}
	return false
}

func isLiteralType(t ir.Type) bool {
	_, ok := t.(ir.LiteralType)
	return ok
}

var (
	literalTypeType = reflect.TypeOf(ir.LiteralType{})
	caseTypingType  = reflect.TypeOf(ir.CaseTyping{})
	wiringType      = reflect.TypeOf(ir.Wiring{})
	fieldType       = reflect.TypeOf(ir.Field{})
	unionArmType    = reflect.TypeOf(ir.UnionArm{})
)

// usesLiteralType はリフレクションで非対応位置の ir.LiteralType を探索する（IR は FQN 参照の木のため循環しない）。
func usesLiteralType(v reflect.Value) bool {
	switch v.Kind() {
	case reflect.Interface, reflect.Pointer:
		return !v.IsNil() && usesLiteralType(v.Elem())
	case reflect.Slice, reflect.Array:
		for i := 0; i < v.Len(); i++ {
			if usesLiteralType(v.Index(i)) {
				return true
			}
		}
	case reflect.Map:
		for it := v.MapRange(); it.Next(); {
			if usesLiteralType(it.Value()) {
				return true
			}
		}
	case reflect.Struct:
		switch v.Type() {
		case literalTypeType:
			return true
		case wiringType, caseTypingType:
			return false
		case fieldType:
			if isLiteralType(v.Interface().(ir.Field).Type) {
				return false
			}
		case unionArmType:
			if isLiteralType(v.Interface().(ir.UnionArm).Type) {
				return false
			}
		}
		for i := 0; i < v.NumField(); i++ {
			if v.Type().Field(i).IsExported() && usesLiteralType(v.Field(i)) {
				return true
			}
		}
	}
	return false
}

// checkWords は RUST_REQ23（Rust 識別子を作る位置で語が 0 個の `_` のみの名前）を検査する。
func (e *emitter) checkWords() bool {
	found := false
	check := func(d ir.Decl, what, name string) {
		if len(rustlang.Words(name)) == 0 {
			found = true
			e.errorf(codeNoWord, ir.NameOf(d), "%s %s の%s %s は、語を持たない（Rust の名前を作れない）", ir.KindOf(d), ir.NameOf(d), what, name)
		}
	}
	e.wordCheck = check
	params := func(d ir.Decl, ps []ir.OpParam) {
		for _, p := range ps {
			check(d, "引数", p.Name)
		}
	}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue
			}
			if x.SynthesizedFrom == nil {
				// インライン model 名は持ち主の位置で検査する
				e.checkDeclName(d)
			}
			for _, f := range x.Fields {
				if isLiteralType(f.Type) {
					continue // リテラルの型のフィールドは、Rust の名前を出さない（コメントの行に、仕様の名前を写すだけ）
				}
				check(d, "フィールド", f.Name)
			}
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue
			}
			e.checkDeclName(d)
			for _, a := range x.Arms {
				check(d, "アーム", a.Name)
			}
		case ir.Scalar:
			e.checkDeclName(d)
		case ir.Exception:
			e.checkDeclName(d)
			params(d, x.Params)
		case ir.State:
			e.checkDeclName(d)
		case ir.Classify:
			if x.DecidedBy != ir.DecidedPredicate {
				continue // 型で決まる分類と、対象のない分類は、何も出さない
			}
			e.checkDeclName(d)
			for _, cs := range x.Cases {
				check(d, "ケース", cs.Name)
			}
		case ir.Read:
			e.checkDeclName(d)
			params(d, x.Params)
		case ir.Effect:
			e.checkDeclName(d)
			params(d, x.Params)
		}
	}
	calledNS := map[string]bool{} // もう見た、呼ぶ先の名前空間
	for _, o := range e.ops {
		d := ir.Decl(*o)
		e.checkDeclName(d)
		params(d, o.Params)
		if e.place(o) != placeWiring {
			continue
		}
		ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
			switch s := st.(type) {
			case ir.ValStmt:
				check(d, " val", s.Name) // 英字で始まる位置の名前は、「の」との間を空ける（`の val _`）
			case ir.ForStmt:
				check(d, " for の変数", s.Var)
			case ir.TryStmt:
				check(d, "受けた例外の名前", s.Catch.Name)
			}
		})
		eachCall(o.Body, func(c *ir.Call) {
			callee, isOp := c.Callee.(ir.OpCallee)
			if !isOp {
				return
			}
			m, known := e.declNS[callee.Op]
			if !known || m == e.view.Viewer || calledNS[m] {
				return
			}
			calledNS[m] = true
			for _, seg := range strings.Split(m, ".") {
				check(d, "配線が呼ぶ名前空間 "+m+" のセグメント", seg)
			}
		})
	}
	e.wordCheck = nil
	return found
}

func (e *emitter) checkDeclName(d ir.Decl) {
	name := ir.NameOf(d)
	for _, seg := range strings.Split(strings.TrimPrefix(name, e.view.Viewer+"."), ".") {
		e.wordCheck(d, "宣言の名前", seg)
	}
}

// checkCallLayers は、op o の配線の本体の呼び出しに付けた decorator fn のうち、本体か継ぎ目を持つものを、RUST_REQ22 で断る。
func (e *emitter) checkCallLayers(o *ir.Op) {
	eachCall(o.Body, func(c *ir.Call) {
		for _, app := range c.Decorators {
			dec, ok := e.opDecorator(app.Decorator)
			switch {
			case !ok:
			case dec.Body != nil:
				e.errorf(codeNoForm, o.Name, "op %s は、呼び出しに、本体のあるデコレータ @%s を付けた%s", o.Name, app.Decorator, noFormTail)
			case e.view.Config.Seams[app.Decorator] != "":
				e.errorf(codeNoForm, o.Name, "op %s は、呼び出しに、継ぎ目のあるデコレータ @%s を付けた%s", o.Name, app.Decorator, noFormTail)
			}
		}
	})
}
