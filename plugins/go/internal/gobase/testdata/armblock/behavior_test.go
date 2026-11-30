// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: match のアームのブロック
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「アームの本体」、main/docs/check.md「値を返すアーム」）と、
// disjoint のアームの中の try。plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"slices"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op。notes が、note に渡された値。sendErr が、send の返す失敗。
type leaves struct {
	notes   []string
	sendErr error
}

func (l *leaves) ZoneOf(_ context.Context, o app.Order) (string, error) {
	if o.Zone == nil {
		return "", nil
	}
	return *o.Zone, nil
}
func (l *leaves) FeeFor(_ context.Context, zone string) (int64, error)    { return int64(len(zone)), nil }
func (l *leaves) Surcharge(_ context.Context, zone string) (int64, error) { return 100 + int64(len(zone)), nil }
func (l *leaves) Note(_ context.Context, text string) error {
	l.notes = append(l.notes, text)
	return nil
}
func (l *leaves) Send(context.Context, app.Order) error { return l.sendErr }

// distance は、識別子で、遠さを決める述語（near / far / それ以外は unknown）。
type distance struct{}

func (distance) Near(_ context.Context, o app.Order) (bool, error) { return o.Id == "near", nil }
func (distance) Far(_ context.Context, o app.Order) (bool, error)  { return o.Id == "far", nil }
func (distance) Unknown(_ context.Context, o app.Order) (bool, error) {
	return o.Id != "near" && o.Id != "far", nil
}

// shipping は、届け先の地域があれば、届ける。
type shipping struct{}

func (shipping) Pickup(_ context.Context, o app.Order) (bool, error)   { return o.Zone == nil, nil }
func (shipping) Delivery(_ context.Context, o app.Order) (bool, error) { return o.Zone != nil, nil }

func newOps() (app.Ops, *leaves) {
	l := &leaves{}
	return app.New(l, distance{}, shipping{}), l
}

func zone(s string) *string { return &s }

// return match のブロック: 文を行った後、return の式が、op の値になる。最後が throw のブロックは、その例外を返す
func TestReturnBlock(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	if got, err := ops.Fee(ctx, app.Order{Id: "near"}); err != nil || got != 0 {
		t.Errorf("Fee(near) = %d, %v", got, err)
	}
	if got, err := ops.Fee(ctx, app.Order{Id: "far", Zone: zone("north")}); err != nil || got != 5 {
		t.Errorf("Fee(far) = %d, %v", got, err)
	}
	if _, err := ops.Fee(ctx, app.Order{Id: "x"}); !errors.As(err, new(app.Missing)) {
		t.Errorf("Fee(unknown) の失敗 = %v、Missing を待つ", err)
	}
	if want := []string{"north", "x"}; !slices.Equal(l.notes, want) {
		t.Errorf("notes = %v, want %v", l.notes, want)
	}
}

// val x = match のブロック: return の式が、x に入る。none のアームでは、値がない
func TestValBlock(t *testing.T) {
	ctx := context.Background()
	ops, _ := newOps()
	if got, err := ops.Label(ctx, app.Order{Id: "a"}); err != nil || got != nil {
		t.Errorf("Label(pickup) = %v, %v", got, err)
	}
	if got, err := ops.Label(ctx, app.Order{Id: "a", Zone: zone("east")}); err != nil || got == nil || *got != "east" {
		t.Errorf("Label(delivery) = %v, %v", got, err)
	}
}

// 文の match のブロック: どのアームも、外の val に入れ、match の後で読む
func TestStatementBlock(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	if got, err := ops.Total(ctx, app.Order{Id: "a"}); err != nil || got != 5 {
		t.Errorf("Total(pickup) = %d, %v", got, err)
	}
	if got, err := ops.Total(ctx, app.Order{Id: "a", Zone: zone("west")}); err != nil || got != 104 {
		t.Errorf("Total(delivery) = %d, %v", got, err)
	}
	if want := []string{"west"}; !slices.Equal(l.notes, want) {
		t.Errorf("notes = %v, want %v", l.notes, want)
	}
}

// ブロックの中の、値を返す match: 内側のアームの値が、外のアームの値になる
func TestNestedBlock(t *testing.T) {
	ctx := context.Background()
	ops, _ := newOps()
	for _, tc := range []struct {
		order app.Order
		want  int64
	}{
		{app.Order{Id: "near"}, 0},
		{app.Order{Id: "near", Zone: zone("ab")}, 2},
		{app.Order{Id: "far", Zone: zone("ab")}, 102},
	} {
		if got, err := ops.Nested(ctx, tc.order); err != nil || got != tc.want {
			t.Errorf("Nested(%+v) = %d, %v, want %d", tc.order, got, err, tc.want)
		}
	}
}

// disjoint のアームの中の try: 受けた例外は、そのアームの外へ出ていかない
func TestTryInDisjoint(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	l.sendErr = app.Failed{}
	if err := ops.Notify(ctx, app.Order{Id: "a"}); err != nil {
		t.Errorf("Notify = %v、受けて、成功で終わるのを待つ", err)
	}
	if want := []string{"a", "failed"}; !slices.Equal(l.notes, want) {
		t.Errorf("notes = %v, want %v", l.notes, want)
	}
}
