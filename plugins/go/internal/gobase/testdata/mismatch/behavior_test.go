// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 人の書いた述語が、宣言と食い違うケースを
// 返したときの、配線の止まり方（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「絞り込んだ値」の「述語が、宣言と食い違う
// ケースを返したとき」。plugins/language/spec/language.hozo の約束 language.contracts.Base.PredicateMismatch。決定 LANG_ADR145、
// GO_ADR92）。
//
//   - TestPredicateMismatchPanics…: 約束どおり、値の形で判る食い違いが、アームの頭で、panic で止まること（約束のテストの口が
//     走らせる）。対象の Go の型（ポインタ、スライス、map、インターフェース）ごとに、一つずつ。
//   - TestUnusedNarrowedSubjectDoesNotPanic: 絞り込んだ値を使わないアーム。
//
// plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"testing"

	"example.com/app/gen/app"
	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// leaves は、葉の op の実装。呼ばれたことと、受け取った値を覚える
type leaves struct {
	called bool
	addrs  []app.Email
	page   app.Page
	lines  []string
	scores app.Scores
}

func (l *leaves) Send(_ context.Context, addr app.Email) (string, error) {
	l.called = true
	return "to " + string(addr), nil
}
func (l *leaves) SendAll(_ context.Context, addrs []app.Email) (int64, error) {
	l.called, l.addrs = true, addrs
	return int64(len(addrs)), nil
}
func (l *leaves) TitleOf(_ context.Context, ready app.Title) (string, error) {
	l.called = true
	return ready.Title, nil
}
func (l *leaves) Describe(_ context.Context, page app.Page) (string, error) {
	l.called, l.page = true, page
	return "page", nil
}
func (l *leaves) Count(_ context.Context, lines []string) (int64, error) {
	l.called, l.lines = true, lines
	return int64(len(lines)), nil
}
func (l *leaves) Note(_ context.Context, addr app.Email, _ *string) (string, error) {
	l.called = true
	return "note " + string(addr), nil
}
func (l *leaves) CountNoted(_ context.Context, lines []string, _ *string) (int64, error) {
	l.called, l.lines = true, lines
	return int64(len(lines)), nil
}
func (l *leaves) CountDescribed(_ context.Context, lines []string, _ app.Page) (int64, error) {
	l.called, l.lines = true, lines
	return int64(len(lines)), nil
}
func (l *leaves) Total(_ context.Context, scores app.Scores) (int64, error) {
	l.called, l.scores = true, scores
	return int64(len(scores)), nil
}

// draft は、状態の単位 DraftState の実装。効果 clearDraft が動いたことと、読まれた回数を覚える。fail なら、読むことが失敗する
type draft struct {
	cleared bool
	reads   int
	fail    bool
}

func (*draft) IsEmpty(context.Context) (bool, error) { return true, nil }
func (d *draft) Get(context.Context) (*string, error) {
	d.reads++
	if d.fail {
		return nil, errors.New("draft を読めない")
	}
	return nil, nil
}
func (d *draft) ClearDraft(context.Context) error { d.cleared = true; return nil }

// page は、状態の単位 PageState の実装（今の画面）
type page struct{ value app.Page }

func (p page) Get(context.Context) (app.Page, error) { return p.value, nil }

// emptyNext、emptyScores、emptyLines は、値のない、形が nullable の状態の単位（NextState、ScoresState、LinesState）の実装
type emptyNext struct{}

func (emptyNext) IsEmpty(context.Context) (bool, error) { return true, nil }
func (emptyNext) Get(context.Context) (app.Page, error) { return nil, nil }

type emptyScores struct{}

func (emptyScores) IsEmpty(context.Context) (bool, error)   { return true, nil }
func (emptyScores) Get(context.Context) (app.Scores, error) { return nil, nil }

type emptyLines struct{}

func (emptyLines) IsEmpty(context.Context) (bool, error) { return true, nil }
func (emptyLines) Get(context.Context) ([]string, error) { return nil, nil }

// liar は、どの分類の述語も、宣言と食い違う実装: 値によらず、対象を絞り込むケース（一つ目のケース）を返す
type liar struct{}

func (liar) Sendable(context.Context, *string) (bool, error)  { return true, nil }
func (liar) Blank(context.Context, *string) (bool, error)     { return false, nil }
func (liar) Listed(context.Context, []string) (bool, error)   { return true, nil }
func (liar) Unlisted(context.Context, []string) (bool, error) { return false, nil }
func (liar) HasTitle(context.Context, app.Page) (bool, error) { return true, nil }
func (liar) NoTitle(context.Context, app.Page) (bool, error)  { return false, nil }

// stateLiar は、状態の分類の述語の、宣言と食い違う実装: 状態の値によらず、対象を絞り込むケース（一つ目のケース）を返す
type stateLiar struct{}

func (stateLiar) Titled(context.Context) (bool, error)   { return true, nil }
func (stateLiar) Untitled(context.Context) (bool, error) { return false, nil }
func (stateLiar) Present(context.Context) (bool, error)  { return true, nil }
func (stateLiar) Absent(context.Context) (bool, error)   { return false, nil }
func (stateLiar) Scored(context.Context) (bool, error)   { return true, nil }
func (stateLiar) Unscored(context.Context) (bool, error) { return false, nil }
func (stateLiar) Lined(context.Context) (bool, error)    { return true, nil }
func (stateLiar) Unlined(context.Context) (bool, error)  { return false, nil }
func (stateLiar) Ready(context.Context) (bool, error)    { return true, nil }
func (stateLiar) Unready(context.Context) (bool, error)  { return false, nil }

// countedLines と countedNext は、読まれた回数を数える、状態の単位 LinesState と NextState の実装
type countedLines struct {
	value []string
	reads int
}

func (c *countedLines) IsEmpty(context.Context) (bool, error) { return c.value == nil, nil }
func (c *countedLines) Get(context.Context) ([]string, error) { c.reads++; return c.value, nil }

type countedNext struct {
	value app.Page
	reads int
}

func (c *countedNext) IsEmpty(context.Context) (bool, error) { return c.value == nil, nil }
func (c *countedNext) Get(context.Context) (app.Page, error) { c.reads++; return c.value, nil }

// newOps は、今の画面が now で、ほかの状態に値がなく、どの述語も食い違う Ops。
func newOps(l *leaves, d *draft, now app.Page) app.Ops {
	return app.New(l, d, page{now}, emptyNext{}, emptyScores{}, emptyLines{}, stateLiar{}, stateLiar{}, stateLiar{}, stateLiar{}, stateLiar{}, liar{}, liar{}, liar{})
}

// caught は、f を呼んで、panic の値を返す（panic しなければ nil）。
func caught(f func()) (recovered any) {
	defer func() { recovered = recover() }()
	f()
	return nil
}

// mustMismatch は、f が、分類 classify のケース kase の、述語の食い違い（*runtime.PredicateMismatchError）で panic し、葉も、効果も、
// 動いていないことを確かめる。
func mustMismatch(t *testing.T, l *leaves, d *draft, classify, kase string, f func()) {
	t.Helper()
	recovered := caught(f)
	if recovered == nil {
		t.Fatal("panic しなかった")
	}
	m, ok := recovered.(*runtime.PredicateMismatchError)
	if !ok {
		t.Fatalf("panic の値 = %#v（*runtime.PredicateMismatchError でない）", recovered)
	}
	if m.Classify != classify || m.Case != kase {
		t.Errorf("panic の値 = %+v。期待は %s の %s", *m, classify, kase)
	}
	if l.called {
		t.Error("当たらない値のまま、葉を呼んだ")
	}
	if d.cleared {
		t.Error("アームの頭で止まらず、アームの本体の効果 clearDraft が、動いた")
	}
}

// 省略可能を外す絞り込み（string? を Email に）に、値のない対象: アームの頭で、panic する。error では返らず、絞り込んだ値を
// 受ける葉は、呼ばれない
func TestPredicateMismatchPanicsOnAbsentValue(t *testing.T) {
	l, d := &leaves{}, &draft{}
	mustMismatch(t, l, d, "app.Draft", "Sendable", func() { _, _ = newOps(l, d, nil).SendDraft(context.Background(), nil) })
}

// アームの頭で止まる: 絞り込んだ値を使う式の前に書いた効果（clearDraft）は、動かない
func TestPredicateMismatchPanicsBeforeTheEffectsOfTheArm(t *testing.T) {
	l, d := &leaves{}, &draft{}
	mustMismatch(t, l, d, "app.Draft", "Sendable", func() { _, _ = newOps(l, d, nil).ClearAndSend(context.Background(), nil) })
}

// アームの本体だけが使う状態（draft）は、確かめより後ろで読む（決定 LANG_ADR156）: 食い違っていれば、その状態は、読まれない。
// 読むことが失敗する作りでも、止まるのは、食い違いの panic で、読みの error は、返らない。値の分類（対象は引数）と、状態の
// 分類（絞り込んだ状態 lines は、確かめの前に読む）
func TestPredicateMismatchPanicsBeforeReadingOtherStates(t *testing.T) {
	ctx := context.Background()
	for _, fail := range []bool{false, true} {
		l, d := &leaves{}, &draft{fail: fail}
		mustMismatch(t, l, d, "app.Draft", "Sendable", func() { _, _ = newOps(l, d, nil).NoteDraft(ctx, nil) })
		mustMismatch(t, l, d, "app.LinesKind", "Lined", func() { _, _ = newOps(l, d, nil).CountNotedLines(ctx) })
		if d.reads != 0 {
			t.Errorf("fail = %v: 食い違ったアームが、ほかの状態 draft を、%d 回読んだ", fail, d.reads)
		}
	}
}

// 絞り込んだ状態が二つのアーム（分類 Both は、lines と next を絞り込む）は、状態ごとに、読んで、確かめる（決定 LANG_ADR156）:
// 一つ目（lines）が食い違っていれば、二つ目（next）は、読まれない。一つ目が当たり、二つ目が食い違っていれば、二つ目を
// 読んでから、止まる
func TestPredicateMismatchPanicsStateByState(t *testing.T) {
	run := func(lines []string) (l *leaves, d *draft, cl *countedLines, cn *countedNext, ops app.Ops) {
		l, d, cl, cn = &leaves{}, &draft{}, &countedLines{value: lines}, &countedNext{}
		ops = app.New(l, d, page{}, cn, emptyScores{}, cl, stateLiar{}, stateLiar{}, stateLiar{}, stateLiar{}, stateLiar{}, liar{}, liar{}, liar{})
		return
	}
	l, d, cl, cn, ops := run(nil)
	mustMismatch(t, l, d, "app.Both", "Ready", func() { _, _ = ops.CountBoth(context.Background()) })
	if cl.reads != 1 || cn.reads != 0 {
		t.Errorf("lines がない: lines を %d 回、next を %d 回読んだ（期待は 1 回と 0 回）", cl.reads, cn.reads)
	}
	l, d, cl, cn, ops = run([]string{"a"})
	mustMismatch(t, l, d, "app.Both", "Ready", func() { _, _ = ops.CountBoth(context.Background()) })
	if cl.reads != 1 || cn.reads != 1 {
		t.Errorf("next がない: lines を %d 回、next を %d 回読んだ（期待は 1 回と 1 回）", cl.reads, cn.reads)
	}
}

// union を、アームの型に絞り込む（状態 page を Title に）のに、値が、別のアームか、値のない union（nil のインターフェース）
func TestPredicateMismatchPanicsOnAnotherArm(t *testing.T) {
	for name, now := range map[string]app.Page{"anotherArm": app.Problem{Reason: "broken"}, "nil": nil} {
		t.Run(name, func(t *testing.T) {
			l, d := &leaves{}, &draft{}
			mustMismatch(t, l, d, "app.PageKind", "Titled", func() { _, _ = newOps(l, d, now).Show(context.Background()) })
		})
	}
}

// 省略可能な union を、アームの型に絞り込む（Page? を Title に。決定 GO_ADR94）: 値が、そのアームなら、取り出した値を使う
// （値として使う位置と、フィールドを読むパスの先頭）。値がないか、別のアームなら、アームの頭で、panic する
func TestPredicateMismatchPanicsOnOptionalUnion(t *testing.T) {
	ctx := context.Background()
	o := newOps(&leaves{}, &draft{}, nil)
	if got, err := o.MaybeShow(ctx, app.Title{Title: "ready"}); err != nil || got != "ready" {
		t.Errorf("MaybeShow(Title) = %q, %v", got, err)
	}
	if got, err := o.MaybeTitle(ctx, app.Title{Title: "ready"}); err != nil || got != "ready" {
		t.Errorf("MaybeTitle(Title) = %q, %v", got, err)
	}
	for name, page := range map[string]app.Page{"anotherArm": app.Problem{Reason: "broken"}, "nil": nil} {
		t.Run(name, func(t *testing.T) {
			l, d := &leaves{}, &draft{}
			mustMismatch(t, l, d, "app.MaybeShown", "HasTitle", func() { _, _ = newOps(l, d, nil).MaybeShow(ctx, page) })
			mustMismatch(t, l, d, "app.MaybeShown", "HasTitle", func() { _, _ = newOps(l, d, nil).MaybeTitle(ctx, page) })
		})
	}
}

// 省略可能を外しても、Go の型が変わらない対象（並び、インデックスの model、union）に、値のない nil: ポインタの対象と同じに、
// アームの頭で、panic する
func TestPredicateMismatchPanicsWhereTheGoTypeHoldsNil(t *testing.T) {
	ctx := context.Background()
	t.Run("listOfScalar", func(t *testing.T) {
		l, d := &leaves{}, &draft{}
		mustMismatch(t, l, d, "app.Mails", "Listed", func() { _, _ = newOps(l, d, nil).SendMails(ctx, nil) })
	})
	t.Run("list", func(t *testing.T) {
		l, d := &leaves{}, &draft{}
		mustMismatch(t, l, d, "app.LinesKind", "Lined", func() { _, _ = newOps(l, d, nil).CountLines(ctx) })
	})
	t.Run("indexModel", func(t *testing.T) {
		l, d := &leaves{}, &draft{}
		mustMismatch(t, l, d, "app.ScoresKind", "Scored", func() { _, _ = newOps(l, d, nil).TotalScores(ctx) })
	})
	t.Run("union", func(t *testing.T) {
		l, d := &leaves{}, &draft{}
		mustMismatch(t, l, d, "app.NextKind", "Present", func() { _, _ = newOps(l, d, nil).ShowNext(ctx) })
	})
}

// 絞り込んだ対象を使わないアームは、確かめの文を置かないので、述語が食い違っても、panic しない（約束も、止まることを求めない）
func TestUnusedNarrowedSubjectDoesNotPanic(t *testing.T) {
	var got string
	var err error
	if r := caught(func() { got, err = newOps(&leaves{}, &draft{}, nil).NameDraft(context.Background(), nil) }); r != nil {
		t.Fatalf("panic した: %v", r)
	}
	if err != nil || got != "sendable" {
		t.Errorf("NameDraft(nil) = %q, %v", got, err)
	}
}
