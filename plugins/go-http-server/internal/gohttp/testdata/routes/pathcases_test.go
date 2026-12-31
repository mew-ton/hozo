// 入力 routes の、パスの値（@http.path）を持つ入口の、インテグレーションテストの口のケース（httpcases_test.go の続き）。
// 確かめること: 「request の組み立て」の @http.path の行。組み立てた要求を、ハンドラが、もとの入力と同じ値に読む（/ を含む値も）。
package behavior

import (
	"net/http"
	"net/http/httptest"
	"reflect"
	"testing"

	"example.com/app/gen/api"
	"example.com/app/gen/api/apitest"
	"example.com/app/gen/strict"
	"example.com/app/gen/strict/stricttest"
	pkgtype "example.com/app/gen/type"
)

// ---- api.update、api.rename、api.remove: パスの値と、PUT・PATCH・DELETE ----

type updateCases struct{ apiCases }

var updateIn = api.UpdateInput{Id: "a/b c", Version: 3, Item: pen}

func (c apiCases) Update() apitest.UpdateHTTPCases { return updateCases{c} }
func (c updateCases) OK() apitest.UpdateHTTPCase {
	return apitest.UpdateHTTPCase{In: updateIn, Given: c.returns(nil), Then: func(t *testing.T, got pkgtype.Item, _ *httptest.ResponseRecorder, _ *apitest.Fakes) {
		if !reflect.DeepEqual(got, pen) || !reflect.DeepEqual(c.l.update, updateIn) {
			t.Errorf("update = %+v（入力 %+v）", got, c.l.update)
		}
	}}
}

// パスの値を、int に読めない値に手直しする
func (c updateCases) BadRequest() apitest.UpdateHTTPCase {
	return apitest.UpdateHTTPCase{In: updateIn, Given: c.returns(nil), Request: func(r *http.Request) { r.URL.Path, r.URL.RawPath = "/items/a/x", "" },
		Then: func(t *testing.T, _ pkgtype.Item, res *httptest.ResponseRecorder, _ *apitest.Fakes) {
			if want := badRequest("path v: invalid int"); res.Body.String() != want {
				t.Errorf("本文 = %s, want %s", res.Body, want)
			}
			c.notCalled(t)
		}}
}

type renameCases struct{ apiCases }

var renameIn = api.RenameInput{Id: "x", Name: ptr("n")}

func (c apiCases) Rename() apitest.RenameHTTPCases { return renameCases{c} }
func (c renameCases) OK() apitest.RenameHTTPCase {
	return apitest.RenameHTTPCase{In: renameIn, Given: c.returns(nil), Then: func(t *testing.T, _ *httptest.ResponseRecorder, _ *apitest.Fakes) {
		if !reflect.DeepEqual(c.l.rename, renameIn) {
			t.Errorf("入力 = %+v, want %+v", c.l.rename, renameIn)
		}
	}}
}
func (c renameCases) BadRequest() apitest.RenameHTTPCase {
	return apitest.RenameHTTPCase{In: renameIn, Given: c.returns(nil), Request: body(`{"name":1}`)}
}

type removeCases struct{ apiCases }

func (c apiCases) Remove() apitest.RemoveHTTPCases { return removeCases{c} }

// string のパスの値だけ: op を呼ぶ前の失敗のケースは、ない
func (c removeCases) OK() apitest.RemoveHTTPCase {
	return apitest.RemoveHTTPCase{In: api.RemoveInput{Id: "y"}, Given: c.returns(nil), Then: func(t *testing.T, _ *httptest.ResponseRecorder, _ *apitest.Fakes) {
		if c.l.remove.Id != "y" {
			t.Errorf("入力 = %+v", c.l.remove)
		}
	}}
}

// ---- strict.cancel: パスの値の制約。場所は path.<名前> ----

type cancelCases struct{ strictCases }

func (c strictCases) Cancel() stricttest.CancelHTTPCases { return cancelCases{c} }
func (c cancelCases) OK() stricttest.CancelHTTPCase {
	return stricttest.CancelHTTPCase{In: strict.CancelInput{N: 2}}
}
func (c cancelCases) BadRequest() stricttest.CancelHTTPCase {
	return stricttest.CancelHTTPCase{In: strict.CancelInput{N: 0}, Then: func(t *testing.T, res *httptest.ResponseRecorder, _ *stricttest.Fakes) {
		if want := invalid("path.n", "min"); res.Body.String() != want {
			t.Errorf("本文 = %s, want %s", res.Body, want)
		}
	}}
}
