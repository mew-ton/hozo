package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (e *emitter) genWiring() string {
	var methods []string
	for _, o := range e.ops {
		if e.place(o) != placeWiring {
			continue
		}
		if len(e.seamsOf(o)) > 0 {
			// 継ぎ目付き配線は `<op>_body` として出し、外側は ops.rs 側で出す（RUST_REQ10）
			methods = append(methods, doc(bodyMethod(o)+" は op "+o.Name+" の中身（配線の本体）。外側の "+rustlang.Ident(short(o.Name))+" が、継ぎ目を通して呼ぶ。", "    ")+
				"    pub(super) "+e.bodySignature(o)+" {\n"+e.body(o)+"    }\n")
			continue
		}
		vis := "pub(crate)"
		if o.Exported {
			vis = "pub"
		}
		methods = append(methods, doc(opComment(o), "    ")+"    "+vis+" "+e.opSignature(o)+" {\n"+e.body(o)+"    }\n")
	}
	if len(methods) == 0 {
		return ""
	}
	return "impl Impl {\n" + strings.Join(methods, "\n") + "}\n"
}

type local struct {
	name string  // 仕様の名前
	rust string  // Rust の名前
	typ  ir.Type // 仕様の型（受けた例外の名前は、値でないので nil）
	id   int     // 本体の中で、宣言した順の番号（引数が先）
	// closures は宣言位置を囲む try クロージャ数。
	closures int
}

// wiringBody は配線本体の 2 パス生成器（1 パス目で変数参照位置を集め、2 パス目で未使用抑制等を確定して出力する）。
type wiringBody struct {
	e *emitter
	o *ir.Op
	// read は local.id → 最終参照位置、known は 1 パス目の結果（1 パス目中は nil で全変数既読扱い）。
	read   map[int]int
	reads  int
	known  map[int]int
	scopes []map[string]*local
	nextID int
	// taken は一時変数 `v<n>` が避ける識別子集合（RUST_REQ8）。
	taken    map[string]bool
	nextTemp int
	// states は現在の文の直前で読んだ状態、pinned は外側 match で既読のため再読しない状態。
	states map[string]string
	pinned map[string]string
	// avoid は状態読み出し変数名が衝突を避けるべき match アーム内の宣言名。
	avoid      map[string]bool
	narrowings []narrowing
	where      string
	closures   int
	// hoisted は現在の文・式の直前へ巻き上げる行（受けた例外フィールド参照の let）。
	hoisted []string
}

func (w *wiringBody) unimplemented(what string) {
	w.e.errorf(codeInternal, w.o.Name, "まだ実装していない: %s（op %s の配線の本体）", what, w.o.Name)
}

func (w *wiringBody) internal(format string, args ...any) {
	w.e.errorf(codeInternal, w.o.Name, "op %s の配線の本体: %s（検査を通った IR には来ないはずの形）", w.o.Name, fmt.Sprintf(format, args...))
}

func (e *emitter) body(o *ir.Op) string {
	first := &wiringBody{e: e, o: o}
	first.run()
	second := &wiringBody{e: e, o: o, known: first.read}
	return second.run()
}

// run は本体を 1 パス出力する（未使用引数に `let _ = &arg;`、void 配線末尾に `Ok(())`）。
func (w *wiringBody) run() string {
	w.read = map[int]int{}
	w.taken = map[string]bool{}
	w.push()
	params := make([]*local, len(w.o.Params))
	for i, p := range w.o.Params {
		params[i] = w.declare(p.Name, p.Type)
	}
	ir.WalkStatements(w.o.Body.Statements, func(st ir.Statement) {
		switch s := st.(type) {
		case ir.ValStmt:
			w.taken[rustlang.Ident(s.Name)] = true
		case ir.ForStmt:
			w.taken[rustlang.Ident(s.Var)] = true
		case ir.TryStmt:
			w.taken[rustlang.Ident(s.Catch.Name)] = true
		}
		atoms := w.e.ownAtoms(st)
		if x, ok := ir.StatementExpr(st); ok {
			if mx, isMatch := x.(ir.MatchExpr); isMatch {
				for i := range mx.Match.Arms {
					atoms = append(atoms, armBodyAtoms(mx.Match.Arms[i].Body)...)
				}
			}
		}
		for _, state := range w.e.atomStates(atoms) {
			w.taken[rustlang.Ident(short(state))] = true
		}
	})
	lines, ends := w.block(w.o.Body.Statements)
	if !ends {
		if w.o.Returns != nil {
			w.unimplemented("return で終わらない、値を返す配線")
		}
		lines = append(lines, "Ok(())")
	}
	var head []string
	for _, p := range params {
		if !w.isRead(p) {
			head = append(head, "let _ = &"+p.rust+";")
		}
	}
	var b strings.Builder
	for _, line := range indent(append(head, lines...), "        ") {
		b.WriteString(line + "\n")
	}
	return b.String()
}

func indent(lines []string, prefix string) []string {
	out := make([]string, len(lines))
	for i, line := range lines {
		out[i] = prefix + strings.ReplaceAll(line, "\n", "\n"+prefix)
	}
	return out
}

func (w *wiringBody) push() { w.scopes = append(w.scopes, map[string]*local{}) }

func (w *wiringBody) pop() { w.scopes = w.scopes[:len(w.scopes)-1] }

func (w *wiringBody) declare(name string, typ ir.Type) *local {
	l := &local{name: name, rust: rustlang.Ident(name), typ: typ, id: w.nextID, closures: w.closures}
	w.nextID++
	w.taken[l.rust] = true
	w.scopes[len(w.scopes)-1][name] = l
	return l
}

func (w *wiringBody) findLocal(name string) *local {
	for i := len(w.scopes) - 1; i >= 0; i-- {
		if l := w.scopes[i][name]; l != nil {
			return l
		}
	}
	return nil
}

func (w *wiringBody) lookupLocal(name string) *local {
	l := w.findLocal(name)
	if l == nil {
		w.internal("名前 %s が、見えていない", name)
	}
	return l
}

func (w *wiringBody) isRead(l *local) bool { return w.known == nil || w.known[l.id] > 0 }

func (w *wiringBody) use(id int) {
	w.reads++
	w.read[id] = w.reads
}

func (w *wiringBody) isReadAfter(l *local, mark int) bool {
	return w.known == nil || w.known[l.id] > mark
}

// temp は未使用の一時変数名 `v<n>` と返却用 release 関数を返す（RUST_REQ8）。
func (w *wiringBody) temp() (name string, release func()) {
	before := w.nextTemp
	for {
		name = fmt.Sprintf("v%d", w.nextTemp)
		w.nextTemp++
		if !w.taken[name] {
			break
		}
	}
	return name, func() { w.nextTemp = before }
}

func (w *wiringBody) block(stmts []ir.Statement) (lines []string, ends bool) {
	for _, st := range stmts {
		var out []string
		out, ends = w.statement(st)
		lines = append(lines, out...)
	}
	return lines, ends
}

func (w *wiringBody) nested(stmts []ir.Statement) []string {
	w.push()
	lines, _ := w.block(stmts)
	w.pop()
	return indent(lines, "    ")
}

// statement は状態読み出し・巻き上げ let・文本体を順に出力する（RUST_REQ8）。
func (w *wiringBody) statement(st ir.Statement) (lines []string, ends bool) {
	reads := w.readStates(st)
	var own []string
	lets := w.hoisting(func() { own, ends = w.statementLines(st) })
	return append(append(reads, lets...), own...), ends
}

func (w *wiringBody) hoisting(fn func()) []string {
	held := w.hoisted
	w.hoisted = nil
	fn()
	lines := w.hoisted
	w.hoisted = held
	return lines
}
