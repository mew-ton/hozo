// 生成したコードの振る舞いのテスト（CONTRIBUTING.md「単体テスト」の `plugins/go`）: match のアームのブロック
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「アームの本体」、plugins/language/spec/check.hozo「値を返すアーム」）と、
// disjoint のアームの中の try。plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"slices"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op。notes が、note に渡された値。sendErr が、send の返す失敗。sends が、send の呼ばれた回数。noteErr が、note の返す失敗。
type leaves struct {
	notes   []string
	sendErr error
	sends   int
	noteErr error
}

func (l *leaves) ZoneOf(_ context.Context, o app.Order) (string, error) {
	if o.Zone == nil {
		return "", nil
	}
	return *o.Zone, nil
}
func (l *leaves) FeeFor(_ context.Context, zone string) (int64, error) { return int64(len(zone)), nil }
func (l *leaves) Surcharge(_ context.Context, zone string) (int64, error) {
	return 100 + int64(len(zone)), nil
}
func (l *leaves) Note(_ context.Context, text string) error {
	l.notes = append(l.notes, text)
	return l.noteErr
}
func (l *leaves) Send(context.Context, app.Order) error { l.sends++; return l.sendErr }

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

// 約束 language.contracts.Base.Disjoint: disjoint のアームは、どれも、一度ずつ動く。アームが失敗したら、disjoint の文は、その失敗で
// 失敗する（失敗は、包まれずに、そのまま返る）。直列に動かす基底（go）では、失敗したアームより後ろのアームは、動かない
func TestDisjointArms(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	if err := ops.Notify(ctx, app.Order{Id: "a"}); err != nil {
		t.Errorf("Notify = %v、成功を待つ", err)
	}
	if want := []string{"a"}; !slices.Equal(l.notes, want) || l.sends != 1 {
		t.Errorf("notes = %v、send の回数 = %d（期待は、どのアームも一度ずつ: %v と 1）", l.notes, l.sends, want)
	}
	ops, l = newOps()
	l.noteErr = errors.New("書けない")
	if err := ops.Notify(ctx, app.Order{Id: "a"}); err != l.noteErr {
		t.Errorf("Notify = %v（期待は、アームの失敗、そのもの）", err)
	}
	if l.sends != 0 {
		t.Errorf("send の回数 = %d（期待は 0: 一つ目のアームが失敗したら、後ろのアームは、動かない）", l.sends)
	}
}

// ブロックの return の式が「返らない」呼び出し: 文を行った後、呼んだ先の例外で終わる（return match と val x = match）
func TestNeverCallValue(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	if got, err := ops.FeeOrFail(ctx, app.Order{Id: "a"}); err != nil || got != 0 {
		t.Errorf("FeeOrFail(pickup) = %d, %v", got, err)
	}
	if _, err := ops.FeeOrFail(ctx, app.Order{Id: "b", Zone: zone("east")}); !errors.As(err, new(app.Failed)) {
		t.Errorf("FeeOrFail(delivery) の失敗 = %v、Failed を待つ", err)
	}
	if got, err := ops.LabelOrFail(ctx, app.Order{Id: "c"}); err != nil || got != "store" {
		t.Errorf("LabelOrFail(pickup) = %q, %v", got, err)
	}
	if _, err := ops.LabelOrFail(ctx, app.Order{Id: "d", Zone: zone("east")}); !errors.As(err, new(app.Failed)) {
		t.Errorf("LabelOrFail(delivery) の失敗 = %v、Failed を待つ", err)
	}
	if want := []string{"b", "d"}; !slices.Equal(l.notes, want) {
		t.Errorf("notes = %v, want %v", l.notes, want)
	}
}

// ブロックの return の式が、どのアームも「返らない」match: 内側のアームの例外で終わる。値を返すアームは、そのまま
func TestNeverMatchValue(t *testing.T) {
	ctx := context.Background()
	ops, l := newOps()
	if got, err := ops.FeeOrThrow(ctx, app.Order{Id: "near"}); err != nil || got != 0 {
		t.Errorf("FeeOrThrow(pickup) = %d, %v", got, err)
	}
	if _, err := ops.FeeOrThrow(ctx, app.Order{Id: "near", Zone: zone("east")}); !errors.As(err, new(app.Missing)) {
		t.Errorf("FeeOrThrow(delivery, near) の失敗 = %v、Missing を待つ", err)
	}
	if _, err := ops.FeeOrThrow(ctx, app.Order{Id: "far", Zone: zone("east")}); !errors.As(err, new(app.Failed)) {
		t.Errorf("FeeOrThrow(delivery, far) の失敗 = %v、Failed を待つ", err)
	}
	// 届ける注文は、val の match のブロックで終わる: note は、一度ずつ
	if want := []string{"near", "far"}; !slices.Equal(l.notes, want) {
		t.Errorf("notes = %v, want %v", l.notes, want)
	}
}

// 「返らない」match を値に持つブロックの、内側のアームがブロック: 内側のブロックの文を行い、その「返らない」式で終わる
// （val x = match、x = match、xs collect match。決定 GO_ADR23）。零値のまま、先へ進まない
func TestNeverMatchWithBlockArms(t *testing.T) {
	ctx := context.Background()
	for name, run := range map[string]func(app.Ops, app.Order) (int64, error){
		"DeepVal":    func(ops app.Ops, o app.Order) (int64, error) { return ops.DeepVal(ctx, o) },
		"DeepAssign": func(ops app.Ops, o app.Order) (int64, error) { return ops.DeepAssign(ctx, o) },
		"DeepCollect": func(ops app.Ops, o app.Order) (int64, error) {
			got, err := ops.DeepCollect(ctx, []app.Order{{Id: "first"}, o})
			if err != nil {
				return 0, err
			}
			if len(got) != 2 {
				t.Errorf("DeepCollect の長さ = %d", len(got))
				return 0, nil
			}
			return got[1], nil
		},
	} {
		ops, l := newOps()
		if got, err := run(ops, app.Order{Id: "near"}); err != nil || got != 0 {
			t.Errorf("%s(pickup) = %d, %v", name, got, err)
		}
		// Near: 文（note）の後の return fail();
		if _, err := run(ops, app.Order{Id: "near", Zone: zone("east")}); !errors.As(err, new(app.Failed)) {
			t.Errorf("%s(delivery, near) の失敗 = %v、Failed を待つ", name, err)
		}
		// Far: 文の後の、さらに内側の match の throw
		if _, err := run(ops, app.Order{Id: "far", Zone: zone("east")}); !errors.As(err, new(app.Missing)) {
			t.Errorf("%s(delivery, far) の失敗 = %v、Missing を待つ", name, err)
		}
		// Unknown: ブロックでないアームの fail()
		if _, err := run(ops, app.Order{Id: "x", Zone: zone("east")}); !errors.As(err, new(app.Failed)) {
			t.Errorf("%s(delivery, unknown) の失敗 = %v、Failed を待つ", name, err)
		}
		if want := []string{"near", "far"}; !slices.Equal(l.notes, want) {
			t.Errorf("%s: notes = %v, want %v", name, l.notes, want)
		}
	}
}
