package gobase

import (
	"bytes"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる plugins/go/spec/go.hozo の見出し。
// behavior は、生成したコードを動かすテスト testdata/<名前>/behavior_test.go を持つもの。
var goldenFixtures = []struct {
	name string
	// req は、この入力を、ゴールデンとの比較、go vet、振る舞いのテストまで走らせる、要求のケース（hozo.gobase.Requirement）。
	req string
	// also は、この入力を、ゴールデンとの比較だけ走らせる、ほかの要求のケース。言語の約束 language.contracts.Base のケースは、
	// ケースの名前だけで書く（Targets）。
	also     []string
	covers   string
	behavior bool
}{
	{name: "matchliteral", req: "GO_REQ8", covers: "「match」の、絞り込みが literal の分け方（if <対象>）と、ケースのない側の、分類の誤りの枝", behavior: true},
	{name: "literals", req: "GO_REQ4", covers: "「型」の、リテラルの型の行: 「model」のリテラルの型のフィールド、「union」のリテラルの型のアーム、「値」の、リテラルの型のアームに入れる式とフィールドを読む式、「match」の variant（リテラルの型のアーム）と三つに分ける形（対象が boolean?）、「分類」の、対象が boolean? の literal の確かめ", behavior: true},
	{name: "unknown", req: "GO_REQ4", covers: "「型」の、unknown の行（any）と、「値」の「型をそろえる」の、unknown に入れる行（そのまま、リテラル、並び、T? から unknown?）", behavior: true},
	{name: "json", req: "GO_REQ5", covers: "「JSON の表」: union（決め手、印、リテラルの型のアーム、包む型、JSON から読めないもの）、リテラルの型のフィールドを持つ model、元が日時の核の型の scalar の登録。別の名前空間の型は、その名前空間の出力が登録する"},
	{name: "types", req: "GO_REQ4", also: []string{"GO_REQ1", "GO_REQ14", "Targets"}, covers: "「型」（model、scalar、union、exception、effect）と「コメント」、予約語の名前空間のパッケージ名、op のない名前空間の状態の単位、「分類」の、対象のない分類（何も出さない）"},
	{name: "ambient", req: "GO_REQ4", also: []string{"GO_REQ8"}, covers: "「型」の「scalar」のうち、ambient の型（元のない型の any、ambient の型を元にした型、別の名前空間の ambient の型を元にした型）。ambient の型を返す op と受け取る op、「値」の「型をそろえる」の、二段上の元の型の位置に渡す行、「呼び出し」の失敗の扱いの、ambient の型の零値 nil"},
	{name: "names", req: "GO_REQ3", also: []string{"GO_REQ13"}, covers: "「名前」の局所の名前、「パッケージと import パス」の import の名前、「New」の引数の名前、「別の名前空間の op」"},
	{name: "pkgnames", req: "GO_REQ2", also: []string{"GO_REQ13"}, covers: "「パッケージと import パス」の import の名前のうち、名前空間のパッケージ名が、基底が決まった名前で使う識別子（ops、ptr、o、ctx、err）や、途中の値（v0、k0）と同じとき。「New」の引数の名前 ops。「内側のフォルダと入口」の、calls の op の口 <Op>Calls の別名"},
	{name: "statements", req: "GO_REQ8", covers: "「呼び出し」「文」の表の各行（空の val、値を入れる文、集める文、for、disjoint を含む）、「match」の x = match と xs collect match、失敗の扱いの零値"},
	{name: "values", req: "GO_REQ8", covers: "「値」の表の各行、「型をそろえる」、「省略可能を通るパス」"},
	{name: "newforms", req: "GO_REQ8", also: []string{"GO_REQ4"}, covers: "「値」の list、coalesce、ambient、caught の行と、受ける側の型が union の match、値を捨てる呼び出しの文。「型」の exception の、形と本体を持つ例外と、作る関数", behavior: true},
	{name: "unionarm", req: "GO_REQ8", covers: "「値」の「union に入れる」（引数、レコードリテラルのフィールド、return、val、値を入れる文、集める文、throw の引数。構造体のアームと、包む型のアーム）", behavior: true},
	{name: "states", req: "GO_REQ7", also: []string{"GO_REQ14", "Targets"}, covers: "「op の置き場」（デコレータが reads と effects を運ぶ葉も Leaves）、「コメント」の Reads / Effects（配線に運ばれたものを含む）、「状態の単位」（read、効果、形で決まる命令）、「呼び出し」の read・効果・直に呼ぶ組み込みの効果、「状態の参照」", behavior: true},
	{name: "bind", req: "GO_REQ8", also: []string{"GO_REQ1", "GO_REQ7", "Targets"}, covers: "「bind で埋まる位置」の 1〜4、「別の名前空間の op」"},
	{name: "matchif", req: "GO_REQ8", covers: "「match」の二つに分ける形（nullable、list、presence）と、アームの本体の組"},
	{name: "matchswitch", req: "GO_REQ8", covers: "「match」の switch の形（variant、述語で決まる分類）と、その「分類の誤りの枝」（型の switch の default:）、else のアーム、「絞り込んだ値」（絞り込んだ型のアームとリテラルのアームが並ぶ match、絞り込んだ対象が左の ?? を含む）、「分類」", behavior: true},
	{name: "mismatch", req: "GO_REQ8", covers: "「絞り込んだ値」の「述語が、宣言と食い違うケースを返したとき」（約束 language.contracts.Base.PredicateMismatch）: アームの頭の確かめの文（対象の Go の型ごと: ポインタ、スライス、map、インターフェース。union のアーム）、アームの本体の効果が動かないこと、確かめの文が、アームの本体だけが使う状態の Get より前にあること、絞り込んだ状態が二つのアームが、状態ごとに、読んで確かめること、絞り込んだ値を使わないアーム。predicate の絞り込みが、省略可能な union を、アームの型に絞り込む式", behavior: true},
	{name: "matchelse", req: "GO_REQ8", also: []string{"Targets"}, covers: "「match」の、残りのケース（対象 as else）を持つ型で決まる分類: 二つに分ける形のもう一方の枝（presence）、残りのアームを並べた case と絞り込んだ値（variant）。「分類」（何も出さない）", behavior: true},
	{name: "matchclosed", req: "GO_REQ8", covers: "「match」の、二つに分ける形の「分類の誤りの枝」（残りのケースを書かない presence の分類）と、else のアーム（受けるケースを名前で並べたアームと同じコード）", behavior: true},
	{name: "rowstate", req: "GO_REQ7", also: []string{"GO_REQ14"}, covers: "「effect」「状態の単位」「コメント」の、行の遷移を持つ効果（メソッドの形は変わらず、コメントに行の遷移の表示。行の引数を絞り込んだ効果は「効果の入口の確かめ」）と、「分類」の、ない側のケース（述語を持たない。判定関数が、値がないことで決める）、「match」の、ない側のケースを as none で書いた presence の分類", behavior: true},
	{name: "throws", req: "GO_REQ8", covers: "「exception」（引数ごとにフィールド一つ）と、「match」のアームの本体の throw E(<値>, …)、例外を投げる効果（「状態の単位」と、単位のメソッドのコメントの throws）", behavior: true},
	{name: "armblock", req: "GO_REQ8", covers: "「match」の「アームの本体」の、ブロックの行（return match、val x = match、文の match。最後が throw のブロック。ブロックの中の、値を返す match。return の式が「返らない」呼び出しのブロックと、どのアームも「返らない」match のブロック。その match の内側のアームがブロックの形を、val x = match、x = match、xs collect match で。決定 LANG_ADR76、GO_ADR23）と、disjoint のアームの中の try（決定 LANG_ADR224）", behavior: true},
	{name: "try", req: "GO_REQ8", covers: "「例外を受ける文」の各行（try のブロックの関数、catch (e)、throw e、throw 例外(値)、空の catch、catch (e by 分類) の型の switch と default、try と catch が入れる val、for の中の try、捨てる並び、入れ子、本体のあるデコレータの try { next(); }）", behavior: true},
	{name: "seams", req: "GO_REQ10", also: []string{"GO_REQ2", "GO_REQ9"}, covers: "「継ぎ目」の各行、「内側のフォルダと入口」", behavior: true},
	{name: "wraps", req: "GO_REQ11", also: []string{"GO_REQ9", "GO_REQ12", "DecoratorTests"}, covers: "「本体のあるデコレータ」の各行（外側のメソッド、包んだ関数の呼び出しの式、値を返す op の result、値の引数、別の名前空間の op と分類の述語、継ぎ目との入れ子、包んだ関数の呼び出しのアームを持つ match の後ろの文、never を返す op）と、「デコレータのテストの口」の、関係ごとの確かめと、「受けるケース」（名前空間 desk: ignores、recovers、halts、引数で渡した例外、残りの引数、ユニオン、同じデコレータを二度、当たる名前、受けた例外が throws にもあるもの、op の例外にない例外）", behavior: true},
	{name: "typespkg", req: "GO_REQ2", also: []string{"GO_REQ13"}, covers: "「型のパッケージ」（関数を持つ名前空間の型を、types/ に置く。定義のパッケージの再公開。別の名前空間は、型のパッケージを import する。型だけの名前空間は、分けない）と、「パッケージと import パス」（互いの型を使う二つの名前空間が、輪にならない）", behavior: true},
	{name: "calls", req: "GO_REQ7", also: []string{"GO_REQ12", "UnitTests"}, covers: "「calls の op」（Leaves のメソッドの口、<Op>Calls と実装の型、ops のメソッド、口のメソッドの形と名前とコメント、別の名前空間の op と組み込みの効果を、配線と同じに数えること）、implicit fn と、デコレータが運ぶ呼び出し（何も出さない）、「単体テストの口」の、calls の op の <Op>Case（Calls と、引数 Calls の Calls_）と、にせものの葉（口を覚えない）、GO_REQ1 の、核の印 extern の付いた op（本体と calls の有無によらず、何も出さない）と、単位の対象でない calls の op（口を取らない葉）", behavior: true},
	{name: "unittest", req: "GO_REQ12", also: []string{"GO_REQ7", "UnitTests"}, covers: "「単体テストの口」（葉の op の結果ごとのケース、当たる結果の名前、Then_、絞り込んだ戻り値の確かめ、分類の判定の例、口を持たないもの）と、「効果の入口の確かめ」（包む型、New が包むこと、別の名前空間の分類の述語）", behavior: true},
}

// runFixtures は、要求のケース req の入力を走らせる: req を持つ入力は、ゴールデンとの比較、go vet、あれば振る舞いのテスト。
// also に req を持つ入力は、ゴールデンとの比較だけ。
func runFixtures(t *testing.T, req string) {
	for _, fx := range goldenFixtures {
		primary := fx.req == req
		if !primary && !slices.Contains(fx.also, req) {
			continue
		}
		t.Run(fx.name, func(t *testing.T) {
			t.Parallel()
			golden(t, fx.name, primary)
			if primary && fx.behavior {
				behave(t, fx.name)
			}
		})
	}
}

// golden は、入力 name の出力がゴールデン testdata/<名前>/expected/ とバイト単位で同じこと、go/format を通した形であること、
// 同じ View から同じバイト列を返すこと（hozo.gobase.Requirement.GO_REQ15）を確かめる。compile なら、生成したコードがコンパイルできる
// （一時のモジュールで go vet を通る）ことも確かめる。
func golden(t *testing.T, name string, compile bool) {
	t.Helper()
	root, files := emitFixture(t, name)
	checkFormatted(t, files)
	compareTree(t, name, files)
	// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
	again, _ := emitViews(t, newRoot(t), loadViews(t, name))
	if len(again) != len(files) {
		t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(files), len(again))
	}
	for p, content := range files {
		if again[p] != content {
			t.Errorf("%s が、二度目の出力で変わった", p)
		}
	}
	if compile {
		writeHandwritten(t, name, root)
		vet(t, root, files)
	}
}

// writeHandwritten は、入力 name の、人が書いて出力先に置くファイル（testdata/<名前>/handwritten/ の下。ambient の値の ambient.go:
// plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」）を、生成したコードのモジュールの、同じ相対パスに置く。なければ、何もしない。
func writeHandwritten(t *testing.T, name, root string) {
	t.Helper()
	dir := filepath.Join("testdata", name, "handwritten")
	if _, err := os.Stat(dir); err != nil {
		return
	}
	err := filepath.WalkDir(dir, func(p string, d os.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		writeFile(t, filepath.Join(root, rel), string(data))
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

// behave は、生成したコードを一時のモジュールで実際に動かす（CONTRIBUTING.md「プラグインの統合テスト」）: 入力 name の
// behavior_test.go を、生成したコードのモジュールのルートに置いて、go test を走らせる。確かめることは、それぞれのファイルの頭。
func behave(t *testing.T, name string) { t.Helper(); behaveOnly(t, name, "") }

// behaveOnly は、入力 name の出力を動かすテスト（testdata/<name>/behavior_test.go）のうち、名前が run（正規表現。空なら、すべて）に
// 合うものを走らせる。
func behaveOnly(t *testing.T, name, run string) {
	t.Helper()
	root, files := emitFixture(t, name)
	writeFiles(t, root, files)
	writeHandwritten(t, name, root)
	test, err := os.ReadFile(filepath.Join("testdata", name, "behavior_test.go"))
	if err != nil {
		t.Fatal(err)
	}
	writeFile(t, filepath.Join(root, "behavior_test.go"), string(test))
	args := []string{"test", "-count=1", "-v"}
	if run != "" {
		args = append(args, "-run", "^("+run+")$")
	}
	out, err := runGo(t, root, append(args, ".")...)
	if err != nil {
		t.Fatalf("生成したコードのテストが落ちた: %v\n%s", err, out)
	}
	if !strings.Contains(out, "--- PASS: Test") {
		t.Fatalf("生成したコードのテストが一つも走らなかった:\n%s", out)
	}
}

// sameNamespaceOtherDir は、同じ名前空間の二つの単位の基底のファイルが、in と単位の継ぎ目が同じなら、import パスに
// 現れる自分のディレクトリを除いて、バイト単位で同じこと（plugins/go/spec/go.hozo の Requirement.GO_REQ15）。
func sameNamespaceOtherDir(t *testing.T) {
	for _, name := range []string{"statements", "seams"} {
		view := loadViews(t, name)[0]
		root := newRoot(t)
		first, diags := emitViews(t, root, []*ir.View{view})
		if len(diags) > 0 {
			t.Fatalf("%s: 診断 %v", name, diags)
		}
		dir := view.Config.Dir
		other := *view
		other.Config.Out, other.Config.Dir = "elsewhere/out", "elsewhere/out"
		second, diags := emitViews(t, root, []*ir.View{&other})
		if len(diags) > 0 {
			t.Fatalf("%s: 診断 %v", name, diags)
		}
		if len(first) != len(second) {
			t.Fatalf("%s: ファイルの数が違う: %d と %d", name, len(first), len(second))
		}
		for p, content := range first {
			moved := "elsewhere/out" + strings.TrimPrefix(p, dir)
			got := strings.ReplaceAll(second[moved], modulePath+"/elsewhere/out", modulePath+"/"+dir)
			if isTestMap(p) { // 対応表は、file のパスの頭の、出力先のディレクトリが違う
				got = strings.ReplaceAll(second[moved], `"file": "elsewhere/out/`, `"file": "`+dir+`/`)
			}
			if got != content {
				t.Errorf("%s: %s が、別の out の出力 %s と違う:\n%s", name, p, moved, firstDiff(content, got))
			}
		}
	}
}

// diagnosticFixtures は、診断を返す入力（testdata/<名前>/。名前の番号は、前の ID のもの: plugins/go/spec/go.hozo「前の ID」）。期待する診断は
// testdata/<名前>/expected/errors.txt（一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
// 走らせるのは、断る要求のテスト（requirements_test.go の GO_REQ16〜GO_REQ24 の rejects）。
var diagnosticFixtures = []struct{ name, code string }{
	{"go2", codeCollision},   // 生成する名前が当たる（条件ごとに名前空間が一つ）
	{"go3", codeImportCycle}, // 出力どうしの import が循環する（輪に入る出力ごとに出る。輪に入らない出力には出ない）
	{"go4", codeInnerDir},    // 内側のフォルダ inner が、子の名前空間 N.inner の出力先と重なる
	{"go5", codeOption},      // [emit.options.go] に、知らないキーがある
	{"go6", codeVariant},     // variant の絞り込みの型と等しい型のアームが、union に二つ以上ある
	{"go7", codeSeamOnBody},  // 単位のトランスパイラが、本体のあるデコレータに、継ぎ目を宣言している
	{"go9", codeLiteralType}, // 宣言が、リテラルの型を、Go の形のない位置に使う
	{"go24", codeNoGoName},   // Go の名前を作る位置の名前が、Go の名前にならない（入力の名前の番号は、要求の番号）
}

// TestErrorCodes は、go が返す、仕様を断るエラーコードが、仕様（plugins/go/spec/go.hozo）の、デコレータ error の付いた例外が指す
// 要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、確かめる入力を一つ持つ（diagnosticFixtures。入力のディレクトリを持たない GO_REQ22 は、noModule。View を手で変える GO_REQ25 は、judgedMatch）。
// go の例外は、どれも、失敗にする重さ。go では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
// 生成器の不具合のコード GO-INTERNAL（codeInternal）は、仕様の誤りではないので、仕様に例外を持たず、ここでは見ない（TestInternal）。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language"},
	})
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.gobase") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（go が返すのは、失敗にする診断だけ）", c.Exception)
		}
		if other, dup := want[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other, c.Exception)
		}
		want[c.Code] = c.Exception
	}
	if len(want) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
	}
	got := map[string]string{codeNoModule: "noModule", codeJudgedMatch: "judgedMatch"}
	for _, fx := range diagnosticFixtures {
		got[fx.code] = fx.name
	}
	for code, input := range got {
		if _, ok := want[code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", input, code)
		}
	}
	for code, exception := range want {
		if _, ok := got[code]; !ok {
			t.Errorf("例外 %s（%s）の入力がない", exception, code)
		}
	}
}

// rejects は、断る要求のテスト（requirements_test.go の GO_REQ16〜GO_REQ24）が呼ぶ: 入力 name が、エラーコード code だけで断られ、
// 診断（コード、位置、メッセージ）がゴールデンと同じで、診断を返した出力がファイルを返さないこと（emitViews が確かめる）。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags := emitViews(t, newRoot(t), loadViews(t, name))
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
	compareTree(t, name, map[string]string{"errors.txt": b.String()})
}

// withoutModule は、view の写しで、基底へのオプション module を持たないもの（Namespaces の、どの出力の設定も）。
func withoutModule(view *ir.View) *ir.View {
	strip := func(c ir.NamespaceConfig) ir.NamespaceConfig {
		options := ir.TranspilerOptions{}
		for name, table := range c.Options {
			if name != c.Base {
				options[name] = table
			}
		}
		c.Options = options
		return c
	}
	v := *view
	v.Config = strip(view.Config)
	v.Namespaces = map[string][]ir.NamespaceConfig{}
	for ns, list := range view.Namespaces {
		for _, c := range list {
			v.Namespaces[ns] = append(v.Namespaces[ns], strip(c))
		}
	}
	return &v
}

// noModule は plugins/go/spec/go.hozo の Requirement.GO_REQ22: オプション module が、書かれていない、文字列でない、空。位置なし。ファイルは返さない。
// メッセージは、hozo.toml の [options.go] に書くことを示す（同じ仕様の、例外 MissingModule の説明）。
func noModule(t *testing.T) {
	view := loadViews(t, "statements")[0]
	for name, value := range map[string]any{"書かれていない": nil, "文字列でない": 1.0, "空": ""} {
		v := withoutModule(view)
		if value != nil {
			v.Config.Options[TranspilerName] = map[string]any{"module": value}
		}
		files, diags := emitViews(t, "", []*ir.View{v})
		if len(files) != 0 || len(diags) != 1 || diags[0].Code != codeNoModule || diags[0].At != nil {
			t.Fatalf("%s: files=%d 診断 = %+v, want %s が一つ（位置なし）", name, len(files), diags, codeNoModule)
		}
		if !strings.Contains(diags[0].Message, "[options.go]") || !strings.Contains(diags[0].Message, "module") {
			t.Errorf("%s: メッセージが、[options.go] の module を示さない: %s", name, diags[0].Message)
		}
	}
}

// judgedMatch は plugins/go/spec/go.hozo の Requirement.GO_REQ25: 例外の本体の match の分類が、述語で決まる分類なら、断る
// （入力は、同じ分類の match が二つ。診断は、例外と分類の組に一つ）。
// 型で決まる分類のままなら、出力する。
func judgedMatch(t *testing.T) {
	view := loadViews(t, "go25")[0]
	if files, diags := emitViews(t, newRoot(t), []*ir.View{view}); len(files) == 0 || len(diags) != 0 {
		t.Fatalf("型で決まる分類: files=%d 診断 = %+v, want 診断なしの出力", len(files), diags)
	}
	for i := range view.Program.Namespaces {
		decls := view.Program.Namespaces[i].Decls
		for j, d := range decls {
			if c, ok := d.(ir.Classify); ok && c.Name == "a.Given" {
				c.DecidedBy = ir.DecidedPredicate
				decls[j] = c
			}
		}
	}
	files, diags := emitViews(t, newRoot(t), []*ir.View{view})
	if len(files) != 0 || len(diags) != 1 || diags[0].Code != codeJudgedMatch || ir.Val(diags[0].At) != "a.Broken" {
		t.Fatalf("述語で決まる分類: files=%d 診断 = %+v, want %s が一つ（位置は a.Broken）", len(files), diags, codeJudgedMatch)
	}
	if !strings.Contains(diags[0].Message, "a.Broken") || !strings.Contains(diags[0].Message, "a.Given") {
		t.Errorf("メッセージが、例外と分類を示さない: %s", diags[0].Message)
	}
}

// unknownKeyBesideModule は plugins/go/spec/go.hozo の Requirement.GO_REQ19: module のほかのキーは、知らないキー（module は、知っているキー）。
func unknownKeyBesideModule(t *testing.T) {
	v := withoutModule(loadViews(t, "statements")[0])
	v.Config.Options[TranspilerName] = map[string]any{"module": "example.com/app", "modul": "x"}
	if _, diags := emitViews(t, "", []*ir.View{v}); len(diags) != 1 || diags[0].Code != codeOption || !strings.Contains(diags[0].Message, "modul") {
		t.Errorf("知らないキー: 診断 = %+v, want %s が一つ", diags, codeOption)
	}
}

// readsNothing は、プラグインが、ファイルも、環境変数も、読まないこと（決定 LANG_ADR60、
// plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「パッケージと import パス」）: go.mod のない、空の作業ディレクトリで、環境変数を空にしても、出力が同じ。
func readsNothing(t *testing.T) {
	views := loadViews(t, "statements")
	want, diags := emitViews(t, "", views)
	if len(diags) != 0 {
		t.Fatalf("診断: %+v", diags)
	}
	t.Chdir(t.TempDir())
	for _, kv := range os.Environ() {
		name, _, _ := strings.Cut(kv, "=")
		t.Setenv(name, "")
		os.Unsetenv(name)
	}
	got, diags := emitViews(t, "", views)
	if len(diags) != 0 || !reflect.DeepEqual(got, want) {
		t.Errorf("作業ディレクトリと環境を変えたら、出力が変わった（診断 %+v）", diags)
	}
}

// TestInternal は GO-INTERNAL: View が欠けている（Program がない、viewer の名前空間が Program にない）。
func TestInternal(t *testing.T) {
	view := loadViews(t, "statements")[0]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "app", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: *(&view.Program)},
	} {
		files, diags := Emit(request(v), nil)
		if len(files) != 0 || len(diags) != 1 || diags[0].Code != codeInternal {
			t.Errorf("%s: files=%d 診断=%+v, want GO-INTERNAL が一つ", name, len(files), diags)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/spec/plugin-protocol.hozo「emit」）。import は持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "statements")[0]
	h := Handler{}
	resp, err := h.Emit(request(view))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) == 0 || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	want, _ := emitViews(t, "", []*ir.View{view})
	for _, f := range resp.Files {
		if want[f.Path] != f.Content {
			t.Errorf("%s が Emit の結果と違う", f.Path)
		}
	}
	// module のない設定: GO_REQ22 を errors で返し、ファイルは返さない
	resp, err = h.Emit(request(withoutModule(view)))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) != 1 || resp.Errors[0].Code != codeNoModule {
		t.Errorf("files=%d errors=%+v, want %s", len(resp.Files), resp.Errors, codeNoModule)
	}
	// ほかのトランスパイラの名前は unsupported
	other := request(view)
	other.Transpiler = "go-other"
	if _, err := h.Emit(other); err == nil {
		t.Error("知らない transpiler で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}

// typesPackageText は「型のパッケージ」の、出力のテキストを、文書から手で書いたものと比べる: 型のパッケージの types.go、
// 定義のパッケージ（内側）の再公開、別の名前空間の型のパッケージを import する行、型だけの名前空間（分けない）。
func typesPackageText(t *testing.T) {
	_, files := emitFixture(t, "typespkg")
	want := map[string]string{
		"gen/carry/types/types.go": `// Code generated by hozoc go 0.0.0-dev; DO NOT EDIT.

package types

// Code は運送会社のコード
type Code string

// Quote は見積もり
type Quote struct {
	Code  Code  ` + "`json:\"code\"`" + `
	Price int64 ` + "`json:\"price\"`" + `
}
`,
		"gen/carry/inner/types.go": `// Code generated by hozoc go 0.0.0-dev; DO NOT EDIT.

package inner

import "example.com/app/gen/carry/types"

// Code は運送会社のコード
type Code = types.Code

// Quote は見積もり
type Quote = types.Quote
`,
		"gen/ship/types/types.go": `// Code generated by hozoc go 0.0.0-dev; DO NOT EDIT.

package types

import carry "example.com/app/gen/carry/types"

// Parcel は荷物
type Parcel struct {
	Weight int64 ` + "`json:\"weight\"`" + `
}

// Label は送り状。運送会社のコードは、carry の scalar
type Label struct {
	Carrier carry.Code ` + "`json:\"carrier\"`" + `
	Id      string     ` + "`json:\"id\"`" + `
}
`,
		"gen/plain/types.go": `// Code generated by hozoc go 0.0.0-dev; DO NOT EDIT.

package plain

import carry "example.com/app/gen/carry/types"

// Note は model plain.Note。
type Note struct {
	Text string     ` + "`json:\"text\"`" + `
	By   carry.Code ` + "`json:\"by\"`" + `
}
`,
	}
	for p, w := range want {
		if files[p] != w {
			t.Errorf("%s が、手で書いたテキストと違う:\n---- got ----\n%s\n---- want ----\n%s", p, files[p], w)
		}
	}
	// 型のパッケージは、関数のパッケージを import しない。関数のパッケージは、相手の、型のパッケージだけを import する
	for p, content := range files {
		inTypes := strings.Contains(p, "/types/")
		for _, line := range strings.Split(content, "\n") {
			if !strings.Contains(line, "\"example.com/app/gen/") {
				continue
			}
			own := strings.HasPrefix(p, "gen/ship/") && strings.Contains(line, "gen/ship") || strings.HasPrefix(p, "gen/carry/") && strings.Contains(line, "gen/carry")
			if inTypes && !strings.HasSuffix(strings.TrimSpace(line), "/types\"") {
				t.Errorf("%s: 型のパッケージが、型のパッケージでないものを import している: %s", p, line)
			}
			if !own && !strings.Contains(p, "test/") && !strings.HasSuffix(strings.TrimSpace(line), "/types\"") {
				t.Errorf("%s: 別の名前空間の、型のパッケージでないものを import している: %s", p, line)
			}
		}
	}
}
