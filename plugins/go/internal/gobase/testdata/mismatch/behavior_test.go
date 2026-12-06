// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 人の書いた述語が、宣言と食い違うケースを
// 返したときの、配線の止まり方（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「絞り込んだ値」の「述語が、宣言と食い違う
// ケースを返したとき」。plugins/language/spec/language.hozo の約束 language.contracts.Base.PredicateMismatch。決定 LANG_ADR145、
// GO_ADR91）。
//
//   - TestPredicateMismatchPanics…: 約束のうち、基底 go が、今、満たしている範囲（約束のテストの口が走らせる）。
//   - TestOpen493…、TestOpen491…: 約束を満たしていない所の、今の振る舞い（未決: #493、未決: #491）。約束を満たす形に直したら、
//     テストも直す。
//   - TestUnusedNarrowedSubjectDoesNotPanic: 絞り込んだ値を使わないアーム。
//
// plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"testing"

	"example.com/app/gen/app"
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
func (l *leaves) Total(_ context.Context, scores app.Scores) (int64, error) {
	l.called, l.scores = true, scores
	return int64(len(scores)), nil
}

// draft は、状態の単位 DraftState の実装。効果 clearDraft が動いたことを覚える
type draft struct{ cleared bool }

func (*draft) IsEmpty(context.Context) (bool, error) { return true, nil }
func (*draft) Get(context.Context) (*string, error)  { return nil, nil }
func (d *draft) ClearDraft(context.Context) error    { d.cleared = true; return nil }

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

// newOps は、今の画面が now で、ほかの状態に値がなく、どの述語も食い違う Ops。
func newOps(l *leaves, d *draft, now app.Page) app.Ops {
	return app.New(l, d, page{now}, emptyNext{}, emptyScores{}, emptyLines{}, stateLiar{}, stateLiar{}, stateLiar{}, stateLiar{}, liar{}, liar{})
}

// caught は、f を呼んで、panic の値を返す（panic しなければ nil）。
func caught(f func()) (recovered any) {
	defer func() { recovered = recover() }()
	f()
	return nil
}

// mustBeRuntimePanic は、recovered が、Go の実行時の誤り（基底が panic を呼んだのではない）であることを確かめる。
func mustBeRuntimePanic(t *testing.T, recovered any) {
	t.Helper()
	if recovered == nil {
		t.Fatal("panic しなかった")
	}
	if _, ok := recovered.(interface{ RuntimeError() }); !ok {
		t.Errorf("panic の値 = %#v（Go の実行時の誤りでない）", recovered)
	}
}

// 省略可能を外す絞り込み（string? を Email に）に、値のない対象: 省略可能を外す式 *text が、panic する。error では返らず、
// 絞り込んだ値を受ける葉は、呼ばれない
func TestPredicateMismatchPanicsOnAbsentValue(t *testing.T) {
	l := &leaves{}
	mustBeRuntimePanic(t, caught(func() { _, _ = newOps(l, &draft{}, nil).SendDraft(context.Background(), nil) }))
	if l.called {
		t.Error("当たらない値のまま、葉を呼んだ")
	}
}

// union を、アームの型に絞り込む（状態 page を Title に）のに、値が、別のアーム: アームを取り出す式 page.(Title) が、panic する。
// 値のない union（nil のインターフェース）も、同じ式が panic する
func TestPredicateMismatchPanicsOnAnotherArm(t *testing.T) {
	for name, now := range map[string]app.Page{"anotherArm": app.Problem{Reason: "broken"}, "nil": nil} {
		t.Run(name, func(t *testing.T) {
			l := &leaves{}
			mustBeRuntimePanic(t, caught(func() { _, _ = newOps(l, &draft{}, now).Show(context.Background()) }))
			if l.called {
				t.Error("当たらない値のまま、葉を呼んだ")
			}
		})
	}
}

// 絞り込んだ対象を使わないアームは、絞り込んだ値の式を置かないので、述語が食い違っても、panic しない（約束も、止まることを
// 求めない）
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

// 未決: #491。約束は、アームの頭で止まり、アームの本体の効果が、一つも動かないことを求める。基底 go は、今は、絞り込んだ値を
// 初めて使う式で panic するので、その前の文の効果（clearDraft）は、動いている
func TestOpen491EffectsBeforeTheNarrowedValueRun(t *testing.T) {
	l, d := &leaves{}, &draft{}
	mustBeRuntimePanic(t, caught(func() { _, _ = newOps(l, d, nil).ClearAndSend(context.Background(), nil) }))
	if !d.cleared {
		t.Error("panic の前の効果 clearDraft が、動いていない（アームの頭で止まるようになったなら、このテストを、約束のテストに直す）")
	}
	if l.called {
		t.Error("当たらない値のまま、葉を呼んだ")
	}
}

// 未決: #493。約束は、値のない対象で、止まることを求める。基底 go は、今は、省略可能を外しても Go の型が変わらない位置
// （並び、インデックスの model、union）で、止まらない: 値のない nil が、絞り込んだ型の値として、葉に渡る
func TestOpen493NilPassesWhereTheGoTypeHoldsNil(t *testing.T) {
	ctx := context.Background()
	const stillPasses = "（止まるようになったなら、このテストを、約束のテストに直す）"
	// call は、f が、panic も error もなく、葉を呼ぶことを確かめる
	call := func(t *testing.T, l *leaves, f func() error) {
		t.Helper()
		var err error
		if r := caught(func() { err = f() }); r != nil {
			t.Fatalf("panic した: %v%s", r, stillPasses)
		}
		if err != nil || !l.called {
			t.Fatalf("失敗 = %v、葉を呼んだ = %v%s", err, l.called, stillPasses)
		}
	}
	t.Run("listOfScalar", func(t *testing.T) {
		l := &leaves{addrs: []app.Email{"x"}}
		call(t, l, func() error { _, err := newOps(l, &draft{}, nil).SendMails(ctx, nil); return err })
		if l.addrs != nil {
			t.Errorf("葉が受けた値 = %#v%s", l.addrs, stillPasses)
		}
	})
	t.Run("list", func(t *testing.T) {
		l := &leaves{lines: []string{"x"}}
		call(t, l, func() error { _, err := newOps(l, &draft{}, nil).CountLines(ctx); return err })
		if l.lines != nil {
			t.Errorf("葉が受けた値 = %#v%s", l.lines, stillPasses)
		}
	})
	t.Run("indexModel", func(t *testing.T) {
		l := &leaves{scores: app.Scores{"x": 1}}
		call(t, l, func() error { _, err := newOps(l, &draft{}, nil).TotalScores(ctx); return err })
		if l.scores != nil {
			t.Errorf("葉が受けた値 = %#v%s", l.scores, stillPasses)
		}
	})
	t.Run("union", func(t *testing.T) {
		l := &leaves{page: app.Title{}}
		call(t, l, func() error { _, err := newOps(l, &draft{}, nil).ShowNext(ctx); return err })
		if l.page != nil {
			t.Errorf("葉が受けた値 = %#v%s", l.page, stillPasses)
		}
	})
}
