package validvocab

import (
	"bytes"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/internal/spec/validtest"
)

// TestRequirements は、語彙のプラグイン valid の要求を、仕様から作った口（validtest.RunRequirements）で走らせる: 語彙 valid の、使い方の決まり
// （plugins/valid/spec/requirements.hozo の hozo.valid.Requirement）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、
// ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	validtest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。どの要求も、反した仕様を断る要求で、メソッドは、その要求のエラーコードの入力
// （diagnosticFixtures）を走らせる（rejects）。
type requirements struct{}

func (requirements) VALID_REQ3(t *testing.T) { rejects(t, "VALID_REQ3") }
func (requirements) VALID_REQ4(t *testing.T) { rejects(t, "VALID_REQ4") }
func (requirements) VALID_REQ5(t *testing.T) { rejects(t, "VALID_REQ5") }
func (requirements) VALID_REQ6(t *testing.T) { rejects(t, "VALID_REQ6") }

// diagnosticFixtures は、断られる入力（testdata/<名前>/。その要求だけに反した仕様）と、そのエラーコード。期待は、診断のゴールデン
// testdata/<名前>/expected/errors.txt。入力の名前の数字は、前の ID の番号（plugins/valid/spec/requirements.hozo「前の ID」）。
var diagnosticFixtures = []struct{ name, code string }{
	{"valid1", CodeTarget},   // 制約が、付けた先に合わない
	{"valid2", CodeArgument}, // 制約の引数が、足りないか、先に合わない
	{"valid3", CodePattern},  // pattern の regex を、RE2 で解釈できない
	{"valid4", CodeFormat},   // format の name が、四つの形式のどれでもない
}

// requirementsSpec は、このプラグイン自身の要求の仕様（plugins/valid/spec/requirements.hozo）。同じディレクトリの語彙のファイル valid.hozo は、
// 仕様としては読めない（語彙の名前空間は、仕様からは足せない: RES_REQ8）ので、語彙として読む。
func requirementsSpec(t *testing.T) *ir.Spec {
	t.Helper()
	return hozotest.Spec(t, filepath.Join("..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"design", "language", "valid"},
		Sources:      []string{"requirements.hozo"},
	})
}

// TestErrorCodes は、語彙のプラグイン valid が返すエラーコードが、仕様（plugins/valid/spec/requirements.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、入力（diagnosticFixtures）を一つ持つ。valid の例外は、どれも、失敗にする重さ。
// valid では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(requirementsSpec(t), "hozo.valid") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（valid が返すのは、失敗にする診断だけ）", c.Exception)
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

// TestRequirementNumbers は、要求の番号が、語彙 valid で一続きであること（plugins/valid/spec/requirements.hozo の頭のコメント）: 約束
// （plugins/valid/spec/valid.hozo の valid.contracts.Constraint）のケースが、宣言の順に VALID_REQ1 から、使い方の決まり（hozo.valid.Requirement）のケースが、
// その続き。
func TestRequirementNumbers(t *testing.T) {
	spec := requirementsSpec(t)
	n := 0
	for _, fqn := range []string{"valid.contracts.Constraint", "hozo.valid.Requirement"} {
		c, ok := ir.As[ir.Classify](spec.Program.Lookup(fqn))
		if !ok || len(c.Cases) == 0 {
			t.Fatalf("分類 %s が、ケースを持たない", fqn)
		}
		for _, k := range c.Cases {
			n++
			if want := "VALID_REQ" + strconv.Itoa(n); k.Name != want {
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
