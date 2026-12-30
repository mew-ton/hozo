// 入力 unknown の出力を動かす（plugins/go-http-server の要求のテスト TestRequirements の HTTP_REQ2（値の JSON）が、基底 go・go-valid・go-http-server の
// 出力を書いたモジュールのルートに置いて走らせる）。確かめること（持ち主は plugins/language/spec/language.hozo の Base.JSON の、unknown の行）:
//
//   - unknown の値は、通信の上では、どんな JSON の値でもよい: オブジェクト、配列、文字列、数、真偽を、読んで、そのまま書く。
//     省略可能、配列、インデックスの model の中でも。
//   - null は、ほかの型と同じに、値がない: `@http.required` の unknown の項目が null なら、読めない request（400）。
package behavior

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"

	"example.com/app/gen/app"
)

// leaves は、葉の op。受け取った入力を覚え、受け取った値を返す。
type leaves struct {
	put  app.PutInput
	echo app.EchoInput
}

func (l *leaves) Put(_ context.Context, in app.PutInput) (app.Envelope, error) {
	l.put = in
	return in.Envelope, nil
}

func (l *leaves) Echo(_ context.Context, in app.EchoInput) (any, error) {
	l.echo = in
	return in.Data, nil
}

func post(h http.Handler, path, body string) *httptest.ResponseRecorder {
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(http.MethodPost, path, strings.NewReader(body)))
	return rec
}

// TestUnknownJSON は、plugins/language/spec/language.hozo の Base.JSON の、unknown の行。
func TestUnknownJSON(t *testing.T) {
	l := &leaves{}
	h := app.NewHandler(app.New(l))

	// model の中の unknown: オブジェクト、配列の要素、インデックスの model の値
	envelope := `{"data":{"k":[1,"a",true]},"extra":"text","items":[1.5,"a",{"x":false}],"options":{"depth":2,"module":"example.com/app"}}`
	rec := post(h, "/envelopes", `{"envelope":`+envelope+`,"data":[1,2],"extra":{"deep":{"deeper":"x"}}}`)
	if rec.Code != 200 {
		t.Fatalf("POST /envelopes: %d %s", rec.Code, rec.Body)
	}
	want := app.Envelope{
		Data:    map[string]any{"k": []any{json.Number("1"), "a", true}},
		Extra:   "text",
		Items:   []any{json.Number("1.5"), "a", map[string]any{"x": false}},
		Options: app.Options{"module": "example.com/app", "depth": json.Number("2")},
	}
	if !reflect.DeepEqual(l.put.Envelope, want) {
		t.Errorf("読んだ Envelope = %#v, want %#v", l.put.Envelope, want)
	}
	if !reflect.DeepEqual(l.put.Data, []any{json.Number("1"), json.Number("2")}) || !reflect.DeepEqual(l.put.Extra, map[string]any{"deep": map[string]any{"deeper": "x"}}) {
		t.Errorf("読んだ data と extra = %#v、%#v", l.put.Data, l.put.Extra)
	}
	// 結果を書く: 持っている値の JSON を、そのまま
	if body := strings.TrimSpace(rec.Body.String()); body != envelope {
		t.Errorf("結果の JSON = %s, want %s", body, envelope)
	}

	// 省略可能な unknown は、なければ、キーを省く
	rec = post(h, "/envelopes", `{"envelope":{"data":1,"items":[],"options":{}},"data":"x"}`)
	if body := strings.TrimSpace(rec.Body.String()); rec.Code != 200 || body != `{"data":1,"items":[],"options":{}}` {
		t.Errorf("extra のない結果 = %d %s", rec.Code, body)
	}
	if l.put.Extra != nil || l.put.Envelope.Extra != nil {
		t.Errorf("なかった extra = %#v、%#v, want nil", l.put.Extra, l.put.Envelope.Extra)
	}

	// 結果そのものが unknown: 文字列、数、真偽、配列、オブジェクトを、そのまま。数は、json.Number で読むので、倍精度が正確に
	// 持てない整数（2^53 を超える）も、変わらない（plugins/go/spec/go.hozo の Requirement.GO_REQ5。決定 GO_ADR64）
	for _, value := range []string{`"text"`, `1.5`, `true`, `[1,"a"]`, `{"k":{"n":1}}`, `9007199254740993`, `{"k":[9007199254740993]}`} {
		rec := post(h, "/echo", `{"data":`+value+`}`)
		if body := strings.TrimSpace(rec.Body.String()); rec.Code != 200 || body != value {
			t.Errorf("POST /echo %s = %d %s, want 200 %s", value, rec.Code, body, value)
		}
	}

	// null は、値がない: @http.required の unknown の項目が null なら、ない項目と同じに、読めない request
	for _, body := range []string{`{"data":null}`, `{}`} {
		if rec := post(h, "/echo", body); rec.Code != 400 {
			t.Errorf("POST /echo %s = %d %s, want 400", body, rec.Code, rec.Body)
		}
	}
}
