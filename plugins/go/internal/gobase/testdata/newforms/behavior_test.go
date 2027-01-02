// 生成したコードの振る舞いのテスト（CONTRIBUTING.md「単体テスト」の `plugins/go`）: 形と本体を持つ例外の作る関数（?? の既定、列挙の
// アームの値、ambient、並びのリテラル）、受けた例外の値と、受ける側の型が union の match、値を捨てる呼び出しの文、並びのリテラルの引数
// （plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」、Requirement.GO_REQ8 の「値」）。
// plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"reflect"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op の実装。send は、sendErr を返す。keep と count に届いた値を覚える。
type leaves struct {
	sendErr error
	kept    [][]string
	counted []int64
}

func (l *leaves) Send(context.Context, *string) (int64, error) { return 1, l.sendErr }
func (l *leaves) Keep(_ context.Context, _ app.Pet, notes []string) error {
	l.kept = append(l.kept, notes)
	return nil
}
func (l *leaves) FindDog(context.Context) (app.Dog, error) { return app.Dog{Name: "found"}, nil }
func (l *leaves) Count(_ context.Context, n int64) error {
	l.counted = append(l.counted, n)
	return nil
}

// ambient は、ambient の値の実装。err があれば、値を読むと、それを返す。
type ambient struct{ err error }

func (a ambient) AppBounds(context.Context) (app.Limits, error) { return app.Limits{Max: 3}, a.err }
func (a ambient) AppFallback(context.Context) (string, error)   { return "fallback", a.err }

func ptr[T any](v T) *T { return &v }

// 作る関数: 引数を省けば、ambient の既定の文言。列挙のアームの値と、並びのリテラル
func TestConstructors(t *testing.T) {
	if got, want := app.NewBroken("fallback", nil), (app.Broken{Level: app.LevelHigh{}, Note: "fallback", Tags: []string{"broken"}}); !reflect.DeepEqual(got, want) {
		t.Errorf("NewBroken(fallback, nil) = %#v, want %#v", got, want)
	}
	if got := app.NewBroken("fallback", ptr("x")); got.Note != "x" {
		t.Errorf("NewBroken(x).Note = %q", got.Note)
	}
	if got, want := app.NewGone("fallback"), (app.Gone{Level: app.LevelLow{}, Note: "fallback", Tags: []string{}}); !reflect.DeepEqual(got, want) {
		t.Errorf("NewGone(fallback) = %#v, want %#v", got, want)
	}
}

// 並びのリテラルの引数と for の並び、?? の既定、model の ambient のフィールド、値を捨てる呼び出し
func TestLists(t *testing.T) {
	l := &leaves{}
	if err := app.New(l, ambient{}).Lists(context.Background(), "a", nil); err != nil {
		t.Fatal(err)
	}
	want := [][]string{{}, {"a", "fallback"}, {"a"}, {"c"}}
	if !reflect.DeepEqual(l.kept, want) {
		t.Errorf("kept = %#v, want %#v", l.kept, want)
	}
	if !reflect.DeepEqual(l.counted, []int64{3}) {
		t.Errorf("counted = %v", l.counted)
	}
}

// ambient の値を読む失敗は、配線の失敗として返る
func TestAmbientFailure(t *testing.T) {
	failed := errors.New("failed")
	if err := app.New(&leaves{}, ambient{err: failed}).Lists(context.Background(), "a", nil); !errors.Is(err, failed) {
		t.Errorf("Lists の err = %v", err)
	}
	if _, err := app.New(&leaves{}, ambient{err: failed}).Fail(context.Background(), nil); !errors.Is(err, failed) {
		t.Errorf("Fail の err = %v", err)
	}
}

// 受けた例外の値を読み、union の位置に入れる。分類で受けない失敗は、そのまま返る
func TestCaught(t *testing.T) {
	ops := app.New(&leaves{sendErr: app.NewBroken("fallback", ptr("late"))}, ambient{})
	got, err := ops.Caught(context.Background(), nil)
	if err != nil || !reflect.DeepEqual(got, app.Pet(app.PetNote{Value: "late"})) {
		t.Errorf("Caught = %#v, %v", got, err)
	}
	got, err = app.New(&leaves{}, ambient{}).Caught(context.Background(), nil)
	if err != nil || !reflect.DeepEqual(got, app.Pet(app.Dog{Name: "found"})) {
		t.Errorf("Caught（失敗なし）= %#v, %v", got, err)
	}
	other := errors.New("other")
	if _, err := app.New(&leaves{sendErr: other}, ambient{}).Caught(context.Background(), nil); !errors.Is(err, other) {
		t.Errorf("Caught（仕様の例外でない失敗）の err = %v", err)
	}
}

// 受ける側の型が union の return match と、形と本体を持つ例外を投げる配線
func TestPickAndFail(t *testing.T) {
	ops := app.New(&leaves{}, ambient{})
	if got, _ := ops.Pick(context.Background(), &app.Dog{}); !reflect.DeepEqual(got, app.Pet(app.PetNote{Value: "has"})) {
		t.Errorf("Pick(dog) = %#v", got)
	}
	if got, _ := ops.Pick(context.Background(), nil); !reflect.DeepEqual(got, app.Pet(app.Dog{Name: "found"})) {
		t.Errorf("Pick(nil) = %#v", got)
	}
	var gone app.Gone
	if _, err := ops.Fail(context.Background(), nil); !errors.As(err, &gone) || gone.Note != "fallback" {
		t.Errorf("Fail(nil) の err = %v", err)
	}
	var broken app.Broken
	if _, err := ops.Fail(context.Background(), ptr("n")); !errors.As(err, &broken) || broken.Note != "n" {
		t.Errorf("Fail(n) の err = %v", err)
	}
}
