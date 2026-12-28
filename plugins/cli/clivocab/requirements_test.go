package clivocab

import (
	"bytes"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/cli/internal/spec/clitest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestRequirements は、語彙のプラグイン cli の要求を、仕様から作った口（clitest.RunRequirements）で走らせる: 語彙 cli の、使い方の決まり
// （plugins/cli/spec/requirements.hozo の hozo.cli.Requirement）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、
// ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	clitest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。どの要求も、反した仕様を断る要求で、メソッドは、その要求のエラーコードの入力
// （diagnosticFixtures）を走らせる（rejects）。
type requirements struct{}

func (requirements) CLI_REQ1(t *testing.T)  { rejects(t, CodeParams) }
func (requirements) CLI_REQ2(t *testing.T)  { rejects(t, CodeSource) }
func (requirements) CLI_REQ3(t *testing.T)  { rejects(t, CodeFieldType) }
func (requirements) CLI_REQ4(t *testing.T)  { rejects(t, CodeArrayArg) }
func (requirements) CLI_REQ5(t *testing.T)  { rejects(t, CodeDuplicate) }
func (requirements) CLI_REQ6(t *testing.T)  { rejects(t, CodeExport) }
func (requirements) CLI_REQ7(t *testing.T)  { rejects(t, CodePosition) }
func (requirements) CLI_REQ8(t *testing.T)  { rejects(t, CodeOptional) }
func (requirements) CLI_REQ9(t *testing.T)  { rejects(t, CodeBoth) }
func (requirements) CLI_REQ10(t *testing.T) { rejects(t, CodeDefaultType) }
func (requirements) CLI_REQ24(t *testing.T) { rejects(t, CodeResult) }

// diagnosticFixtures は、断られる入力（testdata/<名前>/。その要求だけに反した仕様）と、そのエラーコード。期待は、診断のゴールデン
// testdata/<名前>/expected/errors.txt。入力の名前の数字は、前の ID の番号（plugins/go-cli/spec/go-cli.hozoの「前の ID」）。
var diagnosticFixtures = []struct{ name, code string }{
	{"cli1", CodeParams},       // @cli.command の op の引数が、0 個でも model 一つでもない
	{"cli2", CodeSource},       // 入力の model のフィールドに値の出どころがない、または @cli.arg と @cli.flag の両方がある
	{"cli3", CodeFieldType},    // フィールドの型が受け付けられない
	{"cli4", CodeArrayArg},     // array の @cli.arg が、いちばん後ろの位置でない
	{"cli5", CodeDuplicate},    // フラグ名かコマンド名の重複
	{"cli6", CodeExport},       // @cli.command の付いた op に export がない
	{"cli10", CodePosition},    // @cli.arg の位置が、1 から、重なりも抜けもなく続いていない
	{"cli11", CodeOptional},    // @cli.required か @cli.default の付いたフィールドの型が、省略可能
	{"cli12", CodeBoth},        // 一つのフィールドに、@cli.required と @cli.default の両方がある
	{"cli13", CodeDefaultType}, // @cli.default のリテラルが、フィールドの型に渡せない
	{"cli24", CodeResult},      // @cli.command の op の結果の型が、JSON にできない
}

// requirementsSpec は、このプラグイン自身の要求の仕様（plugins/cli/spec/requirements.hozo）。同じディレクトリの語彙のファイル cli.hozo は、
// 仕様としては読めない（語彙の名前空間は、仕様からは足せない: RES_REQ8）ので、語彙として読む。
func requirementsSpec(t *testing.T) *ir.Spec {
	t.Helper()
	return hozotest.Spec(t, filepath.Join("..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"cli", "design", "language"},
		Sources:      []string{"requirements.hozo"},
	})
}

// TestErrorCodes は、語彙のプラグイン cli が返すエラーコードが、仕様（plugins/cli/spec/requirements.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、入力（diagnosticFixtures）を一つ持つ。cli の例外は、どれも、失敗にする重さ。
// cli では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(requirementsSpec(t), "hozo.cli") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（cli が返すのは、失敗にする診断だけ）", c.Exception)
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

// TestRequirementNumbers は、要求の番号が、使い方の決まり（hozo.cli.Requirement）のケースの、宣言の順に、CLI_REQ1 から増えること
// （plugins/cli/spec/requirements.hozo の頭のコメント）。約束（plugins/cli/spec/cli.hozo の cli.contracts.Run）のケースは、番号を持たない。
func TestRequirementNumbers(t *testing.T) {
	spec := requirementsSpec(t)
	c, ok := ir.As[ir.Classify](spec.Program.Lookup("hozo.cli.Requirement"))
	if !ok || len(c.Cases) == 0 {
		t.Fatal("分類 hozo.cli.Requirement が、ケースを持たない")
	}
	last := 0
	for i, k := range c.Cases {
		n, err := strconv.Atoi(strings.TrimPrefix(k.Name, "CLI_REQ"))
		if err != nil || n <= last || (i == 0 && n != 1) {
			t.Errorf("hozo.cli.Requirement の %d 番目のケースの名前 = %s, want CLI_REQ と %d より大きい番号（初めは 1）", i+1, k.Name, last)
		}
		last = n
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
