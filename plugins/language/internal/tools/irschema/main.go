// Command irschema は ir パッケージと plugin パッケージの Go の型から
// plugins/language/schema/ir.schema.json（JSON Schema draft 2020-12）を生成する
// （CONTRIBUTING.md「生成するもの」、plugins/language/spec/plugin-requirements.hozo「プラグインの書き方」）。
//
// 構造体のフィールド（名前、省略可能か、型）は reflect で機械的に写す。
// union のアームの一覧、決まった値の集まりの値、印（kind）の値は、仕様から生成した型が登録した表
// （パッケージ runtime の JSONUnionOf、JSONConstsOf。plugins/language/spec/ir.hozo から）を読む: 手で持つ表は、ない。
// 手で持つのは、要求の protocol / direction の定数（overrides）と、$defs の説明（descriptions）だけ。
// 表に登録のない interface が現れたら、生成は失敗する。
//
// 使い方（plugins/language で）: go run ./internal/tools/irschema -o schema/ir.schema.json
// （schema/generate.go の go:generate が同じことをする）。
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"reflect"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/runtime"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

func main() {
	out := flag.String("o", "", "書き出す先。省略すれば標準出力")
	flag.Parse()
	b, err := Generate()
	if err != nil {
		fmt.Fprintln(os.Stderr, "irschema:", err)
		os.Exit(1)
	}
	if *out == "" {
		os.Stdout.Write(b)
		return
	}
	if err := os.WriteFile(*out, b, 0o644); err != nil {
		fmt.Fprintln(os.Stderr, "irschema:", err)
		os.Exit(1)
	}
}

// Generate はスキーマの JSON を返す。キーは辞書順、2 スペースのインデント、末尾に改行。
func Generate() ([]byte, error) {
	root, err := Schema()
	if err != nil {
		return nil, err
	}
	b, err := json.MarshalIndent(root, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(b, '\n'), nil
}

// Schema はスキーマをマップの木として組む。
func Schema() (map[string]any, error) {
	g := &gen{defs: map[string]any{}, types: map[string]reflect.Type{}}
	if err := g.build(); err != nil {
		return nil, err
	}
	return map[string]any{
		"$schema": "https://json-schema.org/draft/2020-12/schema",
		"$id":     "https://github.com/mew-ton/hozo/schema/ir.schema.json",
		"title":   "Hozo IR",
		"description": "Hozo の IR（plugins/language/spec/ir-spec.hozo）の JSON の形。Program（hozoc の出力）か View（トランスパイラに渡すもの）。" +
			"$defs にはプラグインのプロトコル（plugins/language/spec/plugin-protocol.hozo「要求と応答」）の要求と応答も含む。" +
			"Go の ir / plugin パッケージから plugins/language/internal/tools/irschema が生成する。手で編集しない。",
		"oneOf": []any{ref("Program"), ref("View")},
		"$defs": g.defs,
	}, nil
}

// ---- 手で持つ表 ----

// overrides はフィールドごとの手書きのスキーマ。キーは "<Go の型名>.<JSON のフィールド名>"。
var overrides = map[string]any{
	// plugins/language/spec/ir-spec.hozo「Program」「その名前空間から見た IR」: version はこの文書の版。
	"Program.version": map[string]any{"const": ir.Version},
	"View.version":    map[string]any{"const": ir.Version},
	// plugins/language/spec/plugin-protocol.hozo「要求と応答」: protocol は plugins/language/spec/ir-spec.hozo の version と同じ値（direction の値は、仕様の、決まった値の項目から出る）。
	"EmitRequest.protocol":     map[string]any{"const": ir.Version},
	"ReadRequest.protocol":     map[string]any{"const": ir.Version},
	"ImportRequest.protocol":   map[string]any{"const": ir.Version},
	"CoverageRequest.protocol": map[string]any{"const": ir.Version},
}

// descriptions は $defs の説明。docs の見出しを指す。
var descriptions = map[string]string{
	"Program":              "IR 全体（plugins/language/spec/ir-spec.hozo「Program」）。namespaces の先頭はグローバル（name \"\"）。",
	"Namespace":            "一つの名前空間（plugins/language/spec/ir-spec.hozo「Program」）。name は FQN。decls は出現順。",
	"Span":                 "宣言や文の位置（plugins/language/spec/ir-spec.hozo「Program」）。file はユーザーのファイルの相対パスか hozo:plugin/...。",
	"Pos":                  "ファイルの中の位置（plugins/language/spec/ir-spec.hozo「Program」）。1 始まり。col はコードポイント数。",
	"Doc":                  "DocComment の内容（plugins/language/spec/ir-spec.hozo「Doc」）。",
	"DocParam":             "Doc の @param（plugins/language/spec/ir-spec.hozo「Doc」）。",
	"DocThrows":            "Doc の @throws（plugins/language/spec/ir-spec.hozo「Doc」）。",
	"Decl":                 "宣言（plugins/language/spec/ir-spec.hozo「Program」の Decl）。kind で分ける。",
	"Type":                 "型（plugins/language/spec/ir-spec.hozo「型」）。void は型ではなく Op.returns がないこと。never は Op.returns にだけ現れる。",
	"NeverType":            "決して値を返さない（plugins/language/spec/ir-spec.hozo「型」の never）。Op.returns にだけ現れる。",
	"CoreType":             "核の型（plugins/language/spec/ir-spec.hozo「型」の core）。",
	"LiteralType":          "リテラルの型（plugins/language/spec/ir-spec.hozo「型」の literal）。その値だけを持つ型。literal は、文字列、整数、小数、真偽のどれか。",
	"RefType":              "model / scalar / union への参照（plugins/language/spec/ir-spec.hozo「型」の ref）。",
	"OptionalType":         "T?（plugins/language/spec/ir-spec.hozo「型」の optional）。入れ子にはしない。",
	"ArrayType":            "T[]（plugins/language/spec/ir-spec.hozo「型」の array）。",
	"CaseType":             "分類のケースで絞り込まれた型（plugins/language/spec/ir-spec.hozo「型」の case）。cases は match のアームに書かれた順。",
	"Model":                "model 宣言（plugins/language/spec/ir-spec.hozo「model / scalar / union」）。",
	"ModelIndex":           "インデックスの model のインデックス（plugins/language/spec/ir-spec.hozo「model / scalar / union」の index）。キーの名前、キーの型、値の型。",
	"ModelExtends":         "継承した model（`model D extends B { ... }`）の記録（plugins/language/spec/ir-spec.hozo「model / scalar / union」の extends）。fields は展開済み。",
	"Field":                "model のフィールド（plugins/language/spec/ir-spec.hozo「model / scalar / union」の Field）。",
	"Scalar":               "scalar 宣言（plugins/language/spec/ir-spec.hozo「model / scalar / union」）。",
	"Union":                "union 宣言（plugins/language/spec/ir-spec.hozo「model / scalar / union」）。arms と members は常に出し、使わない方は []。",
	"UnionArm":             "arms のユニオンのアーム（plugins/language/spec/ir-spec.hozo「model / scalar / union」）。",
	"UnionMember":          "set のユニオンのメンバー（plugins/language/spec/ir-spec.hozo「model / scalar / union」）。",
	"State":                "state 宣言（plugins/language/spec/ir-spec.hozo「state / exception / effect」）。type は状態の型。shape と element は type から決まり、element は optional にならない。",
	"StateShape":           "状態の形（plugins/language/spec/ir-spec.hozo「state / exception / effect」の shape）。列数の範囲: list は 0 以上、nullable は 0 か 1、single はちょうど 1。状態の型の最も外側から決まる（main/spec/check.hozo「状態の形」）。",
	"Exception":            "exception 宣言（plugins/language/spec/ir-spec.hozo「state / exception / effect」）。",
	"Effect":               "effect 宣言（plugins/language/spec/ir-spec.hozo「state / exception / effect」）。宛先（target）は一つだけ。writes は書き込む基底の状態の FQN。row は行の遷移（書いたときだけ持つ）。",
	"RowTransition":        "行の遷移（plugins/language/spec/ir-spec.hozo「state / exception / effect」の RowTransition、main/spec/check.hozo「行の遷移」）。param は行の引数の名前。classify は行の分類の FQN（名指ししない形では持たない）。from は効果の前のケース（\"any\" かケース名の列）。to は効果の後のケース（決まっていなければ持たない）。",
	"EffectTarget":         "効果の宛先（plugins/language/spec/ir-spec.hozo「state / exception / effect」の EffectTarget）。kind で分ける。",
	"BuiltinTarget":        "基底の状態の組み込みの効果（plugins/language/spec/ir-spec.hozo「state / exception / effect」の EffectTarget kind \"builtin\"）。",
	"TransitionTarget":     "分類の遷移（plugins/language/spec/ir-spec.hozo「state / exception / effect」の EffectTarget kind \"transition\"）。of は状態の分類の FQN か、組み込みの分類を持つ基底の状態の FQN。",
	"CaseSet":              "遷移の前か後のケースの集合（plugins/language/spec/ir-spec.hozo「state / exception / effect」の CaseSet）。kind で分ける。",
	"AnyCases":             "どのケースでも（plugins/language/spec/ir-spec.hozo「state / exception / effect」の CaseSet kind \"any\"）。",
	"ListedCases":          "ケース名の列（plugins/language/spec/ir-spec.hozo「state / exception / effect」の CaseSet kind \"cases\"。書かれた順）。",
	"Classify":             "classify 宣言（plugins/language/spec/ir-spec.hozo「classify」）。cases は、宣言したケースのすべて。absent は、ない側のケースの名前（あるときだけ持つ）。",
	"ClassifyCase":         "classify のケース（plugins/language/spec/ir-spec.hozo「classify」）。as は `対象 as T` の並び（なければ []）。",
	"CaseTyping":           "ケースの `対象 as T`、`対象 as else`、`対象 as none`（plugins/language/spec/ir-spec.hozo「classify」の CaseTyping）。state は状態の分類のときだけ持つ。",
	"DecidedBy":            "分類のケースが何で決まるか（plugins/language/spec/ir-spec.hozo「classify」の decidedBy、main/spec/check.hozo「ケースの判定」）。type なら述語を持たない。",
	"NarrowBy":             "絞り込みの種類（plugins/language/spec/ir-spec.hozo「classify」の CaseTyping の by、main/spec/types.hozo「型で決まる絞り込み」）。else は残りのケース `対象 as else`、none はない側のケース `対象 as none`。",
	"OpSubject":            "op の分類の対象（plugins/language/spec/ir-spec.hozo「classify」の subject kind \"op\"）。op は FQN、type はその op の returns。",
	"ClassifySubject":      "分類の対象（plugins/language/spec/ir-spec.hozo「classify」の subject）。kind で分ける。",
	"TypeSubject":          "値の分類の対象の型（plugins/language/spec/ir-spec.hozo「classify」の subject kind \"type\"）。",
	"StatesSubject":        "状態の分類の対象（plugins/language/spec/ir-spec.hozo「classify」の subject kind \"states\"）。基底の状態の FQN（書かれた順）。",
	"Decorator":            "decorator 宣言（plugins/language/spec/ir-spec.hozo「decorator」）。alias を持つ宣言は params / targets / throws / catches が []。",
	"DecoratorAlias":       "名前付きデコレータの中身（plugins/language/spec/ir-spec.hozo「decorator」の alias）。",
	"Param":                "デコレータの引数（plugins/language/spec/ir-spec.hozo「decorator」の Param）。",
	"ParamType":            "デコレータの引数の型（plugins/language/spec/ir-spec.hozo「decorator」の ParamType）。",
	"TypeParam":            "型で受ける引数（plugins/language/spec/ir-spec.hozo「decorator」の ParamType kind \"type\"）。",
	"AnyParam":             "`any exception` のように宣言の参照で受ける引数（plugins/language/spec/ir-spec.hozo「decorator」の ParamType kind \"any\"）。",
	"EffectOn":             "`any effect on <state>.<operation>` の制約（plugins/language/spec/ir-spec.hozo「decorator」）。",
	"ThrowsClause":         "throws の一節（plugins/language/spec/ir-spec.hozo「decorator」）。exceptions はデコレータの引数名なら \"$param:名前\"。",
	"Relation":             "例外が効果に及ぼす関係（plugins/language/spec/ir-spec.hozo「decorator」）。目的語は常にその op のすべての効果（`effects`）。",
	"CatchesClause":        "catches の一節（plugins/language/spec/ir-spec.hozo「decorator」）。",
	"Op":                   "op 宣言（plugins/language/spec/ir-spec.hozo「op」）。returns がないのは void、never は決して返さない op。body がないのは葉。",
	"OpParam":              "op の引数（plugins/language/spec/ir-spec.hozo「op」）。",
	"Signature":            "計算結果の関数の型 Sig(O, v)（plugins/language/spec/ir-spec.hozo「op」、main/spec/check.hozo「計算」）。",
	"SignatureRelation":    "例外が起きたときの効果の状態（plugins/language/spec/ir-spec.hozo「op」の Signature.relations）。",
	"SuccessEffect":        "成功のアームでの効果の状態（plugins/language/spec/ir-spec.hozo「op」の Signature.successEffects）。",
	"Wiring":               "op の本体（plugins/language/spec/ir-spec.hozo「配線」）。",
	"Statement":            "配線の文（plugins/language/spec/ir-spec.hozo「配線」）。kind で分ける。",
	"Expr":                 "式（plugins/language/spec/ir-spec.hozo「配線」）。kind で分ける。",
	"Call":                 "op の呼び出し（plugins/language/spec/ir-spec.hozo「配線」）。args は引数名に対応付け済み。bound は計算結果。",
	"CallArg":              "呼び出しの引数（plugins/language/spec/ir-spec.hozo「配線」の Call.args）。",
	"ArmRef":               "union（arms）の位置に入れた値が、どのアームに入るか（plugins/language/spec/ir-spec.hozo「配線」の ArmRef）。",
	"BoundPosition":        "bind で埋まる位置（plugins/language/spec/ir-spec.hozo「配線」、main/spec/check.hozo「bind」）。",
	"Atom":                 "式の葉（plugins/language/spec/ir-spec.hozo「配線」）。kind で分ける。",
	"Match":                "分類による分岐（plugins/language/spec/ir-spec.hozo「配線」）。classify は FQN。標準の分類なら \"list\" か \"nullable\"。",
	"MatchSubject":         "match の対象（plugins/language/spec/ir-spec.hozo「配線」の Match の subject）。kind で分ける。",
	"ValueSubject":         "値を対象にした match の対象（plugins/language/spec/ir-spec.hozo「配線」の subject kind \"value\"）。状態を名前で書いた対象は atom が state。",
	"StateAtom":            "状態の参照（plugins/language/spec/ir-spec.hozo「配線」の Atom kind \"state\"）。state は FQN、path はその値のフィールドのパス（状態そのものなら []）。",
	"Narrowing":            "アームの中で絞り込まれた対象の型（plugins/language/spec/ir-spec.hozo「配線」の Narrowing）。state は状態の分類での match のときだけ持つ。",
	"ThrowBody":            "throw（plugins/language/spec/ir-spec.hozo「配線」の Throw）。exception は FQN。throw e なら、exception は空で、caught が、受けた例外の名前。",
	"CaughtSubject":        "受けた例外の match（plugins/language/spec/ir-spec.hozo「配線」の subject kind \"caught\"）。name は Catch.name。",
	"ExceptionSubject":     "例外の分類の対象（plugins/language/spec/ir-spec.hozo「classify」の subject kind \"exception\"）。",
	"TryStmt":              "例外を受ける文（plugins/language/spec/ir-spec.hozo「配線」の Statement kind \"try\"）。",
	"ThrowStmt":            "catch のブロックと、アームのブロックの、最後の throw の文（plugins/language/spec/ir-spec.hozo「配線」の Statement kind \"throw\"）。",
	"Catch":                "catch のブロック（plugins/language/spec/ir-spec.hozo「配線」の Catch）。never は、ブロックが「返らない」か。",
	"ClassifyOwnedSubject": "状態の分類での match（plugins/language/spec/ir-spec.hozo「配線」の subject kind \"classify\"）。対象は classify が持つ。",
	"MatchArm":             "match のアーム（plugins/language/spec/ir-spec.hozo「配線」）。cases は、このアームが受けるケース（else のアームなら、ほかのアームが並べなかったケース）。narrowed は、アームの中で外と型が違う対象（なければ []）。",
	"ArmBody":              "match のアームの本体（plugins/language/spec/ir-spec.hozo「配線」）。call、atom、none、throw、block のどれか。",
	"NoneBody":             "アームの本体の none（plugins/language/spec/ir-spec.hozo「配線」）。",
	"BlockBody":            "アームのブロック（plugins/language/spec/ir-spec.hozo「配線」の MatchArm の body kind \"block\"）。value は、値を返す match のアームの、最後の return の式。never は、ブロックが「返らない」か。",
	"Literal":              "リテラル（plugins/language/spec/ir-spec.hozo「配線」）。duration は整数のナノ秒。",
	"Application":          "デコレータの適用（plugins/language/spec/ir-spec.hozo「デコレータの適用」）。",
	"Arg":                  "デコレータの引数の値（plugins/language/spec/ir-spec.hozo「デコレータの適用」）。",
	"ArgValue":             "デコレータの引数の値の種類（plugins/language/spec/ir-spec.hozo「デコレータの適用」）。kind で分ける。",
	"Bind":                 "bind 宣言（plugins/language/spec/ir-spec.hozo「bind」）。",
	"BindTarget":           "bind の対象（plugins/language/spec/ir-spec.hozo「bind」）。deep は `**`。",
	"View":                 "その名前空間から見た IR（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）。トランスパイラに渡すもの。単位と名前空間の組ごとに一つ。",
	"NamespaceConfig":      "単位での一つの名前空間の設定（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）。index は何番目の [[emit]] か、base は単位の基底、options は単位のオプション（トランスパイラの名前 → テーブル）、seams は単位の継ぎ目（デコレータの FQN → 宣言したトランスパイラ）。",
	"Entry":                "入口の op 一つの、求めるケース（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」の Entry、main/spec/check.hozo「入口ごとの、求めるケース」）。",
	"EntrySource":          "例外の出どころ一つか、受ける道一つ（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」の EntrySource）。why が \"\" なら、steps の差し替えで、入れる。",
	"EntrySourceKind":      "出どころの種類（main/spec/check.hozo「入口ごとの、求めるケース」の「出どころ」の表）。",
	"EntryStep":            "差し替えに言うこと一つ（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」の EntryStep）。via は、相手のある出力までに通った名前空間。",
	"EntryStepVerb":        "差し替えに言うことの種類（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」の EntryStep.verb）。",
	"EntryTargetKind":      "差し替える相手の種類（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」の EntryStep.kind）。",
	"ViewedSignature":      "viewer から見た op の関数の型（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）。",
	"Spec":                 "View の、出力に依らない部分（plugins/language/spec/ir-spec.hozo「まとめた形」の Spec）。emit の要求に、一度だけ入る。",
	"OutputView":           "View の、出力（単位と名前空間の組）ごとの部分（plugins/language/spec/ir-spec.hozo「まとめた形」の OutputView）。",
	"EmitRequest":          "direction \"emit\" の要求（plugins/language/spec/plugin-protocol.hozo「emit」）。spec は仕様（一度だけ）、outputs はプラグインが受け持つ出力。",
	"EmitOutput":           "emit の要求の outputs の要素（plugins/language/spec/plugin-protocol.hozo「emit」）。transpilers は、その出力で頼むトランスパイラの名前。",
	"EmitResponse":         "\"emit\" の応答（plugins/language/spec/plugin-protocol.hozo「emit」）。outputs は、要求の outputs と、同じ数、同じ順。",
	"OutputResult":         "emit の応答の outputs の要素（plugins/language/spec/plugin-protocol.hozo「emit」）。results は、その出力の transpilers と、同じ数、同じ順。",
	"TranspilerResult":     "トランスパイラ一つの、出力一つへの答え（plugins/language/spec/plugin-protocol.hozo「emit」の応答の results の要素）。errors が一つでもあれば書き出さない。",
	"ImportRequest":        "direction \"import\" の要求（plugins/language/spec/plugin-protocol.hozo「import」）。",
	"ImportResponse":       "\"import\" の応答（plugins/language/spec/plugin-protocol.hozo「import」）。",
	"CoverageRequest":      "direction \"coverage\" の要求（plugins/language/spec/plugin-protocol.hozo「coverage」）。coverage はカバレッジのファイル、files は実行された行を知りたいファイル、outputs は files を出した出力の設定。",
	"CoverageResponse":     "\"coverage\" の応答（plugins/language/spec/plugin-protocol.hozo「coverage」）。recognized が false なら、読める形のファイルではなかった。",
	"CoveredFile":          "カバレッジが測っていたファイル一つの、実行された所の行の範囲（plugins/language/spec/plugin-protocol.hozo「coverage」）。lines の要素は、始まりの行と終わりの行。",
	"TestMap":              "テストの対応表（plugins/language/spec/plugin-protocol.hozo「テストの対応表」）。emit の応答の files に足すファイル hozo-tests.<トランスパイラの名前>.json の中身。",
	"RequiredTest":         "対応表のテスト一つ（plugins/language/spec/plugin-protocol.hozo「テストの対応表」）。lines は、始まりの行と終わりの行。",
	"File":                 "書き出す（取り込む）ファイル（plugins/language/spec/plugin-protocol.hozo「emit」）。path はルートからの相対パス（emit の応答では、その出力の view.config.dir の下。そうでなければ PLG_REQ1）、content は UTF-8 の文字列。",
	"Warning":              "warning の診断（plugins/language/spec/plugin-protocol.hozo「emit」）。at は FQN か \"file:line:col\"。",
	"Diagnostic":           "emit の errors の要素（plugins/language/spec/plugin-protocol.hozo「emit」）。severity は省ける（常に error）。",
	"PluginError":          "終了コード 2 のときの標準出力（plugins/language/spec/plugin-protocol.hozo「起動」）。",
}

// roots は $defs に置く起点。到達できる型をすべて写す。
var roots = []reflect.Type{
	typeOf[ir.Program](), typeOf[ir.View](),
	typeOf[plugin.EmitRequest](), typeOf[plugin.EmitResponse](),
	typeOf[plugin.ReadRequest](), typeOf[plugin.ReadResponse](),
	typeOf[plugin.ImportRequest](), typeOf[plugin.ImportResponse](),
	typeOf[plugin.CoverageRequest](), typeOf[plugin.CoverageResponse](),
	typeOf[plugin.TestMap](),
}

// ---- 生成 ----

type gen struct {
	defs  map[string]any
	types map[string]reflect.Type // $defs の名前 → Go の型
}

func (g *gen) build() error {
	for _, r := range roots {
		if _, err := g.schemaOf(r, ""); err != nil {
			return err
		}
	}
	// 手で足す定義。
	g.defs["PluginError"] = describe("PluginError", object(map[string]any{
		"error": object(map[string]any{
			"code":    map[string]any{"type": "string", "enum": []string{"protocol", "unsupported"}},
			"message": map[string]any{"type": "string"},
		}, "code", "message"),
	}, "error"))
	return nil
}

// unionDef は、union の型 t の定義: アームが、決まった値（リテラルの型）なら、その値の enum。model なら、アームの定義への oneOf。
func (g *gen) unionDef(t reflect.Type, arms []runtime.JSONArm) (map[string]any, error) {
	var values []any
	var refs []any
	for _, a := range arms {
		if !a.Wrap && a.Tag == "" && a.Value != "" {
			var v any
			if err := json.Unmarshal([]byte(a.Value), &v); err != nil {
				return nil, fmt.Errorf("%s: アーム %s の値 %s を読めない: %w", t.Name(), a.Type.Name(), a.Value, err)
			}
			values = append(values, v)
			continue
		}
		s, err := g.schemaOf(a.Type, "")
		if err != nil {
			return nil, err
		}
		refs = append(refs, s)
	}
	switch {
	case len(refs) == 0:
		return describe(t.Name(), map[string]any{"type": "string", "enum": values}), nil
	case len(values) == 0:
		return describe(t.Name(), map[string]any{"oneOf": refs}), nil
	}
	return nil, fmt.Errorf("%s: 決まった値のアームと、model のアームが、混ざっている", t.Name())
}

// claim は $defs の名前 name を型 t のものにする。ir と plugin で同じ名前の型があれば誤り
// （$defs は名前で引くので、黙って混ざるのを防ぐ）。すでに同じ型のものなら false。
func (g *gen) claim(name string, t reflect.Type) (bool, error) {
	if prev, ok := g.types[name]; ok {
		if prev != t {
			return false, fmt.Errorf("two types named %s: %s and %s", name, prev.PkgPath(), t.PkgPath())
		}
		return false, nil
	}
	g.types[name] = t
	return true, nil
}

// schemaOf は型 t のスキーマ（$ref か、その場のスキーマ）を返す。
// fieldKey は "<型名>.<フィールド名>" で、overrides を引くのに使う（フィールドでなければ ""）。
func (g *gen) schemaOf(t reflect.Type, fieldKey string) (any, error) {
	if o, ok := overrides[fieldKey]; ok {
		// 手書きのスキーマが $ref する定義も写しておく（Op.body の Wiring など）。
		if _, err := g.schemaOf(t, ""); err != nil {
			return nil, err
		}
		return o, nil
	}
	for t.Kind() == reflect.Pointer {
		t = t.Elem()
	}
	switch t.Kind() {
	case reflect.Interface:
		if t.Name() == "" && t.NumMethod() == 0 {
			// any: 形を決めない値（NamespaceConfig.options のテーブルの値。plugins/language/spec/ir-spec.hozo の unknown）
			return map[string]any{}, nil
		}
		arms, ok := runtime.JSONUnionOf(t)
		if !ok {
			return nil, fmt.Errorf("interface %s は、union として登録されていない（runtime.RegisterJSONUnion）", t.Name())
		}
		if fresh, err := g.claim(t.Name(), t); err != nil {
			return nil, err
		} else if fresh {
			g.defs[t.Name()] = map[string]any{} // 自分を辿る union（Type の中の Type）のために、先に置く
			d, err := g.unionDef(t, arms)
			if err != nil {
				return nil, err
			}
			g.defs[t.Name()] = d
		}
		return ref(t.Name()), nil
	case reflect.Struct:
		fresh, err := g.claim(t.Name(), t)
		if err != nil {
			return nil, err
		}
		if fresh {
			d, err := g.structDef(t, t.Name())
			if err != nil {
				return nil, err
			}
			g.defs[t.Name()] = d
		}
		return ref(t.Name()), nil
	case reflect.Slice:
		items, err := g.schemaOf(t.Elem(), "")
		if err != nil {
			return nil, err
		}
		return arrayOf(items), nil
	case reflect.Array:
		// 長さの決まった配列（行の範囲の [始まり, 終わり]）: 要素の数を、長さに固定する
		items, err := g.schemaOf(t.Elem(), "")
		if err != nil {
			return nil, err
		}
		a := arrayOf(items)
		a["minItems"], a["maxItems"] = t.Len(), t.Len()
		return a, nil
	case reflect.Map:
		if t.Key().Kind() != reflect.String {
			return nil, fmt.Errorf("map with non-string key: %s", t)
		}
		vals, err := g.schemaOf(t.Elem(), "")
		if err != nil {
			return nil, err
		}
		return map[string]any{"type": "object", "additionalProperties": vals}, nil
	case reflect.String:
		return map[string]any{"type": "string"}, nil
	case reflect.Bool:
		return map[string]any{"type": "boolean"}, nil
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64,
		reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return map[string]any{"type": "integer"}, nil // time.Duration（ナノ秒）もここ
	case reflect.Float32, reflect.Float64:
		return map[string]any{"type": "number"}, nil
	}
	return nil, fmt.Errorf("unsupported type %s", t)
}

// structDef は構造体 t のオブジェクトのスキーマ。埋め込んだ構造体のフィールドは平らにする。
// omitempty も omitzero もないフィールドは required（Go は常に書く。空の列も []）。
// 仕様で、決まった値を持つ項目（印 kind など）は、その定数を足す。
func (g *gen) structDef(t reflect.Type, name string) (map[string]any, error) {
	props := map[string]any{}
	var required []string
	for _, c := range runtime.JSONConstsOf(t) {
		var v any
		if err := json.Unmarshal([]byte(c.Value), &v); err != nil {
			return nil, fmt.Errorf("%s.%s の値 %s を読めない: %w", t.Name(), c.Key, c.Value, err)
		}
		props[c.Key] = map[string]any{"const": v}
		required = append(required, c.Key)
	}
	var walk func(t reflect.Type) error
	walk = func(st reflect.Type) error {
		for i := 0; i < st.NumField(); i++ {
			f := st.Field(i)
			if f.Anonymous && f.Type.Kind() == reflect.Struct {
				if err := walk(f.Type); err != nil {
					return err
				}
				continue
			}
			if f.PkgPath != "" { // unexported
				continue
			}
			tag := f.Tag.Get("json")
			if tag == "-" {
				continue
			}
			jsonName, opts, _ := strings.Cut(tag, ",")
			if jsonName == "" {
				jsonName = f.Name
			}
			s, err := g.schemaOf(f.Type, t.Name()+"."+jsonName)
			if err != nil {
				return fmt.Errorf("%s.%s: %w", t.Name(), f.Name, err)
			}
			props[jsonName] = s
			if !strings.Contains(","+opts+",", ",omitempty,") && !strings.Contains(","+opts+",", ",omitzero,") {
				required = append(required, jsonName)
			}
		}
		return nil
	}
	if err := walk(t); err != nil {
		return nil, err
	}
	return describe(name, object(props, required...)), nil
}

// ---- 小さな道具 ----

func typeOf[T any]() reflect.Type { return reflect.TypeOf((*T)(nil)).Elem() }

func ref(name string) map[string]any { return map[string]any{"$ref": "#/$defs/" + name} }

func arrayOf(items any) map[string]any { return map[string]any{"type": "array", "items": items} }

func object(props map[string]any, required ...string) map[string]any {
	o := map[string]any{"type": "object", "properties": props, "additionalProperties": false}
	if len(required) > 0 {
		o["required"] = required
	}
	return o
}

func describe(name string, s map[string]any) map[string]any {
	if d, ok := descriptions[name]; ok {
		s["description"] = d
	}
	return s
}
