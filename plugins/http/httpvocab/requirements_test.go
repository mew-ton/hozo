package httpvocab

import (
	"bytes"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/http/internal/spec/httptest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestRequirements は、語彙のプラグイン http の要求を、仕様から作った口（httptest.RunRequirements）で走らせる: 語彙 http の、使い方の決まり
// （plugins/http/spec/requirements.hozo の hozo.http.Requirement）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、
// ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	httptest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。どの要求も、反した仕様を断る要求で、メソッドは、その要求のエラーコードの入力
// （diagnosticFixtures）を走らせる（rejects）。
type requirements struct{}

func (requirements) HTTP_REQ7(t *testing.T)  { rejects(t, "HTTP_REQ7") }
func (requirements) HTTP_REQ8(t *testing.T)  { rejects(t, "HTTP_REQ8") }
func (requirements) HTTP_REQ9(t *testing.T)  { rejects(t, "HTTP_REQ9") }
func (requirements) HTTP_REQ10(t *testing.T) { rejects(t, "HTTP_REQ10") }
func (requirements) HTTP_REQ11(t *testing.T) { rejects(t, "HTTP_REQ11") }
func (requirements) HTTP_REQ12(t *testing.T) { rejects(t, "HTTP_REQ12") }
func (requirements) HTTP_REQ13(t *testing.T) { rejects(t, "HTTP_REQ13") }
func (requirements) HTTP_REQ14(t *testing.T) { rejects(t, "HTTP_REQ14") }
func (requirements) HTTP_REQ15(t *testing.T) { rejects(t, "HTTP_REQ15") }
func (requirements) HTTP_REQ16(t *testing.T) { rejects(t, "HTTP_REQ16") }
func (requirements) HTTP_REQ17(t *testing.T) { rejects(t, "HTTP_REQ17") }
func (requirements) HTTP_REQ18(t *testing.T) { rejects(t, "HTTP_REQ18") }
func (requirements) HTTP_REQ19(t *testing.T) { rejects(t, "HTTP_REQ19") }
func (requirements) HTTP_REQ20(t *testing.T) { rejects(t, "HTTP_REQ20") }
func (requirements) HTTP_REQ21(t *testing.T) { rejects(t, "HTTP_REQ21") }
func (requirements) HTTP_REQ22(t *testing.T) { rejects(t, "HTTP_REQ22") }
func (requirements) HTTP_REQ23(t *testing.T) { rejects(t, "HTTP_REQ23") }
func (requirements) HTTP_REQ24(t *testing.T) { rejects(t, "HTTP_REQ24") }
func (requirements) HTTP_REQ25(t *testing.T) { rejects(t, "HTTP_REQ25") }
func (requirements) HTTP_REQ26(t *testing.T) { rejects(t, "HTTP_REQ26") }
func (requirements) HTTP_REQ27(t *testing.T) { rejects(t, "HTTP_REQ27") }

// diagnosticFixtures は、断られる入力（testdata/<名前>/。その要求だけに反した仕様）と、そのエラーコード。期待は、診断のゴールデン
// testdata/<名前>/expected/errors.txt。入力の名前の数字は、前の ID の番号（plugins/http/spec/requirements.hozo「前の ID」）。
var diagnosticFixtures = []struct{ name, code string }{
	{"http1", CodeExport},      // 経路のデコレータの付いた op に export がない
	{"http2", CodeParams},      // 経路の op の引数が、0 個でも、フィールドを持つ model 一つでもない
	{"http3", CodePlace},       // 入力の model のフィールドが、場所の七つのデコレータのどれも持たない、または二つ以上持つ
	{"http4", CodeFieldType},   // パスかヘッダかクエリから読むフィールド（全体の形なら、その model のフィールド）の型が受け付けられない
	{"http5", CodeJSON},        // 本文、結果、@http.status を持つ例外の引数の型に、通信に出せない union がある
	{"http6", CodeGetBody},     // @http.get か @http.delete の op の入力が、本文のデコレータ（@http.body、@http.bodyObj）のフィールドを持つ
	{"http7", CodePath},        // パスが / で始まらない、または { か } がパスの中の値 {<名前>} になっていない
	{"http8", CodeDuplicate},   // 一つの名前空間の中に、同じメソッドとパスの経路が二つある
	{"http9", CodeWholeType},   // 全体の形を付けたフィールドの型が、フィールドを持つ model でない
	{"http10", CodeWholeMix},   // 一つの場所に、全体の形が二つ以上ある、または、全体の形と項目の形の両方がある
	{"http11", CodeNoItem},     // @http.required か @http.default の付いたフィールドが、項目の形を持たない
	{"http12", CodeOptional},   // @http.required か @http.default の付いたフィールドの型が、省略可能
	{"http13", CodeBoth},       // 一つのフィールドに、@http.required と @http.default の両方がある
	{"http14", CodeDefault},    // @http.default のリテラルが、フィールドの型に渡せない
	{"http15", CodeConstraint}, // @http.default の値が、フィールドの制約（@valid.*）に合わない
	{"http16", CodeLiteral},    // 本文の項目のフィールドの型が、リテラルの型そのもの（項目を、リテラルの型で読む形を、まだ決めていない）
	{"http17", CodeShapeBoth},  // 一つの例外に、@http.status と @http.badRequest の両方がある
	{"http18", CodeBadStatus},  // @http.badRequest のステータスが、400 から 499 までにない
	{"http19", CodeTemplate},   // @http.badRequest の文言の中の {<名前>} が、例外の、型が string の引数を指していない（括弧の閉じ忘れを含む）
	{"http26", CodeResult},     // 経路の op の結果の型が、JSON にできない
	{"http27", CodePathParam},  // パスの中の値と、@http.path のフィールドが、一対一でない
}

// requirementsSpec は、このプラグイン自身の要求の仕様（plugins/http/spec/requirements.hozo）。同じディレクトリの語彙のファイル http.hozo は、
// 仕様としては読めない（語彙の名前空間は、仕様からは足せない: RES_REQ8）ので、語彙として読む。
func requirementsSpec(t *testing.T) *ir.Spec {
	t.Helper()
	return hozotest.Spec(t, filepath.Join("..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"design", "http", "language"},
		Sources:      []string{"requirements.hozo"},
	})
}

// TestErrorCodes は、語彙のプラグイン http が返すエラーコードが、仕様（plugins/http/spec/requirements.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、入力（diagnosticFixtures）を一つ持つ。http の例外は、どれも、失敗にする重さ。
// http では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(requirementsSpec(t), "hozo.http") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（http が返すのは、失敗にする診断だけ）", c.Exception)
		}
		if other, dup := want[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other, c.Exception)
		}
		want[c.Code] = c.Exception
	}
	if len(want) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
	}
	got := map[string]bool{}
	for _, fx := range diagnosticFixtures {
		got[fx.code] = true
		if _, ok := want[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		}
	}
	for code, exception := range want {
		if !got[code] {
			t.Errorf("例外 %s（%s）の入力がない", exception, code)
		}
	}
}

// TestRequirementNumbers は、要求の番号が、語彙 http で一続きであること（plugins/http/spec/requirements.hozo の頭のコメント）: 約束
// （plugins/http/spec/http.hozo の http.contracts.Wire）のケースが、宣言の順に HTTP_REQ1 から、使い方の決まり（hozo.http.Requirement）のケースが、
// その続き。
func TestRequirementNumbers(t *testing.T) {
	spec := requirementsSpec(t)
	n := 0
	for _, fqn := range []string{"http.contracts.Wire", "hozo.http.Requirement"} {
		c, ok := ir.As[ir.Classify](spec.Program.Lookup(fqn))
		if !ok || len(c.Cases) == 0 {
			t.Fatalf("分類 %s が、ケースを持たない", fqn)
		}
		for _, k := range c.Cases {
			n++
			if want := "HTTP_REQ" + strconv.Itoa(n); k.Name != want {
				t.Errorf("%s の %d 番目のケースの名前 = %s, want %s", fqn, n, k.Name, want)
			}
		}
	}
}

// rejects は、断る要求のテスト（requirements のメソッド）が呼ぶ: エラーコード code の入力（diagnosticFixtures）が、そのコードだけで断られ、
// 診断（コード、位置、メッセージ。返した順）が、ゴールデン testdata/<名前>/expected/errors.txt と同じであること。同じ仕様から、同じ診断を
// 返すこと（決定性）も確かめる。入力が一つもなければ、落とす。
func rejects(t *testing.T, code string) {
	t.Helper()
	ran := false
	for _, fx := range diagnosticFixtures {
		if fx.code != code {
			continue
		}
		ran = true
		t.Run(fx.name, func(t *testing.T) {
			diags := Check(&loadSpec(t, fx.name).Program)
			if len(diags) == 0 {
				t.Fatal("診断がない")
			}
			var b bytes.Buffer
			for _, d := range diags {
				if d.Code != code {
					t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, code, d.Message)
				}
				b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
			}
			path := filepath.Join("testdata", fx.name, "expected", "errors.txt")
			want, err := os.ReadFile(path)
			if err != nil {
				t.Fatal(err)
			}
			if b.String() != string(want) {
				t.Errorf("%s と違う:\n--- 期待\n%s--- 実際\n%s", path, want, b.String())
			}
			if again := Check(&loadSpec(t, fx.name).Program); !reflect.DeepEqual(diags, again) {
				t.Error("二度目の検査で、診断が変わった")
			}
		})
	}
	if !ran {
		t.Fatalf("エラーコード %s の入力（diagnosticFixtures）がない", code)
	}
}
