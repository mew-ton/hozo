package sema

import (
	"slices"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestMatchTypeDropsNarrowingForLiterals は、絞り込んだ型のアームと、リテラルかレコードリテラルのアームが並ぶ match の型
// （plugins/language/spec/types.hozo「match の型」の 6。決定 LANG_ADR478）: 絞り込みを捨てた型。none のアームがあれば、その optional。
// 型の決まった本体だけの match は、絞り込んだ型のまま。match の値を受けた val の、IR の型で見る。
func TestMatchTypeDropsNarrowingForLiterals(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model M { id: string; }
  classify C of M { A; B; }
  classify Greeting of string { Custom; Standard; }
  fn useString(s: string): void;
  fn useOpt(s: string?): void;
  fn useM(x: M): void;
  fn useA(x: M on C.A): void;
  fn wire(text: string, x: M, a: M on C.A): void {
    val r1 = match (text by Greeting) { Standard => "hello"; Custom => text; };
    val r2 = match (text by Greeting) { Standard => none; Custom => text; };
    val r3 = match (text by Greeting) { Standard => "hello"; Custom => none; };
    val r4 = match (x by C) { A => x; B => { id: "new" }; };
    val r5 = match (x by C) { A => x; B => a; };
    useString(r1);
    useOpt(r2);
    useOpt(r3);
    useM(r4);
    useA(r5);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	str := ir.Type(ir.CoreType{Name: ir.CoreString})
	want := []ir.Type{
		str,
		// none のアームだけなら、リテラルの本体がないので、絞り込んだ型の optional のまま
		ir.Optional(ir.Case("a.Greeting", []string{"Custom"}, str)),
		ir.Optional(str),
		ir.Ref("a.M"),
		ir.Case("a.C", []string{"A"}, ir.Ref("a.M")),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestMatchTypeDropsNarrowingOfOptionalWithNone は、none のアームがある match の、そろえる型が、絞り込んだ省略可能な型
// （U? on C.K）のときの、match の型（plugins/language/spec/types.hozo「match の型」の 7。決定 LANG_ADR478）: 絞り込みを捨てた U?。
// none のアームがなければ、絞り込んだ型のまま。省略可能でない型の絞り込みは、none のアームがあっても、捨てない。
// match の値を受けた val の、IR の型で見る。
func TestMatchTypeDropsNarrowingOfOptionalWithNone(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model Link { id: string; }
  classify Chain of Link? { Linked; Loose; }
  classify Size of Link { Big; Small; }
  fn useOpt(l: Link?): void;
  fn useLinked(l: Link? on Chain.Linked): void;
  fn wire(link: Link?, other: Link? on Chain.Linked, x: Link): void {
    val r1 = match (link by Chain) { Linked => link; Loose => none; };
    val r2 = match (link by Chain) { Linked => link; Loose => other; };
    val r3 = match (x by Size) { Big => x; Small => none; };
    val r4 = match (x by Size) { Big => other; Small => none; };
    useOpt(r1);
    useLinked(r2);
    useOpt(r3);
    useOpt(r4);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	link := ir.Ref("a.Link")
	want := []ir.Type{
		ir.Optional(link),
		ir.Case("a.Chain", []string{"Linked"}, ir.Optional(link)),
		ir.Optional(ir.Case("a.Size", []string{"Big"}, link)),
		ir.Optional(link),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestListElemTypeDropsNarrowingOfOptionalWithNone は、none の要素がある、当てはめる先のない並びのリテラルの、要素の型
// （plugins/language/spec/types.hozo「並びのリテラル」の 2 と「match の型」の 7。決定 LANG_ADR478）: そろえる型が、絞り込んだ省略可能な型
// （U? on C.K）なら、絞り込みを捨てた U?。none の要素がなければ、絞り込んだ型のまま。省略可能でない型の絞り込みは、捨てない。
// 並びを受けた val の、IR の型で見る。
func TestListElemTypeDropsNarrowingOfOptionalWithNone(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model Link { id: string; }
  classify Chain of Link? { Linked; Loose; }
  classify Size of Link { Big; Small; }
  fn keepAll(links: Link?[]): void;
  fn wire(x: Link? on Chain.Linked, big: Link on Size.Big): void {
    val xs = [x, none];
    val ys = [x, x];
    val zs = [big, none];
    keepAll(xs);
    keepAll(ys);
    keepAll(zs);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	link := ir.Ref("a.Link")
	want := []ir.Type{
		ir.Array(ir.Optional(link)),
		ir.Array(ir.Case("a.Chain", []string{"Linked"}, ir.Optional(link))),
		ir.Array(ir.Optional(ir.Case("a.Size", []string{"Big"}, link))),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestMatchTypeDropsNarrowingOfListElements は、絞り込んだ型の値を並べたアームと、型の決まらない並びのリテラルのアームが並ぶ
// match の型（plugins/language/spec/types.hozo「match の型」の 6。決定 LANG_ADR478）: 要素の絞り込みを捨てた並び。どの本体も渡せる match と、
// match の外の並びのリテラルは、絞り込んだ型の並びのまま。match の値を受けた val の、IR の型で見る。
func TestMatchTypeDropsNarrowingOfListElements(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  scalar Email extends string;
  model M { id: string; }
  classify Addr of Email? { Valid; Invalid; }
  classify C of M { A; B; }
  fn useMany(es: Email?[]): void;
  fn useMs(ms: M[]): void;
  fn wire(addr: Email?, m: M, a: M on C.A): void {
    val r1 = match (addr by Addr) { Valid => { return [addr, addr]; }; Invalid => { return [none]; }; };
    val r2 = match (m by C) { A => { return [m]; }; B => { return [{ id: "new" }]; }; };
    val r3 = match (m by C) { A => { return [m]; }; B => { return []; }; };
    val r4 = [a, a];
    useMany(r1);
    useMs(r2);
    useMs(r3);
    useMs(r4);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	m := ir.Ref("a.M")
	narrowed := ir.Array(ir.Case("a.C", []string{"A"}, m))
	want := []ir.Type{
		ir.Array(ir.Optional(ir.Ref("a.Email"))),
		ir.Array(m),
		narrowed,
		narrowed,
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestListElemTypeDropsNarrowingForLiterals は、絞り込んだ型の値と、リテラルを並べた、当てはめる先のない並びのリテラルの、要素の型
// （plugins/language/spec/types.hozo「並びのリテラル」の 2 と「match の型」の 6。決定 LANG_ADR478）: 絞り込みを捨てた型。none の要素があれば、
// その optional。リテラルの要素がなければ、絞り込んだ型のまま。並びを受けた val の、IR の型で見る。
func TestListElemTypeDropsNarrowingForLiterals(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  classify Greeting of string { Custom; Standard; }
  fn show(lines: string[]): void;
  fn showOpt(lines: string?[]): void;
  fn wire(text: string on Greeting.Custom): void {
    val r1 = [text, "hello"];
    val r2 = ["hello", text, none];
    val r3 = [text, text];
    val r4 = [text, none];
    show(r1);
    showOpt(r2);
    show(r3);
    showOpt(r4);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	str := ir.Type(ir.CoreType{Name: ir.CoreString})
	custom := ir.Case("a.Greeting", []string{"Custom"}, str)
	want := []ir.Type{
		ir.Array(str),
		ir.Array(ir.Optional(str)),
		ir.Array(custom),
		ir.Array(ir.Optional(custom)),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestMatchTypeDropsNarrowingOfListElementsToAlign は、要素の絞り込みだけが違う並びのアームが並ぶ match の型と、当てはめる先の
// ない並びのリテラルの要素の型（plugins/language/spec/types.hozo「match の型」の 5.1 と「並びのリテラル」の 2。決定 LANG_ADR478）: 要素の絞り込みを
// 捨てた並び。絞り込みを捨てなくてもそろう並びは、絞り込んだ型の並びのまま。val の、IR の型で見る。
func TestMatchTypeDropsNarrowingOfListElementsToAlign(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  classify Greeting of string { Custom; Standard; }
  fn show(lines: string[]): void;
  fn showNested(blocks: string[][]): void;
  fn wire(text: string, own: string on Greeting.Custom, fixed: string on Greeting.Standard): void {
    val r1 = match (text by Greeting) { Custom => { return [own]; }; Standard => { return [fixed]; }; };
    val r2 = match (text by Greeting) { Custom => { return [[own]]; }; Standard => { return [[fixed]]; }; };
    val r3 = match (text by Greeting) { Custom => { return [own]; }; Standard => { return [own, own]; }; };
    val r4 = [own, fixed];
    val r5 = [[own], [fixed]];
    show(r1);
    showNested(r2);
    show(r3);
    show(r4);
    showNested(r5);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	str := ir.Type(ir.CoreType{Name: ir.CoreString})
	want := []ir.Type{
		ir.Array(str),
		ir.Array(ir.Array(str)),
		ir.Array(ir.Case("a.Greeting", []string{"Custom"}, str)),
		ir.Array(str),
		ir.Array(ir.Array(str)),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestMatchTypeAlignsListsInAnyOrderAndWithNone は、要素の絞り込みを捨ててそろえる match の型（plugins/language/spec/types.hozo「match の型」の
// 5.1 と 7。決定 LANG_ADR478）が、アームの順と数によらないこと: 逆順、三つのアーム、none のアームとの組み合わせ（省略可能な並び）。
// match の値を受けた val の、IR の型で見る。
func TestMatchTypeAlignsListsInAnyOrderAndWithNone(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  classify Tone of string { Warm; Cool; Flat; }
  fn show(lines: string[]): void;
  fn showOpt(lines: string[]?): void;
  fn wire(text: string, warm: string on Tone.Warm, cool: string on Tone.Cool, flat: string on Tone.Flat): void {
    val r1 = match (text by Tone) { Warm => { return [warm]; }; Cool => { return [cool]; }; Flat => { return [flat]; }; };
    val r2 = match (text by Tone) { Flat => { return [flat]; }; Cool => { return [cool]; }; Warm => { return [warm]; }; };
    val r3 = match (text by Tone) { Warm => { return [warm]; }; Cool => { return [cool]; }; Flat => none; };
    val r4 = match (text by Tone) { Flat => none; Cool => { return [cool]; }; Warm => { return [warm]; }; };
    show(r1);
    show(r2);
    showOpt(r3);
    showOpt(r4);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	strs := ir.Array(ir.CoreType{Name: ir.CoreString})
	want := []ir.Type{strs, strs, ir.Optional(strs), ir.Optional(strs)}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}

// TestMatchTypeMessagesNameTheTypeAfterDropping は、絞り込みを捨てても渡せない本体の TYPE_REQ8 のメッセージが言う型
// （plugins/language/spec/types.hozo「match の型」の 6）:
//   - 型の決まった本体から決めた型（5.1）は、要素の絞り込みを捨てた並びに替わっている（決定 LANG_ADR478）
//   - 書いた型から決めた型（5.3）は、替わらない: 絞り込んだ型の並びのまま
//   - 型の決まった本体から、絞り込みを捨ててそろえた型（決定 LANG_ADR478）は、その後、none の並びのために、もう一度は、替わらない
func TestMatchTypeMessagesNameTheTypeAfterDropping(t *testing.T) {
	res, _ := analyzeProject(t, project{"a.hozo": `namespace a {
  scalar Email extends string;
  model M { id: string; }
  classify Addr of Email? { Valid; Invalid; }
  classify C of M { A; B; }
  classify Greeting of string { Custom; Standard; Plain; }
  fn wire(addr: Email?, m: M, text: string, own: string on Greeting.Custom, fixed: string on Greeting.Standard): void {
    val r1 = match (addr by Addr) { Valid => { return [addr, addr]; }; Invalid => { return [[none]]; }; };
    val r2: list<M on C.A> = match (m by C) { A => { return [{ id: "a" }]; }; B => { return [none]; }; };
    val r3 = match (text by Greeting) { Custom => { return [own]; }; Standard => { return [fixed]; }; Plain => { return [none]; }; };
  }
}
`}, false)
	var got []string
	for _, d := range res.Diags {
		if d.Code == "TYPE_REQ8" {
			got = append(got, d.Message)
		}
	}
	want := []string{
		"アームの値 並びのリテラル は、match の型 a.Email?[] に渡せない",
		"アームの値 並びのリテラル は、match の型 list<a.M on a.C.A> に渡せない",
		"アームの値 並びのリテラル は、match の型 list<a.M on a.C.A> に渡せない",
		"アームの値 並びのリテラル は、match の型 string[] に渡せない",
	}
	if !slices.Equal(got, want) {
		t.Errorf("TYPE_REQ8 のメッセージ =\n%s\n期待は\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
	}
}

// TestMatchIntoUnionTakesOptionalValues は、受ける側が省略可能な union のとき、アームの本体に、その省略可能な union の値を置けること
// （plugins/language/spec/types.hozo「match の型」の 8）。省略可能でない受ける側には、置けない。
func TestMatchIntoUnionTakesOptionalValues(t *testing.T) {
	const decls = `namespace a {
  model Dog { name: string; }
  model Cat { lives: int; }
  union Pet { D: Dog; C: Cat; }
  classify Kind of string { A; B; }
  fn find(id: string): Pet?;
  fn findDog(id: string): Dog?;
`
	res, fs := analyzeProject(t, project{"a.hozo": decls + `  fn mixed(id: string, dog: Dog): Pet? {
    val p: Pet? = match (id by Kind) { A => find(id); B => dog; };
    return match (id by Kind) { A => p; B => none; };
  }
}
`}, false)
	noErrors(t, res, fs)
	p := ir.Must[ir.Op](res.Program.Lookup("a.mixed")).Body.Statements[0].(ir.ValStmt)
	arms := p.Expr.(ir.MatchExpr).Match.Arms
	if arms[0].Arm != nil {
		t.Errorf("Pet? の値のアームに、入るアーム %+v がある", arms[0].Arm)
	}
	if arms[1].Arm == nil || arms[1].Arm.Arm != "D" {
		t.Errorf("Dog の値のアーム = %+v、期待は D", arms[1].Arm)
	}
	for name, op := range map[string]string{
		"受ける側が省略可能でない": "fn f(id: string, dog: Dog): Pet { return match (id by Kind) { A => find(id); B => dog; }; }",
		"省略可能なアームの型の値": "fn f(id: string, dog: Dog): Pet? { return match (id by Kind) { A => findDog(id); B => dog; }; }",
	} {
		t.Run(name, func(t *testing.T) {
			res, _ := analyzeProject(t, project{"a.hozo": decls + op + "\n}\n"}, false)
			if !slices.ContainsFunc(res.Diags, func(d diag.Diagnostic) bool { return d.Code == "TYPE_REQ3" }) {
				t.Errorf("TYPE_REQ3 がない: %+v", res.Diags)
			}
		})
	}
}
