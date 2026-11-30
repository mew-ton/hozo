// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 核の型 unknown（plugins/go/spec/go.hozo の
// Requirement.GO_REQ4 の、unknown の行と、Requirement.GO_REQ8 の「値」の「型をそろえる」の、unknown に入れる行）。
// どの型の値も、入れた側の Go の値のまま、葉に届くこと。整数のリテラルが int64 で届くこと。並びが、要素ごとに入ること。
// T? の値が、値があれば中の値で、なければ any の nil で届くこと（nil のポインタを包まない）。
// plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"reflect"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op の実装。届いた値を、届いた順に覚える。
type leaves struct {
	maybe  *string
	taken  []any
	lists  [][]any
	maybes []any
}

func (l *leaves) Text(context.Context) (string, error)   { return "text", nil }
func (l *leaves) Item(context.Context) (app.Item, error) { return app.Item{Name: "a"}, nil }
func (l *leaves) Maybe(context.Context) (*string, error) { return l.maybe, nil }
func (l *leaves) Raw(context.Context) (any, error)       { return map[string]any{"k": 1.0}, nil }
func (l *leaves) Items(context.Context) ([]app.Item, error) {
	return []app.Item{{Name: "a"}, {Name: "b"}}, nil
}
func (l *leaves) Take(_ context.Context, value any) error {
	l.taken = append(l.taken, value)
	return nil
}
func (l *leaves) TakeAll(_ context.Context, values []any) error {
	l.lists = append(l.lists, values)
	return nil
}
func (l *leaves) TakeMaybe(_ context.Context, value any) error {
	l.maybes = append(l.maybes, value)
	return nil
}

// どの型の値も、入れた側の Go の値のまま届く。整数のリテラルは int64
func TestPassValues(t *testing.T) {
	l := &leaves{}
	if err := app.New(l).PassValues(context.Background()); err != nil {
		t.Fatal(err)
	}
	want := []any{"text", app.Item{Name: "a"}, []app.Item{{Name: "a"}, {Name: "b"}}, "literal", int64(1), 1.5, true}
	if !reflect.DeepEqual(l.taken, want) {
		t.Errorf("take に届いた値 = %#v, want %#v", l.taken, want)
	}
}

// 並びは、要素ごとに入る。T? の値は、値があれば中の値、なければ any の nil
func TestPassShapes(t *testing.T) {
	text := "some"
	for _, c := range []struct {
		name  string
		maybe *string
		want  any
	}{{"値がある", &text, "some"}, {"値がない", nil, nil}} {
		t.Run(c.name, func(t *testing.T) {
			l := &leaves{maybe: c.maybe}
			if err := app.New(l).PassShapes(context.Background()); err != nil {
				t.Fatal(err)
			}
			if want := [][]any{{app.Item{Name: "a"}, app.Item{Name: "b"}}}; !reflect.DeepEqual(l.lists, want) {
				t.Errorf("takeAll に届いた値 = %#v, want %#v", l.lists, want)
			}
			if want := []any{c.want, nil, "text"}; !reflect.DeepEqual(l.maybes, want) {
				t.Errorf("takeMaybe に届いた値 = %#v, want %#v", l.maybes, want)
			}
			// 値がないときは、any の nil（nil のポインタを包んだ値ではない）
			if c.maybe == nil && l.maybes[0] != nil {
				t.Errorf("takeMaybe に届いた値 = %#v, want any の nil", l.maybes[0])
			}
		})
	}
}

// unknown の値は、そのまま渡る。レコードリテラルの unknown のフィールドにも、そのまま入る
func TestForwardAndWrap(t *testing.T) {
	ctx := context.Background()
	l := &leaves{}
	o := app.New(l)
	raw := map[string]any{"k": 1.0}
	if got, err := o.Forward(ctx); err != nil || !reflect.DeepEqual(got, any(raw)) || !reflect.DeepEqual(l.taken, []any{raw}) {
		t.Errorf("Forward() = %#v, %v。take に届いた値 = %#v", got, err, l.taken)
	}
	options := app.Options{"module": "example.com/app", "depth": 2.0}
	want := app.Envelope{Data: "text", Items: []any{app.Item{Name: "a"}, app.Item{Name: "b"}}, Options: options}
	if got, err := o.Wrap(ctx, options); err != nil || !reflect.DeepEqual(got, want) {
		t.Errorf("Wrap() = %#v, %v, want %#v", got, err, want)
	}
}
