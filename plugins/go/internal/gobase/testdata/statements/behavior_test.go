// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 配線の文がすること
// （plugins/language/spec/language.hozo の約束 language.contracts.Base.Statements、Base.Order、Base.Disjoint）。plugins/go の
// TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"slices"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op。log が、呼ばれた順の記録。load は、呼ばれた回数を Count に持つ Item を返し、make は、Count が -1 の
// Item を返す。find は、known にある識別子だけを返す。asItems は、items を返す（入れなければ、nil の空の並び）。
// ここで使わない葉は、埋め込んだ（nil の）app.Leaves のまま。
type leaves struct {
	app.Leaves
	log   []string
	loads int64
	known []app.Id
	items []app.Item
}

func (l *leaves) Load(_ context.Context, id app.Id) (app.Item, error) {
	l.log = append(l.log, "load "+string(id))
	l.loads++
	return app.Item{Id: id, Count: l.loads}, nil
}
func (l *leaves) Make(_ context.Context, id app.Id) (app.Item, error) {
	l.log = append(l.log, "make "+string(id))
	return app.Item{Id: id, Count: -1}, nil
}
func (l *leaves) Save(_ context.Context, item app.Item) error {
	l.log = append(l.log, "save "+string(item.Id))
	return nil
}
func (l *leaves) Note(_ context.Context, item app.Item) error {
	l.log = append(l.log, "note "+string(item.Id))
	return nil
}
func (l *leaves) Touch(context.Context) error {
	l.log = append(l.log, "touch")
	return nil
}
func (l *leaves) Keep(_ context.Context, items []*app.Item, ids []app.Id) error {
	l.log = append(l.log, "keep")
	return nil
}
func (l *leaves) Find(_ context.Context, id app.Id, _ *int64, _ *string) (*app.Item, error) {
	l.log = append(l.log, "find "+string(id))
	if slices.Contains(l.known, id) {
		return &app.Item{Id: id, Count: 100}, nil
	}
	return nil, nil
}

func (l *leaves) AsItems(context.Context) ([]app.Item, error) {
	return l.items, nil
}

func newOps() (app.Ops, *leaves) {
	l := &leaves{}
	return app.New(l, nil), l
}

// 約束 language.contracts.Base.Statements: val x = 式; は、式を、その文で、一度だけ評価する。どこからも読まれない val の式も、
// 評価する。後ろの文が読むのは、入れた値。return の式の値が、op の値
func TestValEvaluatesItsExpressionOnce(t *testing.T) {
	o, l := newOps()
	got, err := o.Consts(context.Background(), "a")
	if err != nil || got != (app.Item{Id: "a", Count: -1}) {
		t.Errorf("Consts = %+v, %v（期待は、make の値）", got, err)
	}
	// 二つ目の load は、読まれない val unused の式
	if want := []string{"load a", "make a", "load a", "note a", "save a"}; !slices.Equal(l.log, want) {
		t.Errorf("呼ばれた順 = %v, want %v", l.log, want)
	}
}

// 約束 language.contracts.Base.Statements: 空で宣言した val に、値を入れる文は、式を一度評価して、入れる
func TestEmptyValIsFilledByAnAssignment(t *testing.T) {
	o, l := newOps()
	got, err := o.Fill(context.Background(), "a")
	if err != nil || got == nil || *got != (app.Item{Id: "a", Count: -1}) {
		t.Errorf("Fill = %+v, %v（期待は、make の値）", got, err)
	}
	if want := []string{"load a", "make a"}; !slices.Equal(l.log, want) {
		t.Errorf("呼ばれた順 = %v, want %v", l.log, want)
	}
}

// 約束 language.contracts.Base.Statements: 「返らない」呼び出しは、前の文を動かした後に、その op の例外で失敗する
func TestNeverCallFailsAfterTheStatementsBefore(t *testing.T) {
	o, l := newOps()
	_, err := o.Stop(context.Background(), "a")
	if !errors.As(err, new(app.Gone)) {
		t.Errorf("Stop の失敗 = %v（期待は app.Gone）", err)
	}
	if want := []string{"make a", "note a"}; !slices.Equal(l.log, want) {
		t.Errorf("呼ばれた順 = %v, want %v", l.log, want)
	}
}

// 約束 language.contracts.Base.Order: 文は、書いた順。for は、並びの順に、一回ずつ。集めた値は、回の順。空の並びなら、
// ブロックは、一回も動かず、集めた val は、空の並び
func TestForRunsInOrderAndCollects(t *testing.T) {
	o, l := newOps()
	got, err := o.Each(context.Background(), []app.Id{"b", "a"})
	if want := []app.Item{{Id: "b", Count: 1}, {Id: "a", Count: 2}}; err != nil || !slices.Equal(got, want) {
		t.Errorf("Each = %+v, %v, want %+v", got, err, want)
	}
	if want := []string{"load b", "make b", "load a", "make a", "touch", "touch", "keep"}; !slices.Equal(l.log, want) {
		t.Errorf("呼ばれた順 = %v, want %v", l.log, want)
	}
	o, l = newOps()
	if got, err := o.Each(context.Background(), nil); err != nil || len(got) != 0 {
		t.Errorf("Each(空) = %+v, %v", got, err)
	}
	if want := []string{"keep"}; !slices.Equal(l.log, want) {
		t.Errorf("呼ばれた順 = %v, want %v", l.log, want)
	}
}

// 約束 language.contracts.Base.Statements の「空の値は、省略可能な位置でも、空の値」: 一度も `collect` しなかった並びの `val` を、省略可能な並びの
// 位置に返すと、空の並び（Go では、長さ 0 の nil でないスライス）で、値がない（nil）ことにならない
func TestEmptyListStaysEmptyInOptional(t *testing.T) {
	o, _ := newOps()
	got, err := o.Gather(context.Background(), nil)
	if err != nil || got == nil || len(got) != 0 {
		t.Errorf("Gather(空) = %#v, %v（空の並びのはず）", got, err)
	}
	if got, err := o.Gather(context.Background(), []app.Id{"a"}); err != nil || !slices.Equal(got, []app.Id{"a"}) {
		t.Errorf("Gather = %#v, %v", got, err)
	}
}

// 約束 language.contracts.Base.Statements の「空の値は、省略可能な位置でも、空の値」の、型を書いた val の位置: 空の並びを、`T[]?` の
// val に置いても、空の並びで、「なし」にならない
func TestEmptyListStaysEmptyInOptionalVal(t *testing.T) {
	o, _ := newOps()
	got, err := o.Hold(context.Background(), nil)
	if err != nil || got == nil || len(got) != 0 {
		t.Errorf("Hold(空) = %#v, %v（空の並びのはず）", got, err)
	}
	if got, err := o.Hold(context.Background(), []app.Id{"a"}); err != nil || !slices.Equal(got, []app.Id{"a"}) {
		t.Errorf("Hold = %#v, %v", got, err)
	}
}

// 約束 language.contracts.Base.Statements の「空の値は、省略可能な位置でも、空の値」の、呼び出しの値を置く位置: 空の並び（Go では nil）を
// 返す op の値を、型を書いた val（holdCall）、値を入れる文（fillCall）、return（passCall）で、`T[]?` の位置に置いても、空の並びで、
// 「なし」にならない
func TestEmptyListStaysEmptyFromCall(t *testing.T) {
	for _, c := range []struct {
		name string
		op   func(app.Ops, context.Context) ([]app.Item, error)
	}{
		{"HoldCall", app.Ops.HoldCall},
		{"FillCall", app.Ops.FillCall},
		{"PassCall", app.Ops.PassCall},
	} {
		o, l := newOps()
		got, err := c.op(o, context.Background())
		if err != nil || got == nil || len(got) != 0 {
			t.Errorf("%s(空) = %#v, %v（空の並びのはず）", c.name, got, err)
		}
		l.items = []app.Item{{Id: "a"}}
		if got, err := c.op(o, context.Background()); err != nil || len(got) != 1 || got[0].Id != "a" {
			t.Errorf("%s = %#v, %v", c.name, got, err)
		}
	}
}

// 約束 language.contracts.Base.Disjoint、Base.Order: disjoint のアームは、どれも、一度ずつ動き、入れた val は、後ろの文が読める。
// disjoint for の中で集めた値も、回の順
func TestDisjointArmsAndCollectOrder(t *testing.T) {
	o, l := newOps()
	l.known = []app.Id{"d"}
	got, err := o.Apart(context.Background(), "a", "b", []app.Id{"c", "d", "e"})
	want := []app.Item{{Id: "c", Count: -1}, {Id: "d", Count: 100}, {Id: "e", Count: -1}}
	if err != nil || !slices.Equal(got, want) {
		t.Errorf("Apart = %+v, %v, want %+v", got, err, want)
	}
	for _, call := range []string{"load a", "make a", "find b", "make b"} {
		if n := count(l.log, call); n != 1 {
			t.Errorf("%s の回数 = %d（期待は、一度）。呼ばれた順 = %v", call, n, l.log)
		}
	}
	// disjoint の後ろの文は、三つのアームが入れた値を読む
	notes := slices.DeleteFunc(slices.Clone(l.log), func(s string) bool { return len(s) < 5 || s[:5] != "note " })
	if want := []string{"note a", "note b", "note a"}; !slices.Equal(notes, want) {
		t.Errorf("note = %v, want %v", notes, want)
	}
}

func count(log []string, call string) int {
	n := 0
	for _, s := range log {
		if s == call {
			n++
		}
	}
	return n
}
