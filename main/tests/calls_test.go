package tests

import (
	"encoding/json"
	"reflect"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// callsCorpus は main/tests/corpus/calls（その README.md に見出し → 構文の対応がある）。
const callsCorpus = "corpus/calls"

// TestCallsCorpusIR は、calls の op、implicit の付いた関数、デコレータの implicit calls、引数のデコレータ、付け先ごとに重ねたデコレータ、op の核の印 @extern、デコレータの核の印 @fakeable
// （決定 LANG_ADR430、LANG_ADR281、LANG_ADR444、LANG_ADR76）が、IR（plugins/language/spec/ir-spec.hozo の版 0.39）に載る形を、
// main/tests/corpus/calls で確かめる。期待は、文書から手で書いた JSON で、宣言の JSON のうち、名指しした項目だけを、項目の順によらず比べる
// （位置 span は、比べない）。サブテストの名前は main/tests/corpus/calls/README.md の「見出し → 構文」の表の見出し。
func TestCallsCorpusIR(t *testing.T) {
	p := loadClean(t, callsCorpus)
	data, err := ir.Marshal(p.Sema.Program)
	if err != nil {
		t.Fatal(err)
	}
	raw := decodeJSON(t, data)

	t.Run("ir.md 版", func(t *testing.T) {
		expectJSON(t, "Program.version", raw["version"], `"0.39"`)
	})

	t.Run("ir.md op の Op.implicit、read の Read.implicit、効果の Effect.implicit", func(t *testing.T) {
		// implicit fn: 本体を持たず、calls / reads / effects は []
		where := programDecl(t, raw, "sql.internal", "sql.internal.where")
		expectKeys(t, where, map[string]string{
			"kind":     `"op"`,
			"implicit": `true`,
			"params":   `[{"name": "column", "type": {"kind": "core", "name": "string"}, "decorators": []}]`,
			"returns":  `{"kind": "ref", "target": "sql.internal.Cond"}`,
			"calls":    `[]`,
			"reads":    `[]`,
			"effects":  `[]`,
			"carried":  `{"reads": [], "effects": [], "calls": []}`,
		})
		expectAbsent(t, where, "sql.internal.where", "body")
		// implicit read fn: state を持たない
		list := programDecl(t, raw, "sql.internal", "sql.internal.list")
		expectKeys(t, list, map[string]string{
			"kind":     `"read"`,
			"implicit": `true`,
			"returns":  `{"kind": "array", "of": {"kind": "core", "name": "unknown"}}`,
			"carried":  `{"calls": []}`,
		})
		expectAbsent(t, list, "sql.internal.list", "state")
		// implicit effect fn: target と writes を持たない
		insert := programDecl(t, raw, "sql.internal", "sql.internal.insert")
		expectKeys(t, insert, map[string]string{
			"kind":     `"effect"`,
			"implicit": `true`,
			"throws":   `[]`,
			"carried":  `{"calls": []}`,
		})
		expectAbsent(t, insert, "sql.internal.insert", "target")
		expectAbsent(t, insert, "sql.internal.insert", "writes")
		// implicit の付かない関数は、implicit が偽（いつも持つ）
		expectKeys(t, programDecl(t, raw, "shop", "shop.priceOf"), map[string]string{"implicit": `false`, "calls": `[]`})
		expectKeys(t, programDecl(t, raw, "shop", "shop.openOrders"), map[string]string{"implicit": `false`})
		expectKeys(t, programDecl(t, raw, "shop", "shop.addOrder"), map[string]string{"implicit": `false`})
	})

	t.Run("ir.md decorator の implicitCalls と targets の param、デコレータの適用（同じ FQN の Decorator）", func(t *testing.T) {
		// 付け先ごとに重ねた sql.where は、同じ FQN の Decorator が二つ、書いた順に並ぶ
		wheres := programDecls(t, raw, "sql", "sql.where")
		if len(wheres) != 2 {
			t.Fatalf("sql.where の Decorator が %d 個（2 個を期待）", len(wheres))
		}
		expectKeys(t, wheres[0], map[string]string{
			"fn":            `false`,
			"targets":       `["read"]`,
			"repeatable":    `true`,
			"fakeable":      `false`,
			"implicitCalls": `[{"kind": "op", "op": "sql.internal.where"}]`,
		})
		expectKeys(t, wheres[1], map[string]string{
			"fn":            `false`,
			"targets":       `["param"]`,
			"repeatable":    `false`,
			"implicitCalls": `[{"kind": "op", "op": "sql.internal.where"}]`,
		})
		// implicit read fn と implicit effect fn は、Callee の read と effect（named）。@fakeable の付いた宣言は fakeable が真（付いていなければ偽）
		expectKeys(t, programDecl(t, raw, "sql", "sql.list"), map[string]string{
			"fakeable":      `true`,
			"implicitCalls": `[{"kind": "read", "read": "sql.internal.list"}]`,
		})
		expectKeys(t, programDecl(t, raw, "sql", "sql.insert"), map[string]string{
			"implicitCalls": `[{"kind": "effect", "effect": {"kind": "named", "effect": "sql.internal.insert"}}]`,
		})
		expectKeys(t, programDecl(t, raw, "sql", "sql.guarded"), map[string]string{
			"fn":            `true`,
			"targets":       `["op"]`,
			"implicitCalls": `[{"kind": "op", "op": "sql.internal.guard"}]`,
		})
		// 付け先 effect fn のデコレータの targets は effect
		expectKeys(t, programDecl(t, raw, "sql", "sql.guardedEffect"), map[string]string{
			"targets":       `["effect"]`,
			"implicitCalls": `[{"kind": "op", "op": "sql.internal.guard"}]`,
		})
	})

	t.Run("ir.md read の Read.carried.calls と OpParam.decorators", func(t *testing.T) {
		// 宣言のデコレータ（書いた順）、引数のデコレータ（引数の順、書いた順）。implicit read fn の相手には、付けた先の Read.state を当てはめる
		expectKeys(t, programDecl(t, raw, "shop", "shop.openOrders"), map[string]string{
			"state": `"shop.orders"`,
			"decorators": `[
				{"decorator": "sql.list", "args": []},
				{"decorator": "sql.where", "args": [
					{"param": "column", "value": {"kind": "literal", "literal": {"kind": "string", "value": "deleted"}}},
					{"param": "value", "value": {"kind": "literal", "literal": {"kind": "boolean", "value": false}}}]}]`,
			"params": `[{"name": "userId", "type": {"kind": "core", "name": "string"}, "decorators": [
				{"decorator": "sql.where", "args": [
					{"param": "column", "value": {"kind": "literal", "literal": {"kind": "string", "value": "user_id"}}}]}]}]`,
			"carried": `{"calls": [
				{"callee": {"kind": "read", "read": "sql.internal.list"}, "from": {"kind": "decl", "index": 0}, "state": "shop.orders"},
				{"callee": {"kind": "op", "op": "sql.internal.where"}, "from": {"kind": "decl", "index": 1}},
				{"callee": {"kind": "op", "op": "sql.internal.where"}, "from": {"kind": "param", "param": "userId", "index": 0}}]}`,
		})
	})

	t.Run("ir.md state / exception / effect の Effect.carried.calls と Effect.throws", func(t *testing.T) {
		// implicit effect fn の相手には、付けた先の Effect.target と Effect.writes を当てはめる。運ばれた implicit fn の例外は Effect.throws に加わる
		expectKeys(t, programDecl(t, raw, "shop", "shop.addOrder"), map[string]string{
			"throws": `["sql.Denied"]`,
			"target": `{"kind": "builtin", "state": "shop.orders", "operation": "post"}`,
			"writes": `["shop.orders"]`,
			"carried": `{"calls": [
				{"callee": {"kind": "effect", "effect": {"kind": "named", "effect": "sql.internal.insert"}}, "from": {"kind": "decl", "index": 0},
				 "target": {"kind": "builtin", "state": "shop.orders", "operation": "post"}, "writes": ["shop.orders"]},
				{"callee": {"kind": "op", "op": "sql.internal.guard"}, "from": {"kind": "decl", "index": 1}}]}`,
		})
	})

	t.Run("ir.md op の Op.calls と Op.carried.calls、check.md 計算 Sig(O, v) の calls の op", func(t *testing.T) {
		// Op.calls は、書いた順。呼ぶ先: 同じ名前空間の op、read、効果（named）、直に書いた組み込みの効果（direct）、別の名前空間の op
		// Sig: F は calls の順の効果、E は相手の例外と、運ばれた implicit calls の相手の例外。rel と succ は、どれも unknown。R は相手が読む状態
		checkout := programDecl(t, raw, "shop", "shop.checkout")
		expectKeys(t, checkout, map[string]string{
			"implicit": `false`,
			"calls": `[
				{"kind": "op", "op": "shop.priceOf"},
				{"kind": "read", "read": "shop.openOrders"},
				{"kind": "effect", "effect": {"kind": "named", "effect": "shop.addOrder"}},
				{"kind": "effect", "effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}},
				{"kind": "op", "op": "billing.charge"}]`,
			"reads":   `[]`,
			"effects": `[]`,
			"params": `[{"name": "order", "type": {"kind": "ref", "target": "shop.Order"}, "decorators": [
				{"decorator": "sql.where", "args": [
					{"param": "column", "value": {"kind": "literal", "literal": {"kind": "string", "value": "id"}}}]}]}]`,
			"carried": `{"reads": [], "effects": [], "calls": [
				{"callee": {"kind": "op", "op": "sql.internal.guard"}, "from": {"kind": "decl", "index": 0}},
				{"callee": {"kind": "op", "op": "sql.internal.where"}, "from": {"kind": "param", "param": "order", "index": 0}}]}`,
			"signature": `{
				"exceptions": ["sql.Denied"],
				"effects": [
					{"kind": "named", "effect": "shop.addOrder"},
					{"kind": "direct", "state": "shop.orders", "operation": "post"}],
				"relations": [
					{"exception": "sql.Denied", "effect": {"kind": "named", "effect": "shop.addOrder"}, "state": "unknown"},
					{"exception": "sql.Denied", "effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "unknown"}],
				"successEffects": [
					{"effect": {"kind": "named", "effect": "shop.addOrder"}, "state": "unknown"},
					{"effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "unknown"}],
				"reads": ["shop.orders"],
				"pure": false}`,
		})
		expectAbsent(t, checkout, "shop.checkout", "body")
		expectAbsent(t, checkout, "shop.checkout", "extern")
	})

	t.Run("ir.md op の Op.extern、check.md 核の印 @extern の付いた op", func(t *testing.T) {
		// 本体も calls も持たない @extern の op: 葉ではなく、節に書いた reads と effects が、読む状態と効果のすべて
		pay := programDecl(t, raw, "shop", "shop.legacyPay")
		expectKeys(t, pay, map[string]string{
			"extern":  `"legacy/pay.go:Pay"`,
			"calls":   `[]`,
			"reads":   `[{"kind": "direct", "state": "shop.orders"}]`,
			"effects": `[{"kind": "direct", "state": "shop.orders", "operation": "post"}]`,
			"signature": `{
				"exceptions": [],
				"effects": [{"kind": "direct", "state": "shop.orders", "operation": "post"}],
				"relations": [],
				"successEffects": [{"effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "kept"}],
				"reads": ["shop.orders"],
				"pure": false}`,
		})
		expectAbsent(t, pay, "shop.legacyPay", "body")
		// 本体を持つ @extern の op（決定 LANG_ADR444）: 節を書かず、読む状態、効果、例外は、本体から計算する（配線の op と同じ）。
		// 効果は辿る順（addOrder、legacyPay の orders.post）、例外は addOrder の Effect.throws、読む状態は legacyPay の R
		place := programDecl(t, raw, "shop", "shop.legacyPlace")
		expectKeys(t, place, map[string]string{
			"extern":   `"legacy/place.go:Place"`,
			"exported": `true`,
			"calls":    `[]`,
			"reads":    `[]`,
			"effects":  `[]`,
			"signature": `{
				"exceptions": ["sql.Denied"],
				"effects": [
					{"kind": "named", "effect": "shop.addOrder"},
					{"kind": "direct", "state": "shop.orders", "operation": "post"}],
				"relations": [
					{"exception": "sql.Denied", "effect": {"kind": "named", "effect": "shop.addOrder"}, "state": "prevented"},
					{"exception": "sql.Denied", "effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "prevented"}],
				"successEffects": [
					{"effect": {"kind": "named", "effect": "shop.addOrder"}, "state": "kept"},
					{"effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "kept"}],
				"reads": ["shop.orders"],
				"pure": false}`,
		})
		if _, ok := place["body"]; !ok {
			t.Errorf("shop.legacyPlace は項目 body を持つはず")
		}
		// calls を持つ @extern の op: デコレータの適用は @extern の前に書く。@extern の op どうしは calls に書ける
		sync := programDecl(t, raw, "shop", "shop.legacySync")
		expectKeys(t, sync, map[string]string{
			"extern":     `"legacy/sync.go:Sync"`,
			"decorators": `[{"decorator": "sql.guarded", "args": []}]`,
			"calls":      `[{"kind": "op", "op": "shop.legacyPay"}, {"kind": "op", "op": "shop.priceOf"}]`,
			"signature": `{
				"exceptions": ["sql.Denied"],
				"effects": [{"kind": "direct", "state": "shop.orders", "operation": "post"}],
				"relations": [
					{"exception": "sql.Denied", "effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "unknown"}],
				"successEffects": [{"effect": {"kind": "direct", "state": "shop.orders", "operation": "post"}, "state": "unknown"}],
				"reads": ["shop.orders"],
				"pure": false}`,
		})
		expectAbsent(t, sync, "shop.legacySync", "body")
	})
}

// programDecls は、IR の JSON（Program）の名前空間 ns の宣言のうち、名前が fqn のものを、並びの順に返す（同じ FQN の Decorator は、いくつもありうる）。
func programDecls(t *testing.T, raw map[string]any, ns, fqn string) []map[string]any {
	t.Helper()
	for _, n := range raw["namespaces"].([]any) {
		m := n.(map[string]any)
		if m["name"] != ns {
			continue
		}
		var out []map[string]any
		for _, d := range m["decls"].([]any) {
			if dm := d.(map[string]any); dm["name"] == fqn {
				out = append(out, dm)
			}
		}
		return out
	}
	t.Fatalf("JSON に名前空間 %s がない", ns)
	return nil
}

// programDecl は、programDecls の、ちょうど一つの宣言。
func programDecl(t *testing.T, raw map[string]any, ns, fqn string) map[string]any {
	t.Helper()
	ds := programDecls(t, raw, ns, fqn)
	if len(ds) != 1 {
		t.Fatalf("JSON の名前空間 %s に、宣言 %s が %d 個（1 個を期待）", ns, fqn, len(ds))
	}
	return ds[0]
}

// expectKeys は、宣言の JSON decl の、項目ごとに、want の JSON と同じ値であることを確かめる（位置 span は、取り除いて比べる）。
func expectKeys(t *testing.T, decl map[string]any, want map[string]string) {
	t.Helper()
	for key, w := range want {
		got, ok := decl[key]
		if !ok {
			t.Errorf("%v に項目 %s がない", decl["name"], key)
			continue
		}
		expectJSON(t, key, got, w)
	}
}

// expectAbsent は、宣言の JSON decl が、項目 key を持たないことを確かめる。
func expectAbsent(t *testing.T, decl map[string]any, name, key string) {
	t.Helper()
	if v, ok := decl[key]; ok {
		t.Errorf("%s は項目 %s を持たないはずが、%s", name, key, show(v))
	}
}

// expectJSON は、JSON を解いた値 got が、JSON の文字列 want と同じ値であることを確かめる（位置 span は、取り除いて比べる）。
func expectJSON(t *testing.T, what string, got any, want string) {
	t.Helper()
	var w any
	if err := json.Unmarshal([]byte(want), &w); err != nil {
		t.Fatalf("%s の期待が JSON でない: %v", what, err)
	}
	got = withoutSpans(got)
	if !reflect.DeepEqual(got, w) {
		gb, _ := json.Marshal(got)
		wb, _ := json.Marshal(w)
		t.Errorf("%s:\n got  %s\n want %s", what, gb, wb)
	}
}

// withoutSpans は、JSON を解いた値から、項目 span を、入れ子まで取り除いたもの。
func withoutSpans(v any) any {
	switch x := v.(type) {
	case map[string]any:
		out := map[string]any{}
		for k, e := range x {
			if k == "span" {
				continue
			}
			out[k] = withoutSpans(e)
		}
		return out
	case []any:
		out := make([]any, len(x))
		for i, e := range x {
			out[i] = withoutSpans(e)
		}
		return out
	}
	return v
}
