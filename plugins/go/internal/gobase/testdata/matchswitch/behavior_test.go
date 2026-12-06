// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 述語で決まる分類の判定
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「分類」）と、それで分ける配線、型で決まる分類の「分類の誤りの枝」（同「match」）。
// plugins/go の TestBehavior が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"reflect"
	"strings"
	"testing"

	"example.com/app/gen/app"
	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// sizes は SizeCases の実装。item.Price が、ケースごとの印（ビット）。述語は、op と同じに、ctx を取り、error を返す。
type sizes struct{}

func (sizes) Big(_ context.Context, v app.Item) (bool, error)   { return v.Price&1 != 0, nil }
func (sizes) Small(_ context.Context, v app.Item) (bool, error) { return v.Price&2 != 0, nil }
func (sizes) Tiny(_ context.Context, v app.Item) (bool, error)  { return v.Price&4 != 0, nil }

// failingSizes は、述語 Big が error を返す SizeCases。呼ばれた述語と、届いた ctx を覚える。
type failingSizes struct {
	err    error
	called []string
	seen   []context.Context
}

func (c *failingSizes) Big(ctx context.Context, _ app.Item) (bool, error) {
	c.called, c.seen = append(c.called, "Big"), append(c.seen, ctx)
	return false, c.err
}
func (c *failingSizes) Small(ctx context.Context, _ app.Item) (bool, error) {
	c.called, c.seen = append(c.called, "Small"), append(c.seen, ctx)
	return true, nil
}
func (c *failingSizes) Tiny(ctx context.Context, _ app.Item) (bool, error) {
	c.called, c.seen = append(c.called, "Tiny"), append(c.seen, ctx)
	return false, nil
}

// addresses は AddressCases の実装。二つに分かれる分類も、どちらのケースも述語を持つ。空の文字列は、どちらでもない
// （宣言したケースの外の値）
type addresses struct{}

func (addresses) Valid(_ context.Context, v string) (bool, error) { return v == "a@example.com", nil }
func (addresses) Invalid(_ context.Context, v string) (bool, error) {
	return v != "" && v != "a@example.com", nil
}

// contacts は ContactCases の実装。呼ばれた述語を覚える。
type contacts struct{ called []string }

func (c *contacts) Mail(_ context.Context, v *string) (bool, error) {
	c.called = append(c.called, "Mail")
	return v != nil && *v == "a@example.com", nil
}

func (c *contacts) Text(_ context.Context, v *string) (bool, error) {
	c.called = append(c.called, "Text")
	return *v == "plain", nil // v が nil なら、ここで落ちる（判定関数は、nil のときにこの述語を呼ばない）
}

func (c *contacts) Silent(_ context.Context, v *string) (bool, error) {
	c.called = append(c.called, "Silent")
	return v == nil, nil
}

// replies は ReplyCases の実装。ない値と、"@" を持つ文字列は Known、ほかは Odd
type replies struct{}

func (replies) Known(_ context.Context, v *string) (bool, error) {
	return v == nil || strings.Contains(*v, "@"), nil
}
func (replies) Odd(_ context.Context, v *string) (bool, error) {
	return v != nil && !strings.Contains(*v, "@"), nil
}

// stocks は StockCases の実装。InStock と SoldOut は、値がないときには呼ばれない（型で決まる絞り込みの as を持つ）
type stocks struct{}

func (stocks) InStock(_ context.Context, v *app.Item) (bool, error) { return v.Price > 0, nil }
func (stocks) SoldOut(_ context.Context, v *app.Item) (bool, error) { return v.Price == 0, nil }
func (stocks) Unknown(_ context.Context, v *app.Item) (bool, error) { return v == nil, nil }

// checkout は CheckoutState の実装。
type checkout struct {
	shopping, ordered bool
	shoppingErr       error
	orderedCalled     bool
}

func (c *checkout) Shopping(context.Context) (bool, error) { return c.shopping, c.shoppingErr }
func (c *checkout) Ordered(context.Context) (bool, error) {
	c.orderedCalled = true
	return c.ordered, nil
}

type leaves struct{ shown []string }

func (*leaves) FindItem(_ context.Context, name string) (*app.Item, error) {
	switch name {
	case "none":
		return nil, nil
	case "sold":
		return &app.Item{Name: name}, nil
	}
	return &app.Item{Name: name, Price: 7}, nil
}
func (*leaves) Load(_ context.Context, name string) (string, error) { return "loaded " + name, nil }

// 仕様の上で純粋な葉（デコレータも throws もない）も、ctx を取り、error を返す
func (*leaves) TitleOf(_ context.Context, ready app.Title) (string, error) { return ready.Title, nil }
func (*leaves) CodeText(_ context.Context, code int64) (string, error)     { return "code", nil }
func (*leaves) ReceiptText(context.Context, app.Receipt) (string, error)   { return "receipt", nil }
func (*leaves) Send(_ context.Context, addr app.Email) (string, error) {
	return "sent " + string(addr), nil
}
func (*leaves) Remember(_ context.Context, addr *app.Email) (string, error) {
	if addr == nil {
		return "nobody", nil
	}
	return "remember " + string(*addr), nil
}
func (*leaves) Two(_ context.Context, a []app.Email, b []app.Email) (int64, error) {
	return int64(len(a) + len(b)), nil
}
func (*leaves) PriceOf(_ context.Context, item app.Item) (int64, error) { return item.Price, nil }
func (*leaves) BigOnly(_ context.Context, item app.Item) (string, error) {
	return "big " + item.Name, nil
}
func (l *leaves) Show(_ context.Context, text string) error {
	l.shown = append(l.shown, text)
	return nil
}

type stage struct{ page app.Page }

func (s stage) Get(context.Context) (app.Page, error) { return s.page, nil }

func newOps(l *leaves, st stage, co *checkout, cs *contacts) app.Ops {
	return newOpsWithMemo(l, st, co, cs, nil)
}

func newOpsWithMemo(l *leaves, st stage, co *checkout, cs *contacts, m *memo) app.Ops {
	return app.New(l, st, nil, nil, m, nil, nil, m, nil, co, addresses{}, cs, counts{}, deeps{}, lengths{}, manys{}, maybeManys{}, optsCases{}, replies{}, sizes{}, stocks{})
}

// memo は MemoState と MemoKindState の実装。値が "@" を持てば Mailable、値がないか "kept:" で始まれば Kept、ほかは Plain
type memo struct {
	value *string
	reads int
}

func (m *memo) IsEmpty(context.Context) (bool, error) { return m.value == nil, nil }
func (m *memo) Get(context.Context) (*string, error) {
	m.reads++
	return m.value, nil
}
func (m *memo) Mailable(context.Context) (bool, error) {
	return m.value != nil && strings.Contains(*m.value, "@"), nil
}
func (m *memo) Kept(context.Context) (bool, error) {
	return m.value == nil || strings.HasPrefix(*m.value, "kept:"), nil
}
func (m *memo) Plain(context.Context) (bool, error) {
	return m.value != nil && !strings.Contains(*m.value, "@") && !strings.HasPrefix(*m.value, "kept:"), nil
}

func classificationError(t *testing.T, err error, classify string, hits []string) {
	t.Helper()
	var ce *runtime.ClassificationError
	if !errors.As(err, &ce) {
		t.Fatalf("err = %v（*runtime.ClassificationError でない）", err)
	}
	if ce.Classify != classify || !reflect.DeepEqual(append([]string{}, ce.Hits...), append([]string{}, hits...)) {
		t.Errorf("ClassificationError = %+v, want Classify=%s Hits=%v", ce, classify, hits)
	}
}

// 判定関数: 真がちょうど一つならそのケース。0 でも 2 以上でも ClassificationError
func TestClassifyExactlyOne(t *testing.T) {
	ctx := context.Background()
	for price, want := range map[int64]app.Size{1: app.SizeBig, 2: app.SizeSmall, 4: app.SizeTiny} {
		got, err := app.ClassifySize(ctx, sizes{}, app.Item{Price: price})
		if err != nil || got != want {
			t.Errorf("ClassifySize(%d) = %v, %v", price, got, err)
		}
	}
	_, err := app.ClassifySize(ctx, sizes{}, app.Item{Price: 0})
	classificationError(t, err, "app.Size", nil)
	_, err = app.ClassifySize(ctx, sizes{}, app.Item{Price: 5})
	classificationError(t, err, "app.Size", []string{"Big", "Tiny"})
}

// 値の分類の判定関数: 述語が error を返したら、残りも呼んだうえで、最初の error を返す（真の数は確かめない）。
// 述語には、判定関数が受け取った ctx が、そのまま届く
func TestClassifyPredicateError(t *testing.T) {
	type key struct{}
	ctx := context.WithValue(context.Background(), key{}, "request")
	boom := errors.New("boom")
	cs := &failingSizes{err: boom}
	if _, err := app.ClassifySize(ctx, cs, app.Item{}); err != boom {
		t.Errorf("err = %v, want boom", err)
	}
	if !reflect.DeepEqual(cs.called, []string{"Big", "Small", "Tiny"}) {
		t.Errorf("呼ばれた述語 = %v（error の後の述語も呼ぶ）", cs.called)
	}
	for i, seen := range cs.seen {
		if seen.Value(key{}) != "request" {
			t.Errorf("述語 %s に届いた ctx が、判定関数に渡したものでない", cs.called[i])
		}
	}
}

// 二つに分かれる分類の判定関数: どちらのケースも、その述語が真のとき。基底は「ほかのどれでもない」ケースを導かないので、
// どの述語も真でない値は、ClassificationError（宣言したケースの外の値。plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「分類」）
func TestClassifyTwoSided(t *testing.T) {
	if got, err := app.ClassifyAddress(context.Background(), addresses{}, "a@example.com"); err != nil || got != app.AddressValid {
		t.Errorf("Valid: %v, %v", got, err)
	}
	if got, err := app.ClassifyAddress(context.Background(), addresses{}, "x"); err != nil || got != app.AddressInvalid {
		t.Errorf("Invalid: %v, %v", got, err)
	}
	_, err := app.ClassifyAddress(context.Background(), addresses{}, "")
	classificationError(t, err, "app.Address", nil)
}

// 型で決まる絞り込み（presence）の as を持つケースは、値がその型に当たらなければ、述語を呼ばずに偽とする
func TestClassifyPresenceGuard(t *testing.T) {
	cs := &contacts{}
	got, err := app.ClassifyContact(context.Background(), cs, nil)
	if err != nil || got != app.ContactSilent {
		t.Errorf("nil: %v, %v", got, err)
	}
	if !reflect.DeepEqual(cs.called, []string{"Mail", "Silent"}) {
		t.Errorf("呼ばれた述語 = %v（Text は、値がないので呼ばない）", cs.called)
	}
	plain := "plain"
	if got, err := app.ClassifyContact(context.Background(), &contacts{}, &plain); err != nil || got != app.ContactText {
		t.Errorf("plain: %v, %v", got, err)
	}
}

// 状態の分類の判定関数: 述語がエラーを返したら、残りも呼んだうえで最初のエラーを返す
func TestClassifyState(t *testing.T) {
	ctx := context.Background()
	if got, err := app.ClassifyCheckout(ctx, &checkout{ordered: true}); err != nil || got != app.CheckoutOrdered {
		t.Errorf("Ordered: %v, %v", got, err)
	}
	boom := errors.New("boom")
	co := &checkout{shoppingErr: boom, ordered: true}
	if _, err := app.ClassifyCheckout(ctx, co); err != boom {
		t.Errorf("err = %v, want boom", err)
	}
	if !co.orderedCalled {
		t.Error("エラーの後の述語 Ordered を呼んでいない")
	}
	_, err := app.ClassifyCheckout(ctx, &checkout{shopping: true, ordered: true})
	classificationError(t, err, "app.Checkout", []string{"Shopping", "Ordered"})
}

// 配線: 述語で決まる分類で分ける。判定の誤りは、配線の error になる
func TestWiring(t *testing.T) {
	ctx := context.Background()
	l := &leaves{}
	o := newOps(l, stage{page: app.Title{Title: "top"}}, &checkout{shopping: true}, &contacts{})
	for price, want := range map[int64]string{1: "big box", 2: "small", 4: "loaded box"} {
		got, err := o.SizeLabel(ctx, app.Item{Name: "box", Price: price})
		if err != nil || got != want {
			t.Errorf("SizeLabel(%d) = %q, %v", price, got, err)
		}
	}
	_, err := o.SizeLabel(ctx, app.Item{Price: 3})
	classificationError(t, err, "app.Size", []string{"Big", "Small"})

	// 絞り込みが predicate: string を Email に、string? を Email / string に
	mail, plain := "a@example.com", "plain"
	if got, err := o.Mail(ctx, "a@example.com", &mail); err != nil || got != "sent a@example.com" {
		t.Errorf("Mail(mail) = %q, %v", got, err)
	}
	if got, err := o.Mail(ctx, "x", &plain); err != nil || got != "plain" {
		t.Errorf("Mail(plain) = %q, %v", got, err)
	}
	if _, err := o.Mail(ctx, "x", nil); !errors.Is(err, app.Bad{}) {
		t.Errorf("Mail(nil) の err = %v, want app.Bad", err)
	}
	if !reflect.DeepEqual(l.shown, []string{"sent a@example.com", "invalid", "invalid"}) {
		t.Errorf("shown = %v", l.shown)
	}
	// const の match で、どの述語も真でない値: 通り抜けずに、判定関数の ClassificationError が返る
	_, err = o.Mail(ctx, "", &plain)
	classificationError(t, err, "app.Address", nil)

	// op の分類: const、throw、「返らない」呼び出し
	if got, err := o.Price(ctx, "box"); err != nil || got != 7 {
		t.Errorf("Price(box) = %d, %v", got, err)
	}
	if _, err := o.Price(ctx, "sold"); !errors.Is(err, app.Bad{}) {
		t.Errorf("Price(sold) の err = %v", err)
	}
	if _, err := o.Price(ctx, "none"); !errors.Is(err, app.Bad{}) {
		t.Errorf("Price(none) の err = %v", err)
	}

	// 型で決まる分類（variant）: 値と、状態
	if got, err := o.Describe(ctx, app.PageCode{Value: 3}); err != nil || got != "code" {
		t.Errorf("Describe(Code) = %q, %v", got, err)
	}
	if got, err := o.Describe(ctx, app.Problem{Reason: "r"}); err != nil || got != "r" {
		t.Errorf("Describe(Failed) = %q, %v", got, err)
	}
	if got, err := o.Describe(ctx, app.PageNote{}); err != nil || got != "other" {
		t.Errorf("Describe(Note) = %q, %v", got, err)
	}
	if got, err := o.StageText(ctx); err != nil || got != "top" {
		t.Errorf("StageText = %q, %v", got, err)
	}
	// else のアームは、受けるケースを名前で並べたアームと同じに動く（describeElse の else は Rest を受ける）
	for _, page := range []app.Page{app.PageCode{Value: 3}, app.Title{Title: "t"}, app.Problem{Reason: "r"}, app.PageNote{}, app.PageBlank{}} {
		want, wantErr := o.Describe(ctx, page)
		got, err := o.DescribeElse(ctx, page)
		if got != want || err != wantErr {
			t.Errorf("DescribeElse(%T) = %q, %v。Describe は %q, %v", page, got, err, want, wantErr)
		}
	}
	// 述語で決まる分類の else のアーム（pureLabel の else は Big と Small を受ける）
	if got, err := o.PureLabel(ctx, app.Item{Price: 1}); err != nil || got != "normal" {
		t.Errorf("PureLabel(Big) = %q, %v", got, err)
	}
	if got, err := o.PureLabel(ctx, app.Item{Price: 2}); err != nil || got != "normal" {
		t.Errorf("PureLabel(Small) = %q, %v", got, err)
	}
	// 型の switch の else のアーム（variants の三つの match）
	l.shown = nil
	if got, err := o.Variants(ctx, app.Title{Title: "t"}); err != nil || got != "done" || !reflect.DeepEqual(l.shown, []string{"ready", "not code"}) {
		t.Errorf("Variants(Ready) = %q, %v, shown = %v", got, err, l.shown)
	}
	l.shown = nil
	if got, err := o.Variants(ctx, app.PageCode{Value: 1}); err != nil || got != "done" || len(l.shown) != 0 {
		t.Errorf("Variants(Code) = %q, %v, shown = %v", got, err, l.shown)
	}
	l.shown = nil
	if got, err := o.Variants(ctx, app.PageNote{}); err != nil || got != "done" || !reflect.DeepEqual(l.shown, []string{"not code"}) {
		t.Errorf("Variants(Note) = %q, %v, shown = %v", got, err, l.shown)
	}

	// 状態の分類: 文の match
	l.shown = nil
	if err := o.CheckoutNote(ctx); err != nil || !reflect.DeepEqual(l.shown, []string{"shopping"}) {
		t.Errorf("CheckoutNote: %v, shown = %v", err, l.shown)
	}
}

// 純粋で throws のない配線（pureLabel、outcome）も、error を返す形を持つ（plugins/go/spec/go.hozo の Requirement.GO_REQ6）。どのケースにも
// 当たらない判定の誤りは、panic ではなく、その error として返る（同「分類」）
func TestPureWiringReturnsClassificationError(t *testing.T) {
	ctx := context.Background()
	o := newOps(&leaves{}, stage{}, &checkout{}, &contacts{})
	if got, err := o.PureLabel(ctx, app.Item{Price: 4}); err != nil || got != "tiny" {
		t.Errorf("PureLabel = %q, %v", got, err)
	}
	// 判定関数の誤り: どの述語も真でない、二つが真
	for price, hits := range map[int64][]string{0: nil, 3: {"Big", "Small"}} {
		got, err := returned(t, func() (string, error) { return o.PureLabel(ctx, app.Item{Price: price}) })
		if got != "" {
			t.Errorf("PureLabel(%d) = %q（期待は零値）", price, got)
		}
		classificationError(t, err, "app.Size", hits)
	}
	// 判定関数を持たない分類（variant）の switch の default: の節: どのアームの型でもない値（nil）
	got, err := returned(t, func() (string, error) { return o.Outcome(ctx, nil) })
	if got != "" {
		t.Errorf("Outcome(nil) = %q（期待は零値）", got)
	}
	classificationError(t, err, "app.Outcome", nil)
	if got, err := o.Outcome(ctx, app.Problem{Reason: "r"}); err != nil || got != "r" {
		t.Errorf("Outcome(Err) = %q, %v", got, err)
	}
}

// 型で決まる分類は判定関数を持たないので、宣言したケースの外の値は、match のコードが分類の誤りにする（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」
// の「分類の誤りの枝」）: 型の switch の default: の節。return / const / 文のどの match でも、通り抜けない
func TestTypeSwitchClassificationError(t *testing.T) {
	ctx := context.Background()
	l := &leaves{}
	o := newOps(l, stage{page: app.PageBlank{}}, &checkout{}, &contacts{})
	// 残りのケースのない分類 Shown: Title と int のアームだけがケース
	if got, err := o.Shown(ctx, app.Title{Title: "t"}); err != nil || got != "t" {
		t.Errorf("Shown(Ready) = %q, %v", got, err)
	}
	if got, err := o.Shown(ctx, app.PageCode{Value: 1}); err != nil || got != "code" {
		t.Errorf("Shown(Code) = %q, %v", got, err)
	}
	for _, page := range []app.Page{app.PageBlank{}, app.Problem{}, app.PageNote{}, nil} {
		got, err := returned(t, func() (string, error) { return o.Shown(ctx, page) })
		if got != "" {
			t.Errorf("Shown(%T) = %q（期待は零値）", page, got)
		}
		classificationError(t, err, "app.Shown", nil)
		// const の match でも、文の match でも、同じ
		l.shown = nil
		got, err = returned(t, func() (string, error) { return o.ShownNote(ctx, page) })
		if got != "" || len(l.shown) != 0 {
			t.Errorf("ShownNote(%T) = %q, shown = %v（期待は、零値と、何も呼ばないこと）", page, got, l.shown)
		}
		classificationError(t, err, "app.Shown", nil)
	}
	l.shown = nil
	if got, err := o.ShownNote(ctx, app.Title{Title: "t"}); err != nil || got != "noted" || !reflect.DeepEqual(l.shown, []string{"title"}) {
		t.Errorf("ShownNote(Ready) = %q, %v, shown = %v", got, err, l.shown)
	}
	// 残りのケースを持つ分類 PageKind: 残りのアーム（Blank、Note）は Rest。union の値がない（nil）のは、Rest でもなく、分類の誤り。
	// else のアームも、nil を受けない
	if got, err := o.Describe(ctx, app.PageBlank{}); err != nil || got != "other" {
		t.Errorf("Describe(Blank) = %q, %v", got, err)
	}
	for name, call := range map[string]func() (string, error){
		"Describe":     func() (string, error) { return o.Describe(ctx, nil) },
		"DescribeElse": func() (string, error) { return o.DescribeElse(ctx, nil) },
		"Variants":     func() (string, error) { return o.Variants(ctx, nil) },
	} {
		got, err := returned(t, call)
		if got != "" {
			t.Errorf("%s(nil) = %q（期待は零値）", name, got)
		}
		classificationError(t, err, "app.PageKind", nil)
	}
	// 型で決まる状態の分類: 残りのケース Hidden が残りのアームを受け、値がない（nil）のは分類の誤り
	if got, err := o.StageText(ctx); err != nil || got != "none" {
		t.Errorf("StageText(Blank) = %q, %v", got, err)
	}
	empty := newOps(l, stage{}, &checkout{}, &contacts{})
	got, err := returned(t, func() (string, error) { return empty.StageText(ctx) })
	if got != "" {
		t.Errorf("StageText(nil) = %q（期待は零値）", got)
	}
	classificationError(t, err, "app.Stage", nil)
}

// 述語が返した error も、純粋な配線から、包まれずに返る
func TestPureWiringReturnsPredicateError(t *testing.T) {
	boom := errors.New("boom")
	o := app.New(&leaves{}, stage{}, nil, nil, nil, nil, nil, nil, nil, &checkout{}, addresses{}, &contacts{}, counts{}, deeps{}, lengths{}, manys{}, maybeManys{}, optsCases{}, replies{}, &failingSizes{err: boom}, stocks{})
	if _, err := returned(t, func() (string, error) { return o.PureLabel(context.Background(), app.Item{}) }); err != boom {
		t.Errorf("err = %v, want boom", err)
	}
}

// returned は call の戻り値。call が panic したら、テストを落とす（生成したコードは、判定の誤りで panic しない）。
func returned(t *testing.T, call func() (string, error)) (got string, err error) {
	t.Helper()
	defer func() {
		if r := recover(); r != nil {
			t.Fatalf("panic した: %v（期待は、error として返ること）", r)
		}
	}()
	return call()
}

// 省略可能を外さずに、scalar に絞り込む対象（string? を Email? に）: 値があれば、その値の Email?、なければ、ないまま
func TestNarrowToOptionalScalar(t *testing.T) {
	ctx := context.Background()
	o := newOps(&leaves{}, stage{}, &checkout{}, &contacts{})
	mail, plain := "a@example.com", "plain"
	if got, err := o.Answer(ctx, &mail); err != nil || got != "remember a@example.com" {
		t.Errorf("Answer(mail) = %q, %v", got, err)
	}
	if got, err := o.Answer(ctx, nil); err != nil || got != "nobody" {
		t.Errorf("Answer(nil) = %q, %v", got, err)
	}
	if got, err := o.Answer(ctx, &plain); err != nil || got != "odd" {
		t.Errorf("Answer(plain) = %q, %v", got, err)
	}
}

// 絞り込んだ型のアームと、リテラルのアームが並ぶ match: どのアームの値も、絞り込みを捨てた型（string、none のアームがあれば string?）で出る
func TestNarrowedArmsWithLiteralArms(t *testing.T) {
	ctx := context.Background()
	l := &leaves{}
	o := newOps(l, stage{}, &checkout{}, &contacts{})
	mail, plain := "a@example.com", "plain"
	for _, c := range []struct {
		name    string
		contact *string
		text    string  // textOf の戻り値
		orNone  *string // textOrNone と heldText の戻り値
	}{
		{"Text", &plain, "plain", &plain},
		{"Mail", &mail, "mail", ptrTo("mail")},
		{"Silent", nil, "silent", nil},
	} {
		if got, err := o.TextOf(ctx, c.contact); err != nil || got != c.text {
			t.Errorf("TextOf(%s) = %q, %v", c.name, got, err)
		}
		if got, err := o.TextOrNone(ctx, c.contact); err != nil || !reflect.DeepEqual(got, c.orNone) {
			t.Errorf("TextOrNone(%s) = %v, %v", c.name, got, err)
		}
		if got, err := o.HeldText(ctx, c.contact); err != nil || !reflect.DeepEqual(got, c.orNone) {
			t.Errorf("HeldText(%s) = %v, %v", c.name, got, err)
		}
	}
	// textOf の val に受ける match: Text は、絞り込んだ値。else のアームは、リテラル
	if !reflect.DeepEqual(l.shown, []string{"plain", "other", "other"}) {
		t.Errorf("shown = %v", l.shown)
	}
}

func ptrTo(s string) *string { return &s }

// 左が、分類で絞り込んだ省略可能な型の ??: 値があれば、絞り込んだ型の値、なければ、右の値
func TestCoalesceOfNarrowedSubject(t *testing.T) {
	ctx := context.Background()
	l := &leaves{}
	o := newOps(l, stage{}, &checkout{}, &contacts{})
	mail, plain := "a@example.com", "plain"
	spare := app.Email("spare@example.com")
	// Known で、値がある: 左の値（Email に変えた addr）
	if got, err := o.OrElse(ctx, &mail, spare); err != nil || got != "remember a@example.com" {
		t.Errorf("OrElse(mail) = %q, %v", got, err)
	}
	// Known で、値がない: 右の値（spare と、none）
	if got, err := o.OrElse(ctx, nil, spare); err != nil || got != "nobody" {
		t.Errorf("OrElse(nil) = %q, %v", got, err)
	}
	// Odd: 対象は、もとの型のまま
	if got, err := o.OrElse(ctx, &plain, spare); err != nil || got != "odd" {
		t.Errorf("OrElse(plain) = %q, %v", got, err)
	}
	if !reflect.DeepEqual(l.shown, []string{"sent a@example.com", "sent spare@example.com", "plain"}) {
		t.Errorf("shown = %v", l.shown)
	}
}

// 省略可能な scalar に絞り込んだ対象を、元の型の位置（string?）に返す: 値は、もとのまま。ない値は、ないまま
func TestNarrowedOptionalScalarToBase(t *testing.T) {
	ctx := context.Background()
	o := newOps(&leaves{}, stage{}, &checkout{}, &contacts{})
	mail, plain := "a@example.com", "plain"
	if got, err := o.ReplyText(ctx, &mail); err != nil || got == nil || *got != mail {
		t.Errorf("ReplyText(mail) = %v, %v", got, err)
	}
	if got, err := o.ReplyText(ctx, nil); err != nil || got != nil {
		t.Errorf("ReplyText(nil) = %v, %v", got, err)
	}
	if got, err := o.ReplyText(ctx, &plain); err != nil || got == nil || *got != plain {
		t.Errorf("ReplyText(plain) = %v, %v", got, err)
	}
}

// 述語で決まる状態の分類の、ブロックのアーム: 文ごとに読んだ状態が、絞り込んだ型の値（Email、Email?）として渡る
func TestNarrowedStateInBlockArm(t *testing.T) {
	ctx := context.Background()
	mail := "m@example.com"
	l, m := &leaves{}, &memo{value: &mail}
	o := newOpsWithMemo(l, stage{}, &checkout{}, &contacts{}, m)
	if got, err := o.MemoMail(ctx); err != nil || got != "sent m@example.com" {
		t.Errorf("MemoMail(Mailable) = %q, %v", got, err)
	}
	if !reflect.DeepEqual(l.shown, []string{"sent m@example.com"}) || m.reads != 1 {
		t.Errorf("shown = %v、状態を読んだ回数 = %d（枝の頭で一度。決定 GO_ADR88）", l.shown, m.reads)
	}
	kept := "kept:x"
	m.value = &kept
	if got, err := o.MemoMail(ctx); err != nil || got != "remember kept:x" {
		t.Errorf("MemoMail(Kept) = %q, %v", got, err)
	}
	m.value = nil
	if got, err := o.MemoMail(ctx); err != nil || got != "nobody" {
		t.Errorf("MemoMail(Kept、値なし) = %q, %v", got, err)
	}
	plain := "plain"
	m.value = &plain
	if got, err := o.MemoMail(ctx); err != nil || got != "plain" {
		t.Errorf("MemoMail(Plain) = %q, %v", got, err)
	}
}

func allMail(v []string) bool {
	for _, s := range v {
		if !strings.Contains(s, "@") {
			return false
		}
	}
	return true
}

// manys は ManyCases の実装。どの要素も "@" を持てば AllMail
type manys struct{}

func (manys) AllMail(_ context.Context, v []string) (bool, error) { return allMail(v), nil }
func (manys) Mixed(_ context.Context, v []string) (bool, error)   { return !allMail(v), nil }

// maybeManys は MaybeManyCases の実装。ないか、要素が一つで "@" を持てば Mails、ほかの、どの要素も "@" を持つ並びは Listed
type maybeManys struct{}

func (maybeManys) Mails(_ context.Context, v []string) (bool, error) {
	return v == nil || len(v) == 1 && allMail(v), nil
}
func (maybeManys) Listed(_ context.Context, v []string) (bool, error) {
	return v != nil && len(v) != 1 && allMail(v), nil
}
func (maybeManys) Nope(_ context.Context, v []string) (bool, error) { return !allMail(v), nil }

// deeps は DeepCases の実装。どの並びの、どの要素も "@" を持てば AllDeep
type deeps struct{}

func (deeps) all(v [][]string) bool {
	for _, row := range v {
		if !allMail(row) {
			return false
		}
	}
	return true
}
func (d deeps) AllDeep(_ context.Context, v [][]string) (bool, error) { return d.all(v), nil }
func (d deeps) Shallow(_ context.Context, v [][]string) (bool, error) { return !d.all(v), nil }

// optsCases は OptsCases の実装。値のある要素が、どれも "@" を持てば AllOpt
type optsCases struct{}

func (optsCases) all(v []*string) bool {
	for _, s := range v {
		if s != nil && !strings.Contains(*s, "@") {
			return false
		}
	}
	return true
}
func (c optsCases) AllOpt(_ context.Context, v []*string) (bool, error) { return c.all(v), nil }
func (c optsCases) Rest(_ context.Context, v []*string) (bool, error)   { return !c.all(v), nil }

// 並びを、scalar の並びに絞り込んだ対象: 要素ごとに変えて写した、同じ長さの並び。nil は nil のまま
func TestNarrowToArrayOfScalar(t *testing.T) {
	ctx := context.Background()
	o := newOps(&leaves{}, stage{}, &checkout{}, &contacts{})
	a, b := "a@example.com", "b@example.com"
	if got, err := o.Mails(ctx, []string{a, b}); err != nil || !reflect.DeepEqual(got, []app.Email{"a@example.com", "b@example.com"}) {
		t.Errorf("Mails = %v, %v", got, err)
	}
	if got, err := o.Mails(ctx, nil); err != nil || got != nil {
		t.Errorf("Mails(nil) = %v, %v（nil は nil のまま）", got, err)
	}
	if _, err := o.Mails(ctx, []string{"plain"}); !errors.Is(err, app.Bad{}) {
		t.Errorf("Mails(Mixed) の err = %v, want app.Bad", err)
	}
	// 省略可能な並び: 省略可能を外さないケース（Mails）と、外すケース（Listed）
	if got, err := o.MaybeMails(ctx, nil); err != nil || got != nil {
		t.Errorf("MaybeMails(nil) = %v, %v", got, err)
	}
	if got, err := o.MaybeMails(ctx, []string{a}); err != nil || !reflect.DeepEqual(got, []app.Email{"a@example.com"}) {
		t.Errorf("MaybeMails(Mails) = %v, %v", got, err)
	}
	if got, err := o.MaybeMails(ctx, []string{a, b}); err != nil || !reflect.DeepEqual(got, []app.Email{"a@example.com", "b@example.com"}) {
		t.Errorf("MaybeMails(Listed) = %v, %v", got, err)
	}
	// 入れ子の並び。中の nil の並びは、nil のまま
	if got, err := o.Deep(ctx, [][]string{{a}, nil, {a, b}}); err != nil || !reflect.DeepEqual(got, [][]app.Email{{"a@example.com"}, nil, {"a@example.com", "b@example.com"}}) {
		t.Errorf("Deep = %v, %v", got, err)
	}
	// 要素が省略可能な並び: ない要素は、ないまま
	got, err := o.Opts(ctx, []*string{&a, nil})
	if err != nil || len(got) != 2 || got[0] == nil || *got[0] != "a@example.com" || got[1] != nil {
		t.Errorf("Opts = %v, %v", got, err)
	}
}

// box は、形が nullable の、文字列の状態の単位（DraftState、TicketState）と、状態の分類 DraftKind の述語（DraftKindState）の実装。
// 値が "@" を持てば Sendable、ほかは Blank。読んだ回数を数える
type box struct {
	value *string
	reads int
}

func (b *box) IsEmpty(context.Context) (bool, error) { return b.value == nil, nil }
func (b *box) Get(context.Context) (*string, error) {
	b.reads++
	return b.value, nil
}
func (b *box) ClearDraft(context.Context) error  { b.value = nil; return nil }
func (b *box) ClearTicket(context.Context) error { b.value = nil; return nil }
func (b *box) Sendable(context.Context) (bool, error) {
	return b.value != nil && strings.Contains(*b.value, "@"), nil
}
func (b *box) Blank(context.Context) (bool, error) {
	return b.value == nil || !strings.Contains(*b.value, "@"), nil
}

// lengths は app.Length の述語: 6 文字より長ければ Long
type lengths struct{}

func (lengths) Long(_ context.Context, v string) (bool, error)  { return len(v) > 6, nil }
func (lengths) Short(_ context.Context, v string) (bool, error) { return len(v) <= 6, nil }

// counts は app.Count の述語: 要素が二つより少なければ Few
type counts struct{}

func (counts) Few(_ context.Context, v []string) (bool, error)  { return len(v) < 2, nil }
func (counts) Lots(_ context.Context, v []string) (bool, error) { return len(v) >= 2, nil }

func newOpsWithBoxes(l *leaves, draft, ticket *box) app.Ops {
	return app.New(l, stage{}, nil, nil, nil, draft, ticket, nil, draft, &checkout{}, addresses{}, &contacts{}, counts{}, deeps{}, lengths{}, manys{}, maybeManys{}, optsCases{}, replies{}, sizes{}, stocks{})
}

// アームの中の、絞り込んだ状態の値は、枝の頭で一度読んだ値: アームの中の効果が状態を消しても、後ろの文は、読み直さない
// （決定 GO_ADR88。Rust の基底の入力 predicates の、同じ仕様の sendDraft と、同じ結果）
func TestNarrowedStateIsReadOnceInArm(t *testing.T) {
	ctx := context.Background()
	mail := "m@example.com"
	draft := &box{value: &mail}
	o := newOpsWithBoxes(&leaves{}, draft, &box{})
	if got, err := o.SendDraft(ctx); err != nil || got != "sent m@example.com" {
		t.Errorf("SendDraft(Sendable) = %q, %v", got, err)
	}
	if draft.reads != 1 || draft.value != nil {
		t.Errorf("状態を読んだ回数 = %d（1 のはず）、消した後の値 = %v（nil のはず）", draft.reads, draft.value)
	}
	if got, err := o.SendDraft(ctx); err != nil || got != "blank" {
		t.Errorf("SendDraft(Blank) = %q, %v", got, err)
	}
	if draft.reads != 1 {
		t.Errorf("絞り込んだ状態を使わないアームが、状態を読んだ（回数 = %d）", draft.reads)
	}
}

// 型で決まる状態の分類: match の前に読んだ値を、アームのブロックの、どの文でも使う
func TestSubjectStateIsNotReadAgainInBlockArm(t *testing.T) {
	ctx := context.Background()
	held := "t1"
	l, ticket := &leaves{}, &box{value: &held}
	o := newOpsWithBoxes(l, &box{}, ticket)
	if got, err := o.UseTicket(ctx); err != nil || got != "t1" {
		t.Errorf("UseTicket(Held) = %q, %v", got, err)
	}
	if !reflect.DeepEqual(l.shown, []string{"t1"}) || ticket.reads != 1 || ticket.value != nil {
		t.Errorf("shown = %v、状態を読んだ回数 = %d（1 のはず）、消した後の値 = %v", l.shown, ticket.reads, ticket.value)
	}
	if got, err := o.UseTicket(ctx); err != nil || got != "none" {
		t.Errorf("UseTicket(Missing) = %q, %v", got, err)
	}
}

// 絞り込んだ対象を、絞り込む前の型の分類で、もう一度分ける（決定 GO_ADR89）。一つの文が、絞り込んだ並びを二度使う
func TestClassifyNarrowedSubjectAgain(t *testing.T) {
	ctx := context.Background()
	o := newOpsWithBoxes(&leaves{}, &box{}, &box{})
	if got, err := o.Label(ctx, "a@example.com"); err != nil || got != "long mail" {
		t.Errorf("Label(Valid, Long) = %q, %v", got, err)
	}
	if got, err := o.Label(ctx, "x"); err != nil || got != "other" {
		t.Errorf("Label(Invalid) = %q, %v", got, err)
	}
	if got, err := o.Sized(ctx, []string{"a@x"}); err != nil || got != "few" {
		t.Errorf("Sized(Few) = %q, %v", got, err)
	}
	if got, err := o.Sized(ctx, []string{"a@x", "b@x"}); err != nil || got != "lots" {
		t.Errorf("Sized(Lots) = %q, %v", got, err)
	}
	if _, err := o.Sized(ctx, []string{"plain"}); !errors.Is(err, app.Bad{}) {
		t.Errorf("Sized(Mixed) の失敗 = %v", err)
	}
	if got, err := o.Pair(ctx, []string{"a@x", "b@x"}); err != nil || got != 4 {
		t.Errorf("Pair = %d, %v", got, err)
	}
}

// liar は、状態の分類 DraftKind の述語の、宣言と食い違う実装: 値がなくても、Sendable（draft as Email）を返す
type liar struct{}

func (liar) Sendable(context.Context) (bool, error) { return true, nil }
func (liar) Blank(context.Context) (bool, error)    { return false, nil }

// emptyDraft は、値のない、状態の単位 DraftState の実装。効果 clearDraft が動いたことを覚える
type emptyDraft struct{ cleared bool }

func (*emptyDraft) IsEmpty(context.Context) (bool, error) { return true, nil }
func (*emptyDraft) Get(context.Context) (*string, error)  { return nil, nil }
func (d *emptyDraft) ClearDraft(context.Context) error    { d.cleared = true; return nil }

// 述語が、絞り込んだ型に、値の形で当たらない値に、そのケースを返したら、アームの頭で、Go の実行時の例外（panic）で止まる。
// error では返らず、アームの本体の効果（clearDraft）は、動かない（plugins/language/spec/language.hozo の約束
// language.contracts.Base.PredicateMismatch。決定 LANG_ADR145、GO_ADR92）
func TestPredicateMismatchPanics(t *testing.T) {
	draft := &emptyDraft{}
	o := app.New(&leaves{}, stage{}, nil, nil, nil, draft, &box{}, nil, liar{}, &checkout{}, addresses{}, &contacts{}, counts{}, deeps{}, lengths{}, manys{}, maybeManys{}, optsCases{}, replies{}, sizes{}, stocks{})
	var recovered any
	var got string
	var err error
	func() {
		defer func() { recovered = recover() }()
		got, err = o.SendDraft(context.Background())
	}()
	if recovered == nil {
		t.Fatalf("panic しなかった: SendDraft = %q, %v", got, err)
	}
	if m, ok := recovered.(*runtime.PredicateMismatchError); !ok || m.Classify != "app.DraftKind" || m.Case != "Sendable" {
		t.Errorf("panic の値 = %#v（app.DraftKind の Sendable の *runtime.PredicateMismatchError でない）", recovered)
	}
	if draft.cleared {
		t.Error("アームの頭で止まらず、アームの本体の効果 clearDraft が、動いた")
	}
}
