package rustbase

import (
	"bytes"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる plugins/rust/spec/rust.hozo の見出し。
var goldenFixtures = []struct {
	name string
	// req は、この入力を、ゴールデンとの比較と、コンパイル（compileCrate）まで走らせる、要求のケース（hozo.rustbase.Requirement）。
	req string
	// also は、この入力を、ゴールデンとの比較だけ走らせる、ほかの要求のケース。言語の約束 language.contracts.Base のケースは、
	// ケースの名前だけで書く（Targets）。
	also []string
	// sourceDir は、入力の hozo.toml の、オプション source_dir（書いていなければ、既定の src）。
	sourceDir string
	covers    string
	// behavior は、生成したコードを動かすテスト testdata/<名前>/behavior.rs を持つもの。入力が、人が書くファイル（相乗りのモジュールの
	// 代わりのファイルと、ambient の型を書く、クレートのルートのファイル lib.rs。testdata/<名前>/piggyback/ の下に、クレートのルートからの
	// パスで）を持てば、それも、クレートに足す。
	behavior bool
	// crates は、出力を、二つ以上のクレートのワークスペースに組む入力の、クレート（sourceDir の代わり）。Cargo.lock は、
	// testdata/<名前>/Cargo.lock（人が書く）。
	crates []rusttest.Crate
	// root は、crates を持つ入力のうち、設定 projects で、別のプロジェクトを読むものの、ワークスペースの中での、自分のルート
	// （出力のパスの前に付ける）。others は、読む相手のプロジェクトの入力（testdata/<名前>/）と、そのルート: 相手の出力も、同じ
	// ワークスペースに組む（ゴールデンとは、比べない）。
	root   string
	others map[string]string
}{
	{name: "types", req: "RUST_REQ4", also: []string{"RUST_REQ1", "RUST_REQ2", "RUST_REQ3", "RUST_REQ5", "RUST_REQ14", "Targets"}, sourceDir: "src",
		covers: "「型」（model、scalar、exception、effect）と「JSON の読み書き」の impl、「名前」（型の形、関数の形、定数の形、予約語）、「コメント」、「モジュールとパス」（別の名前空間の型の完全なパス、既定の source_dir）、op のない名前空間の状態の単位", behavior: true},
	{name: "ambient", req: "RUST_REQ4", also: []string{"RUST_REQ8", "RUST_REQ14"}, sourceDir: "src",
		covers: "「型」の「ambient の型」（人の型の置き場 crate::ambient::<N のパス> の出し直しと、Clone と From を確かめる const _。元のない型、ambient の型を元にした型、別の名前空間の ambient の型を元にした型。JSON の読み書き、確かめる口、下書きは、出さない）、「配線の本体」の「型をそろえる」の、ambient の型を元の型に渡す行（return と、呼び出しの引数）と、それを array と optional の行で要素と中身に当てるもの（AnchorElement[] を Element[] に、AnchorElement? を Element? に）、「コメント」の、ambient の型の種類", behavior: true},
	{name: "unions", req: "RUST_REQ5", also: []string{"RUST_REQ4"}, sourceDir: "src",
		covers: "「型」の「union」（決め手、印、リテラルの型のアーム、JSON から読めない union、別の名前空間とその場で書いた model のアーム）、「model」のインデックスの model とリテラルの型のフィールドとフィールドのない model、「型の輪」（Option<Box<…>> と、ヴァリアントの Box<…>）と、それらの「JSON の読み書き」の impl", behavior: true},
	{name: "states", req: "RUST_REQ7", also: []string{"RUST_REQ1", "RUST_REQ6", "RUST_REQ8", "RUST_REQ9", "RUST_REQ14", "Targets"}, sourceDir: ".",
		covers: "「状態の単位」（list、nullable、single の、形で決まる問い合わせ。read と効果）、「Ops」「Impl」、「op の形」、「配線の本体」（呼び出しの文、return の呼び出し、読まない引数、渡されない省略可能な引数、同じ名前空間の op の呼び出し）、「デコレータ」（適用は、何も出さない）、source_dir がプロジェクトのルート", behavior: true},
	{name: "statements", req: "RUST_REQ8", also: []string{"RUST_REQ7", "RUST_REQ14"}, sourceDir: "src",
		covers: "「配線の本体」の「文」（val、空の val、値を入れる文、集める文、return、for、disjoint、「返らない」呼び出し、読まれていない val）、「呼び出し」（別の名前空間の op、直に呼ぶ組み込みの効果、型をそろえる return）、「状態の参照」（文ごとに読む、名前の当たる引数）、「別の名前空間の op」（<M>Ops と Impl の引数）、「状態の単位」の、形で決まる命令（post、put、delete）", behavior: true},
	{name: "values", req: "RUST_REQ8", also: []string{"RUST_REQ4"}, sourceDir: "src",
		covers: "「配線の本体」の「値」（名前、パス、none、リテラル、レコード、並び、coalesce）、「型をそろえる」（T を T? に、scalar を元の型に、省略可能どうし、array の要素、型の輪の中の位置）、「union に入れる」、「リテラルの型のフィールド」、「省略可能を通るパス」、状態の値のパス、「名前」の、途中の値の名前、別の名前空間の型（完全なパス）、整数のリテラルの型の値を float に、リテラルの型のフィールドだけを読む状態", behavior: true},
	{name: "matches", req: "RUST_REQ8", also: []string{"RUST_REQ14"}, sourceDir: "src",
		covers: "「配線の本体」の「match」のうち、標準の分類（nullable、list）と、型で決まる分類（presence、variant、literal、状態の分類）の「分け方」、分類の誤りのアーム、「絞り込んだ値」（束ねる名前、リテラルの型のアーム、Box の中の値を束ねた名前）、「アームの本体」（呼び出し、「返らない」呼び出し、値、none、throw、ブロック）、使われ方（val、値を入れる文、集める文、return、文、どのアームも返らない match）、名前でもパスでもない対象と、省略可能を通るパスの対象、「状態の参照」の、match の対象の状態と、アームの本体だけが使う状態、読んだ値の名前が、アームの中の val を避けること", behavior: true},
	{name: "try", req: "RUST_REQ8", also: []string{"RUST_REQ14"}, sourceDir: "src",
		covers: "「配線の本体」の「例外を受ける文」（try のブロックのクロージャ、catch のブロックと、仕様の例外でない失敗の素通し、throw e、空の catch、throw 例外、外の val を返すクロージャ: 一つ、二つ、catch が「返らない」、抜けた後に済んでいない val、読まれていない外の変数: どこも読まない val、catch のブロックだけが読む val、try と catch のブロックの中だけで読む val、集める先、for の中の try、入れ子の try、try の中の disjoint、受けた例外の名前を飛ばす v<n>、予約語の、受けた例外の名前）、「受けた例外の match」（残りのケースを持つ分類と、持たない分類、none のアームと else のアーム、値を返す match、宣言と違う順に書いたアーム、残りのケースとほかのケースを受けるアーム、すべてのケースを受けるアーム一つ）、「受けた例外の値」（でありうる例外が一つ、二つ、throw の引数、リテラルの型のフィールド、状態と一緒に読む文）、「状態の参照」の、読んだ値の名前が、受けた例外の名前を避けること（catch のブロックの文が読む状態、match の前に読む状態）", behavior: true},
	{name: "predicates", req: "RUST_REQ8", also: []string{"RUST_REQ7", "RUST_REQ14"}, sourceDir: "src",
		covers: "「配線の本体」の「match」のうち、述語で決まる分類（値の分類、op の分類、状態の分類、別の名前空間の分類）の「分け方」、「絞り込んだ値」の「述語で決まる分類のアームの絞り込み」（let … else、Some とヴァリアントのパターン、当たらない場合のないパターン、scalar に絞り込む、リテラルの型、使わない対象、状態の分類のアームが読む状態、対象の状態が二つの分類、Box の中の値を束ねた名前、Option<Box<Union>> の対象の .as_deref()、絞り込んだ型のアームとリテラルのアームが並ぶ match、絞り込んだ対象が左の ??）、省略可能を通るパスの対象、対象を先に受ける let（Box の有無、名前でもパスでもない対象）、「Impl」の、配線の match が使う分類の述語の引数", behavior: true},
	{name: "leaves", req: "RUST_REQ6", also: []string{"RUST_REQ1", "RUST_REQ7", "RUST_REQ14", "Targets"}, sourceDir: "src",
		covers: "「op の置き場」（葉と、単位の対象でない配線は Leaves。never を返す op は、生成した本体）、「Leaves」、「Impl」（引数 leaves、葉を呼ぶメソッド、名前の当たる引数の _）、「op の形」の never（std::convert::Infallible）、「コメント」の「Impl のメソッド」", behavior: true},
	{name: "classify", req: "RUST_REQ7", also: []string{"RUST_REQ1", "RUST_REQ2", "RUST_REQ14", "Targets"}, sourceDir: "src",
		covers: "「分類」（述語で決まる値の分類、op の分類、状態の分類: enum、name、述語の trait、判定の関数、ケースの結果の式、ない側のケース）、「状態の単位」（述語で決まる状態の分類の単位、効果の宛先の単位）、「コメント」（遷移と、行の遷移と、絞り込んだ引数の表示）、classify.rs と mod.rs", behavior: true},
	{name: "checked", req: "RUST_REQ7", also: []string{"RUST_REQ14"}, sourceDir: "src",
		covers: "「効果の入口の確かめ」（包む型 Checked<状態>State と、その impl。ケースを二つ言う引数、すべてのケースを言う引数、確かめる引数を二つ持つ効果、別の名前空間の分類、対象の型が optional の分類と、その中が、型の引数を持つ型のもの、状態の分類の単位）、「Impl」（分類の述語の引数と、new が単位を包むこと）", behavior: true},
	{name: "seams", req: "RUST_REQ10", also: []string{"RUST_REQ2", "RUST_REQ3", "RUST_REQ7", "RUST_REQ14"}, sourceDir: "src",
		covers: "「継ぎ目」（Seams、外側と中身の二層: 配線、never を返す op、葉。二つの継ぎ目の入れ子、body と当たる引数の名前、内部の op の外側のコメント、継ぎ目を宣言したトランスパイラを並べない単位）、「Impl」の引数 seams と、状態 seams と当たるときの seams_、mod.rs の相乗りのモジュール", behavior: true},
	{name: "calls", req: "RUST_REQ7", also: []string{"RUST_REQ6", "RUST_REQ12", "RUST_REQ13", "UnitTests", "Targets"}, sourceDir: "src",
		covers: "「calls の op」（Leaves のメソッドの口 calls: &dyn <Op>Calls、trait <Op>Calls と impl <Op>Calls for Impl、Impl のメソッド、口のメソッドの形と名前とコメント、別の名前空間の op と組み込みの効果を、配線と同じに数えること）、implicit fn と、デコレータが運ぶ呼び出し（何も出さない）、「単体テストの口」の、calls の op の <Op>Case（calls: Box<dyn …>）、にせものの葉（口を覚えない）、RUST_REQ1 の、核の印 extern の付いた op（本体と calls の有無によらず、何も出さない）と、単位の対象でない calls の op（口を取らない葉）", behavior: true},
	{name: "testkit", req: "RUST_REQ12", also: []string{"RUST_REQ2", "RUST_REQ13", "UnitTests", "DecoratorTests"}, sourceDir: "src",
		covers: "「テストのモジュール」（mod.rs の段、完全なパス）、「葉の op」（結果、名前の当たる例外、引数 then、戻り値を絞り込んだ葉と、対象が optional の分類）、「分類の判定」（値の分類、ない側のケース、op の分類）、「継ぎ目のテストの口」（prevents と keeps、受けるケースの recovers と ignores、<Op>Call を持たない op、引数を持つ例外の値、never を返す op の継ぎ目）、「テストの対応表」、「にせもの」（葉、状態の単位、分類の述語、別の名前空間、継ぎ目）と Fakes と new_ops、相乗りのモジュールから testkit を引く", behavior: true},
	{name: "validate", req: "RUST_REQ4", also: []string{"RUST_REQ2"}, sourceDir: "src",
		covers: "「確かめる口」（埋める相乗りがない単位と、language_options に validate を書かない相乗り、埋める相乗りが一つ、二つ（transpilers の順に違反をつなげる）。scalar、model、union）、mod.rs の相乗りのモジュール", behavior: true},
	{name: "digits", req: "RUST_REQ3", also: []string{"RUST_REQ14"}, sourceDir: "src",
		covers: "「名前」の「数字で始まる識別子」（型、フィールド、引数、op、葉、val、for の変数、状態の単位と、入口の確かめを持つ単位を包む型、効果のメソッドと定数、分類の enum と述語の trait と判定の関数、ケース、union のアーム。継ぎ目を持つ op の中身のメソッドは、入力 seams の desk）", behavior: true},
	{name: "nested", req: "RUST_REQ2", also: []string{"RUST_REQ1"}, sourceDir: "gen",
		covers: "「mod.rs」（子孫の名前空間の段: ファイルを指す pub mod と、間のディレクトリの pub mod { … }。同じ単位が出力する名前空間を挟む子孫は、宣言しない）、状態を持たない名前空間の Impl（new は、引数なし）、in が絞るのは op だけ"},
	{name: "crates", req: "RUST_REQ2",
		covers: "「モジュールとパス」の、別のクレートの型（source_dir の違う型の置き場を、その単位のオプション crate で始まるパスで指す: model のフィールド、op の引数と戻り値、clone、別の名前空間の分類の判定の関数と enum と述語の trait）",
		crates: []rusttest.Crate{
			{Dir: "crates/app", Package: "app", SourceDir: "crates/app/src", Dependencies: []string{`hozo-common = { path = "../common" }`}},
			{Dir: "crates/common", Package: "hozo-common", SourceDir: "crates/common/src"},
		}},
	{name: "projects/app", req: "RUST_REQ2",
		covers: "「モジュールとパス」の、別のプロジェクトから読んだ宣言（相手の単位の出力のパスで指す: model のフィールド、op の引数と戻り値、相手の分類の判定の関数と enum と述語の trait、効果の入口の確かめ、葉の戻り値を絞り込む分類、じかに読んでいない相手の型。相手の op は、口 <M>Ops。相手の宣言は、出力しない）",
		root:   "app", others: map[string]string{"projects/common": "common", "projects/base": "base"},
		crates: []rusttest.Crate{
			{Dir: "app", Package: "app", SourceDir: "app/src", Dependencies: []string{`hozo-base = { path = "../base" }`, `hozo-common = { path = "../common" }`}},
			{Dir: "base", Package: "hozo-base", SourceDir: "base/src"},
			{Dir: "common", Package: "hozo-common", SourceDir: "common/src", Dependencies: []string{`hozo-base = { path = "../base" }`}},
		}},
	{name: "owners/app", req: "RUST_REQ2",
		covers: "「モジュールとパス」の、語彙の持ち主の単位の出力（読む側に単位のない語彙の名前空間の型を、持ち主のプロジェクトの単位の出力のパスで指す: model のフィールド、op の引数と戻り値、型をそろえる clone、持ち主の分類の判定の関数と enum と述語の trait。語彙の宣言は、出力しない）",
		root:   "app", others: map[string]string{"owners/plugins/common": "plugins/common"},
		crates: []rusttest.Crate{
			{Dir: "app", Package: "app", SourceDir: "app/src", Dependencies: []string{`hozo-common = { path = "../plugins/common" }`}},
			{Dir: "plugins/common", Package: "hozo-common", SourceDir: "plugins/common/src"},
		}},
}

// runFixtures は、要求のケース req の入力を走らせる: req を持つ入力は、ゴールデンとの比較と、コンパイルと、あれば振る舞いのテスト。
// also に req を持つ入力は、ゴールデンとの比較だけ。
func runFixtures(t *testing.T, req string) {
	for _, fx := range goldenFixtures {
		primary := fx.req == req
		if !primary && !slices.Contains(fx.also, req) {
			continue
		}
		t.Run(fx.name, func(t *testing.T) {
			files := golden(t, fx.name)
			if !primary {
				return
			}
			args, extra := []string{"check", "--locked"}, map[string]string{}
			if fx.behavior {
				test, err := os.ReadFile(filepath.Join("testdata", fx.name, "behavior.rs"))
				if err != nil {
					t.Fatal(err)
				}
				args, extra = []string{"test", "--locked"}, map[string]string{"tests/behavior.rs": string(test)}
				for p, content := range readTree(t, filepath.Join("testdata", fx.name, "piggyback")) {
					extra[p] = content
				}
			}
			if fx.crates != nil {
				lock, err := os.ReadFile(filepath.Join("testdata", fx.name, "Cargo.lock"))
				if err != nil {
					t.Fatal(err)
				}
				if fx.root != "" {
					own := files
					files = map[string]string{}
					for p, content := range own {
						files[path.Join(fx.root, p)] = content
					}
					for other, root := range fx.others {
						for p, content := range emitFixture(t, other) {
							files[path.Join(root, p)] = content
						}
					}
				}
				if out, err := rusttest.Build(t, rusttest.Project{Crates: fx.crates, Files: files, Extra: extra, Lock: string(lock)}, args...); err != nil {
					t.Errorf("生成したコードが cargo %s を通らない: %v\n%s", strings.Join(args, " "), err, out)
				}
				return
			}
			if out, err := compileCrate(t, fx.sourceDir, files, extra, args...); err != nil {
				t.Errorf("生成したコードが cargo %s を通らない: %v\n%s", strings.Join(args, " "), err, out)
			}
		})
	}
}

// behaveOnly は、入力 name の出力を、その入力の振る舞いのテスト（testdata/<名前>/behavior.rs）のうち、名前が tests のものだけで、
// 動かす（ゴールデンとは、比べない: 比べるのは、その入力を持つ要求の口）。一つでも走らなければ、失敗。
func behaveOnly(t *testing.T, name string, tests ...string) {
	t.Helper()
	sourceDir, found := "", false
	for _, fx := range goldenFixtures {
		if fx.name == name && fx.behavior {
			sourceDir, found = fx.sourceDir, true
		}
	}
	if !found {
		t.Fatalf("入力 %s に、振る舞いのテストがない", name)
	}
	files := emitFixture(t, name)
	test, err := os.ReadFile(filepath.Join("testdata", name, "behavior.rs"))
	if err != nil {
		t.Fatal(err)
	}
	extra := map[string]string{"tests/behavior.rs": string(test)}
	for p, content := range readTree(t, filepath.Join("testdata", name, "piggyback")) {
		extra[p] = content
	}
	args := append([]string{"test", "--locked", "--test", "behavior", "--", "--exact"}, tests...)
	out, err := compileCrate(t, sourceDir, files, extra, args...)
	if err != nil {
		t.Fatalf("生成したコードのテストが落ちた（cargo %s）: %v\n%s", strings.Join(args, " "), err, out)
	}
	if want := fmt.Sprintf("test result: ok. %d passed", len(tests)); !strings.Contains(out, want) {
		t.Fatalf("走ったテストの数が、%d でない（名前の違うテストがある）:\n%s", len(tests), out)
	}
}

// golden は、入力 name の出力が、ゴールデン testdata/<名前>/expected/ とバイト単位で同じこと、どの入力にも言える形（checkShape）で
// あること、同じ View から同じバイト列を返すこと（hozo.rustbase.Requirement.RUST_REQ15）を確かめ、出力を返す。
func golden(t *testing.T, name string) map[string]string {
	t.Helper()
	files := emitFixture(t, name)
	checkShape(t, files)
	compareTree(t, name, files)
	again, _ := emitViews(t, loadViews(t, name))
	if len(again) != len(files) {
		t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(files), len(again))
	}
	for p, content := range files {
		if again[p] != content {
			t.Errorf("%s が、二度目の出力で変わった", p)
		}
	}
	return files
}

// diagnosticFixtures は、仕様を断る入力（testdata/<名前>/。期待する診断は expected/errors.txt）と、そのエラーコード。
var diagnosticFixtures = []struct{ name, code string }{
	{"rust16", codeCollision},
	{"rust17", codeModuleName},
	{"rust18", codeOverlap},
	{"rust19", codeOption},
	{"rust20", codeSourceDir},
	{"rust21", codeLiteralType},
	{"rust22", codeNoForm},
	{"rust23", codeNoWord},
}

// TestErrorCodes は、rust が返す、仕様を断るエラーコードが、仕様（plugins/rust/spec/rust.hozo）の、デコレータ error の付いた例外が指す
// 要求のコードと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、確かめる入力を一つ持つ（diagnosticFixtures）。rust の例外は、どれも、失敗にする重さ。
// コード RUST-INTERNAL（codeInternal: 生成器の不具合と、まだ実装していない形）は、仕様の誤りではないので、仕様に例外を持たず、
// ここでは見ない（検査を通る仕様で、「まだ実装していない」の診断になる形は、ない。unimplemented.go の頭のコメント）。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language"},
	})
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.rustbase") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（rust が返すのは、失敗にする診断だけ）", c.Exception)
		}
		if other, dup := want[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other, c.Exception)
		}
		want[c.Code] = c.Exception
	}
	if len(want) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
	}
	got := map[string]string{}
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

// rejects は、断る要求のテスト（requirements_test.go の RUST_REQ16〜RUST_REQ23）が呼ぶ: 入力 name が、エラーコード code
// だけで断られ、診断（コード、位置、メッセージ）がゴールデンと同じで、診断を返した出力がファイルを返さないこと（emitViews が確かめる）。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags := emitViews(t, loadViews(t, name))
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

// TestHandlerRefusesOtherKinds は、基底 rust が、emit と coverage のほかの種類（import）を、持たないと答えること（マニフェストに、
// importer を持たない）。
func TestHandlerRefusesOtherKinds(t *testing.T) {
	if _, err := (Handler{}).Import(nil); err != sdk.ErrUnsupported {
		t.Errorf("Import: %v（sdk.ErrUnsupported のはず）", err)
	}
}
