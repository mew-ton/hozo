// 入力 constraints の出力を動かす（plugins/go-valid の要求のテスト（requirements_test.go の behave）が、基底 go の出力と go-valid の出力を書いたモジュールの
// ルートに置いて走らせる）。確かめること（plugins/go-valid/spec/go-valid.hozo）:
//
//   - plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ5 の表の各行の条件（min / max / length / pattern / format）と、違反の Constraint（デコレータの名前）。
//   - 違反がなければ nil、あれば *runtime.ValidationError。違反は、確かめた順にすべて集める（最初の一つで止めない）。
//   - plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ3: 元の scalar の Validate が先、次に自分の制約。Path は ""。
//   - plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ4: フィールドの順に、型の Validate（1）、フィールドの制約（2）。Path はフィールド名を . でつないだもの。
//   - 省略可能（nil は確かめない）、array（Path に添字）、record（キーの辞書順。Path にキー）。
//   - Validate を持たない型には、メソッドがない。入口のパッケージの別名からも、そのまま呼べる。
//   - plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ1: その場で書いた model（union のアーム）は、普通の model。union と exception は Validate を持たない
//     （例外の引数の型が Validate を持つ型でも）。
package behavior

import (
	"errors"
	"reflect"
	"testing"

	"example.com/app/gen/app"
	"example.com/app/gen/split"
	pkgtype "example.com/app/gen/type"
	"github.com/mew-ton/hozo/plugins/go/runtime"
)

type validator interface{ Validate() error }

// violations は、v.Validate() の違反を "<path>: <constraint>" の列にする（Path が空なら constraint だけ）。nil なら空。
func violations(t *testing.T, v validator) []string {
	t.Helper()
	err := v.Validate()
	if err == nil {
		return nil
	}
	var ve *runtime.ValidationError
	if !errors.As(err, &ve) {
		t.Fatalf("%T の Validate が *runtime.ValidationError でない誤りを返した: %v", v, err)
	}
	if len(ve.Violations) == 0 {
		t.Fatalf("%T の Validate が、違反のない *runtime.ValidationError を返した", v)
	}
	out := make([]string, len(ve.Violations))
	for i, x := range ve.Violations {
		out[i] = x.String()
	}
	return out
}

func expect(t *testing.T, v validator, want ...string) {
	t.Helper()
	got := violations(t, v)
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%T(%+v): 違反 = %q, want %q", v, v, got, want)
	}
}

func ptr[T any](v T) *T { return &v }

func TestScalarConstraints(t *testing.T) {
	// min / max（int）: 境界は含む
	expect(t, app.Percent(1))
	expect(t, app.Percent(100))
	expect(t, app.Percent(0), "min")
	expect(t, app.Percent(101), "max")
	// min / max（float）。書かれた順（max、min）に確かめる
	expect(t, app.Ratio(0.5))
	expect(t, app.Ratio(10))
	expect(t, app.Ratio(0.49), "min")
	expect(t, app.Ratio(10.01), "max")
	// length: 文字（コードポイント）の数で数える。片方だけなら、その比較だけ
	expect(t, app.Code("abc"))
	expect(t, app.Code("ab"), "length")
	expect(t, app.Code("あいう"))
	expect(t, app.Short("あいうえお"))
	expect(t, app.Short("あいうえおか"), "length")
	expect(t, app.Short(""))
	// pattern
	expect(t, app.Sku("AB-12"))
	expect(t, app.Sku("ab-12"), "pattern")
	// format
	expect(t, app.Link("https://example.com/a"))
	expect(t, app.Link("/relative"), "format")
	expect(t, app.Uid("123e4567-e89b-12d3-a456-426614174000"))
	expect(t, app.Uid("123"), "format")
	expect(t, app.Stamp("2024-01-02T03:04:05Z"))
	expect(t, app.Stamp("2024-01-02"), "format")
	expect(t, pkgtype.Email("a@example.com"))
	expect(t, pkgtype.Email("nobody"), "format")
	// 名前付きデコレータを通した制約
	expect(t, app.Count(1))
	expect(t, app.Count(0), "min")
}

func TestScalarBase(t *testing.T) {
	// 元の scalar の制約だけ
	expect(t, app.Tiny("ok"))
	expect(t, app.Tiny("toolong"), "length")
	// 元の scalar が先、次に自分の制約
	expect(t, app.TinyCode("abc"))
	expect(t, app.TinyCode("a"), "length")
	expect(t, app.TinyCode("toolong"), "length")
	// 別の名前空間の scalar
	expect(t, app.WorkEmail("a@example.com"))
	expect(t, app.WorkEmail("x"), "format")
	expect(t, app.BossEmail("x"), "format")
	expect(t, app.ShortSlug("abc"))
	expect(t, app.ShortSlug("ABC"), "pattern")
	expect(t, app.ShortSlug("abcdefghij"), "length")
	expect(t, app.ShortSlug("ABCDEFGHIJ"), "pattern", "length")
	// pattern の変数の名前が当たっても、それぞれの正規表現で確かめる
	expect(t, app.ItemColor("red"))
	expect(t, app.ItemColor("#00ff00"), "pattern")
}

func validItem() app.Item {
	return app.Item{
		Sku: "AB-1", Name: "pen", Price: 10, Count: 1, Color: "#00ff00", Image: "https://example.com/pen.png",
		Code: "abc", Seller: "s@example.com", From: pkgtype.Address{City: "Tokyo"},
	}
}

func TestModel(t *testing.T) {
	expect(t, validItem())
	// すべての違反を、フィールドの順に集める。型の Validate（1）が、フィールドの制約（2）より先
	expect(t, app.Item{Price: -1, Count: 11, Code: "toolong"},
		"sku: pattern", "name: length", "price: min", "count: max", "color: pattern", "image: format",
		"code: length", "seller: format", "from.city: length")
	bad := validItem()
	bad.Price, bad.Code = 10000, "ab"
	expect(t, bad, "price: max", "code: length")
	// 継承した model は、受け継いだ制約と、足したフィールドの制約を確かめる
	expect(t, app.PublicItem{Sku: "AB-1", Name: "pen", Color: "#00ff00", Image: "https://example.com/", Code: "abc",
		Seller: "s@example.com", From: pkgtype.Address{City: "Tokyo"}, Stock: 0}, "stock: min")
	// 制約に合う値と、零値（初めの値を入れる関数はない。plugins/go/spec/go.hozo の Requirement.GO_REQ4 のplugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ4）
	expect(t, app.Paging{Page: 1, Size: 20, Sort: "id", Link: "https://example.com/"})
	expect(t, app.Paging{}, "page: min", "size: min", "sort: length", "link: format")
	expect(t, app.Drawing{Layer: 0}, "layer: min")
	// その場で書いた model（union のアーム）は、普通の model: フィールドの制約と、フィールドの型の Validate
	expect(t, app.OutcomeFailed{Code: 404, Reason: "gone"})
	failed := validItem()
	failed.Name = ""
	expect(t, app.OutcomeFailed{Code: 200, Item: &failed}, "code: min", "reason: length", "item.name: length")
}

func TestOptional(t *testing.T) {
	// 値がなければ、確かめない
	expect(t, app.Optionals{})
	item := validItem()
	expect(t, app.Optionals{Link: ptr(app.Link("https://example.com/")), Limit: ptr(int64(1)), Nick: ptr("ab"), Item: &item,
		Code: ptr(app.Code("abc")), Address: &pkgtype.Address{City: "Kyoto"}})
	expect(t, app.Optionals{Link: ptr(app.Link("x")), Limit: ptr(int64(0)), Nick: ptr("a"), Item: &app.Item{},
		Code: ptr(app.Code("toolong")), Address: &pkgtype.Address{}},
		"link: format", "limit: min", "nick: length",
		"item.sku: pattern", "item.name: length", "item.color: pattern", "item.image: format", "item.code: length", "item.seller: format", "item.from.city: length",
		"code: length", "address.city: length")
	// 型の Validate と、フィールドの制約の両方
	expect(t, app.Optionals{Code: ptr(app.Code("ab"))}, "code: length")
}

func TestArray(t *testing.T) {
	expect(t, app.Lists{})
	item := validItem()
	expect(t, app.Lists{
		Items: []app.Item{item, {Sku: "AB-1", Name: "", Color: "#00ff00", Image: "https://example.com/", Code: "abc", Seller: "s@example.com", From: pkgtype.Address{City: "x"}}},
		Grid:  [][]app.Percent{{1, 0}, {}, {101}},
		Maybe: []*app.Item{nil, &item, {Name: "x", Color: "#00ff00", Image: "https://example.com/", Code: "abc", Seller: "s@example.com", From: pkgtype.Address{City: "x"}}},
		Later: []app.Uid{"123e4567-e89b-12d3-a456-426614174000", "no"},
		Names: []string{""},
	}, "items[1].name: length", "grid[0][1]: min", "grid[2][0]: max", "maybe[2].sku: pattern", "later[1]: format")
	// 互いを参照する model: 入れ子の Path
	expect(t, app.Tree{Children: []app.Tree{{}, {Leaf: &app.Leaf{Weight: -1, Parent: &app.Tree{Leaf: &app.Leaf{Weight: -2}}}}}},
		"children[1].leaf.weight: min", "children[1].leaf.parent.leaf.weight: min")
}

// TestRecord は、インデックスの model を型に持つフィールド（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ4 の表）。
func TestRecord(t *testing.T) {
	expect(t, app.Maps{})
	item := validItem()
	m := app.Maps{
		ByName: map[string]app.Item{"z": {}, "a": item, "m": {Sku: "AB-1", Color: "#00ff00", Image: "https://example.com/", Code: "abc", Seller: "s@example.com", From: pkgtype.Address{City: "x"}}},
		BySku:  map[app.Sku]app.Percent{"ZZ-1": 0, "AA-1": 101, "MM-1": 50},
		Groups: map[string][]app.Item{"g": {item, {Sku: "AB-1", Name: "n", Color: "#00ff00", Image: "https://example.com/", Code: "abc", Seller: "x", From: pkgtype.Address{City: "x"}}}},
		Pages:  []app.RatiosByName{{"b": 11, "a": 0}, nil},
		Opt:    map[string]*app.Link{"none": nil, "bad": ptr(app.Link("x")), "ok": ptr(app.Link("https://example.com/"))},
		Labels: map[string]string{"": ""},
		// キーは確かめない（Sku の形でないキーがあっても、違反にならない）
		Counts: map[app.Sku]int64{"not a sku": 1},
		// 値が、別のインデックスの model（入れ子）: 外のキー、内のキーの順に、辞書順
		Nested: app.ItemsByGroup{"g2": {"b": {}}, "g1": {"ok": item, "a": {Sku: "AB-1", Color: "#00ff00", Image: "https://example.com/", Code: "abc", Seller: "s@example.com", From: pkgtype.Address{City: "x"}}}},
	}
	want := []string{
		// キーの辞書順
		"byName[m].name: length",
		"byName[z].sku: pattern", "byName[z].name: length", "byName[z].color: pattern", "byName[z].image: format", "byName[z].code: length", "byName[z].seller: format", "byName[z].from.city: length",
		"bySku[AA-1]: max", "bySku[ZZ-1]: min",
		"groups[g][1].seller: format",
		"pages[0][a]: min", "pages[0][b]: max",
		"opt[bad]: format",
		"nested[g1][a].name: length",
		"nested[g2][b].sku: pattern", "nested[g2][b].name: length", "nested[g2][b].color: pattern", "nested[g2][b].image: format", "nested[g2][b].code: length", "nested[g2][b].seller: format", "nested[g2][b].from.city: length",
	}
	// マップの走査の順によらず、いつも同じ順
	for i := 0; i < 20; i++ {
		expect(t, m, want...)
	}
}

func TestNoValidate(t *testing.T) {
	for _, v := range []any{
		app.Plain(""), app.PlainCount(0), app.Free{}, app.Bare{}, app.ShapeLabel{}, pkgtype.Address{}.City,
		// 例外は、引数の型が Validate を持つ型でも、Validate を持たない（引数のない例外も）
		app.Rejected{Code: 0, Item: app.Item{}, Seller: ptr(pkgtype.Email("x")), Others: []app.Item{{}}}, &app.Rejected{}, app.Plainly{},
		// その場で書いた model も、制約がなければ持たない。union のアームを包む型も持たない
		app.OutcomeSkipped{}, app.OutcomeDone{},
	} {
		if _, has := reflect.TypeOf(v).MethodByName("Validate"); has {
			t.Errorf("%T が Validate を持つ", v)
		}
	}
	// union（インターフェース）も持たない
	for _, u := range []reflect.Type{reflect.TypeOf((*app.Outcome)(nil)).Elem(), reflect.TypeOf((*app.Shape)(nil)).Elem()} {
		if _, has := u.MethodByName("Validate"); has {
			t.Errorf("union %s が Validate を持つ", u)
		}
	}
	// 例外の引数の値は、それぞれの型の Validate で、呼ぶ人が確かめられる（例外の値を確かめる者は、いない）
	expect(t, app.Rejected{}.Code, "min")
}

// 内部の op を持つ名前空間: メソッドは内側のパッケージの型に付き、入口の別名から、そのまま呼べる。
func TestEntryAlias(t *testing.T) {
	expect(t, split.Input{Name: "x"})
	expect(t, split.Input{Contact: ptr(pkgtype.Email("x"))}, "name: length", "contact: format")
}

// TestArrayCount は、配列のフィールドに付けた length: 要素の数に掛かり、違反の Constraint は count。要素の文字数の違反
// （要素の型 Tag の length）とは、Constraint も、Path も、違う。要素（1）の後に、数（2）。
func TestArrayCount(t *testing.T) {
	got := violations(t, app.Tagged{Tags: []app.Tag{"ok", "", "toolong", "x"}, Notes: []string{"a", "b", "c"}, Later: []int64{1}})
	want := []string{"tags[1]: length", "tags[2]: length", "tags: count", "notes: count", "later: count"}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("違反 = %v, want %v", got, want)
	}
	if got := violations(t, app.Tagged{Tags: []app.Tag{"a"}, Notes: []string{"", ""}, Later: []int64{1, 2}}); len(got) != 0 {
		t.Errorf("合っている値の違反 = %v", got)
	}
	// 空の配列は、要素の数が 0
	if got, want := violations(t, app.Tagged{Later: []int64{1, 2}}), []string{"tags: count"}; !reflect.DeepEqual(got, want) {
		t.Errorf("空の配列の違反 = %v, want %v", got, want)
	}
}

// TestOptionalArrayCount は、省略可能な配列のフィールドに付けた length（plugins/valid/spec/valid.hozo の Check.Order の optional(T) の行）:
// 値がなければ（nil）確かめず、空の配列（長さ 0 の nil でないスライス）は、要素の数 0 として確かめる。
func TestOptionalArrayCount(t *testing.T) {
	ok := app.Tagged{Tags: []app.Tag{"a"}}
	if got := violations(t, ok); len(got) != 0 {
		t.Errorf("値のない later の違反 = %v（確かめないはず）", got)
	}
	empty := ok
	empty.Later = []int64{}
	if got, want := violations(t, empty), []string{"later: count"}; !reflect.DeepEqual(got, want) {
		t.Errorf("空の later の違反 = %v, want %v", got, want)
	}
}

// TestUnionArms は、union のアームの検証: 値が当たっているアームの Validate を呼ぶ。この名前空間の model、包む型（別の名前空間の
// model、scalar）。制約のないアームと、値のない union は、確かめない。Path に、アームの名前は入らない。
func TestUnionArms(t *testing.T) {
	bad := app.Deal{
		Buyer:  app.Named{},
		Seller: app.PartyAt{Value: pkgtype.Address{}},
		Others: []app.Party{app.PartyMail{Value: "x"}, app.PartyAnon{}, app.PartyRaw{}, nil},
		ByName: app.PartiesByName{"b": app.Named{}, "a": app.PartyMail{Value: "nope"}},
	}
	want := []string{"buyer.name: length", "seller.city: length", "others[0]: format", "byName[a]: format", "byName[b].name: length"}
	if got := violations(t, bad); !reflect.DeepEqual(got, want) {
		t.Errorf("違反 = %v, want %v", got, want)
	}
	good := app.Deal{Buyer: app.Named{Name: "n"}, Others: []app.Party{app.PartyAt{Value: pkgtype.Address{City: "c"}}}}
	if got := violations(t, good); len(got) != 0 {
		t.Errorf("合っている値の違反 = %v", got)
	}
	// 包む型も、Validate を持つ
	if got, want := violations(t, app.PartyMail{Value: "x"}), []string{"format"}; !reflect.DeepEqual(got, want) {
		t.Errorf("包む型の違反 = %v, want %v", got, want)
	}
}
