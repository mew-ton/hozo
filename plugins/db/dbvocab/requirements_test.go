package dbvocab

import (
	"bytes"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/db/internal/spec/dbtest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestRequirements は、語彙のプラグイン db の要求を、仕様から作った口（dbtest.RunRequirements）で走らせる: 語彙 db の、使い方の決まり
// （plugins/db/spec/requirements.hozo の hozo.db.Requirement）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、
// ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	dbtest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。どの要求も、反した仕様を断る要求で、メソッドは、その要求のエラーコードの入力
// （diagnosticFixtures）を走らせる（rejects）。
type requirements struct{}

func (requirements) DB_REQ11(t *testing.T) { rejects(t, "DB_REQ11") }
func (requirements) DB_REQ12(t *testing.T) { rejects(t, "DB_REQ12") }
func (requirements) DB_REQ13(t *testing.T) { rejects(t, "DB_REQ13") }
func (requirements) DB_REQ14(t *testing.T) { rejects(t, "DB_REQ14") }
func (requirements) DB_REQ15(t *testing.T) { rejects(t, "DB_REQ15") }
func (requirements) DB_REQ16(t *testing.T) { rejects(t, "DB_REQ16") }
func (requirements) DB_REQ17(t *testing.T) { rejects(t, "DB_REQ17") }
func (requirements) DB_REQ18(t *testing.T) { rejects(t, "DB_REQ18") }
func (requirements) DB_REQ19(t *testing.T) { rejects(t, "DB_REQ19") }
func (requirements) DB_REQ20(t *testing.T) { rejects(t, "DB_REQ20") }
func (requirements) DB_REQ21(t *testing.T) { rejects(t, "DB_REQ21") }
func (requirements) DB_REQ22(t *testing.T) { rejects(t, "DB_REQ22") }
func (requirements) DB_REQ23(t *testing.T) { rejects(t, "DB_REQ23") }
func (requirements) DB_REQ24(t *testing.T) { rejects(t, "DB_REQ24") }
func (requirements) DB_REQ25(t *testing.T) { rejects(t, "DB_REQ25") }
func (requirements) DB_REQ26(t *testing.T) { rejects(t, "DB_REQ26") }
func (requirements) DB_REQ27(t *testing.T) { rejects(t, "DB_REQ27") }
func (requirements) DB_REQ28(t *testing.T) { rejects(t, "DB_REQ28") }
func (requirements) DB_REQ29(t *testing.T) { rejects(t, "DB_REQ29") }

// diagnosticFixtures は、断られる入力（testdata/<名前>/。その要求だけに反した仕様）と、そのエラーコード。期待は、診断のゴールデン
// testdata/<名前>/expected/errors.txt。入力の名前の数字は、前の ID の番号（plugins/db/spec/requirements.hozo「前の ID」）。
var diagnosticFixtures = []struct{ name, code string }{
	{"db1", CodeElement},      // @db.table の状態の要素の型が、model でないか、インデックスの model
	{"db2", CodeShape},        // @db.table の状態の形が list でない
	{"db3", CodeTable},        // read の reads の状態か、効果の宛先の状態が、同じ名前空間の、表の状態でない
	{"db4", CodeName},         // 列を名指しするものが、表の model のフィールドにない
	{"db5", CodeParams},       // 引数が、デコレータの言うものと合わない
	{"db6", CodeReturns},      // read の結果の型が、デコレータの言うものと合わない
	{"db7", CodeTarget},       // 効果のデコレータが、効果の宛先と合わない
	{"db8", CodeEffect},       // 一つの効果が、効果のデコレータを二つ以上持つ
	{"db9", CodeSingle},       // @db.find の read が、一行に決まらない
	{"db10", CodeUpdate},      // @db.update の表の model が、キーか、キーでない列を持たない
	{"db11", CodeRef},         // @db.ref の指す先が、一つに決まらない
	{"db12", CodeBoth},        // 一つの read が、@db.find と @db.list の両方を持つ
	{"db13", CodeNeither},     // @db.where か @db.latest の付いた read が、@db.find も @db.list も持たない
	{"db14", CodeTwice},       // 一つの read の条件が、同じ列を二度名指ししている
	{"db15", CodeLiteral},     // @db.where のリテラルが、列の型に渡せない
	{"db16", CodeDeleteAll},   // @db.delete の効果が、引数を一つも持たない
	{"db17", CodeRow},         // @db.update の効果の行の遷移の、後のケースが、前のケースの並びにない
	{"db18", CodeConflictOn},  // @db.conflict を付けた効果が、@db.insert も @db.update も持たない
	{"db19", CodeConflictExc}, // @db.conflict の例外が、効果の throws にないか、引数を持つ
}

// requirementsSpec は、このプラグイン自身の要求の仕様（plugins/db/spec/requirements.hozo）。同じディレクトリの語彙のファイル db.hozo は、
// 仕様としては読めない（語彙の名前空間は、仕様からは足せない: RES_REQ8）ので、語彙として読む。
func requirementsSpec(t *testing.T) *ir.Spec {
	t.Helper()
	return hozotest.Spec(t, filepath.Join("..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"db", "design", "language"},
		Sources:      []string{"requirements.hozo"},
	})
}

// TestErrorCodes は、語彙のプラグイン db が返すエラーコードが、仕様（plugins/db/spec/requirements.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、入力（diagnosticFixtures）を一つ持つ。db の例外は、どれも、失敗にする重さ。
// db では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(requirementsSpec(t), "hozo.db") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（db が返すのは、失敗にする診断だけ）", c.Exception)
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

// TestRequirementNumbers は、要求の番号が、語彙 db で一続きであること（plugins/db/spec/requirements.hozo の頭のコメント）: 約束
// （plugins/db/spec/db.hozo の db.contracts.Storage）のケースが、宣言の順に DB_REQ1 から、使い方の決まり（hozo.db.Requirement）のケースが、
// その続き。
func TestRequirementNumbers(t *testing.T) {
	spec := requirementsSpec(t)
	n := 0
	for _, fqn := range []string{"db.contracts.Storage", "hozo.db.Requirement"} {
		c, ok := ir.As[ir.Classify](spec.Program.Lookup(fqn))
		if !ok || len(c.Cases) == 0 {
			t.Fatalf("分類 %s が、ケースを持たない", fqn)
		}
		for _, k := range c.Cases {
			n++
			if want := "DB_REQ" + strconv.Itoa(n); k.Name != want {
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
