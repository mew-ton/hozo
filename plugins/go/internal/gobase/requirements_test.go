package gobase

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/go/internal/spec/gobasetest"
)

// TestRequirements は、go 自身の要求（plugins/go/spec/go.hozo の hozo.gobase.Requirement）を、仕様から作った口
// （gobasetest.RunRequirements）で走らせる。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	gobasetest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。どれも、そのケースの入力（goldenFixtures の req と also。runFixtures）を走らせ、
// ケースに固有の確かめを足す。
type requirements struct{}

func (requirements) GO_REQ1(t *testing.T) { runFixtures(t, "GO_REQ1") }

func (requirements) GO_REQ2(t *testing.T) {
	runFixtures(t, "GO_REQ2")
	t.Run("typesPackageText", typesPackageText)
}

func (requirements) GO_REQ3(t *testing.T) { runFixtures(t, "GO_REQ3") }

func (requirements) GO_REQ4(t *testing.T) {
	runFixtures(t, "GO_REQ4")
	t.Run("literalTypeDecls", literalTypeDecls)
}

func (requirements) GO_REQ5(t *testing.T) { runFixtures(t, "GO_REQ5") }

// ---- 言語の基底への約束（plugins/language/spec/language.hozo の language.contracts.Base）: JSON の約束は、入力 json の出力を、
// パッケージ runtime の MarshalJSON と UnmarshalJSON で、動かす

func (requirements) JSON(t *testing.T) {
	behaveOnly(t, "json", "TestValues|TestLiteralFields|TestLiteralNumbers|TestScalars|TestDatetimeFraction|TestDatetimeForm|TestUnknown|TestUnknownNumbers|TestIntegers|TestNonFiniteFloats|TestRequiredFields|TestEmptyIsNotAbsent")
}
func (requirements) UnionJSON(t *testing.T) {
	behaveOnly(t, "json", "TestUnionArms|TestUnionInside|TestUnreadableUnion")
}

// 述語が、値の形で当たらない値に、ケースを返したら、アームの頭で、Go の実行時の例外（panic）で止まり、アームの本体の効果は、
// 動かない。確かめは、アームの本体だけが使う状態を読む前で、絞り込んだ状態が二つなら、状態ごと（決定 LANG_ADR102）:
// 入力 mismatch（対象の Go の型ごと）と matchswitch（状態の分類）の出力を、動かす
func (requirements) PredicateMismatch(t *testing.T) {
	behaveOnly(t, "mismatch", "TestPredicateMismatchPanics.*")
	behaveOnly(t, "matchswitch", "TestPredicateMismatchPanics")
}

// ---- 振る舞いの約束（決定 LANG_ADR102）: それぞれの入力の出力を、動かす

// 型で決まる分類の判定: 当たるケースは、値の形で決まる。どのケースにも当たらない値は、分類の誤り
func (requirements) TypeClassification(t *testing.T) {
	behaveOnly(t, "matchswitch", "TestTypeSwitchClassificationError")
}

// 述語で決まる分類の判定: 述語を、宣言の順に、すべて呼ぶ。真がちょうど一つ。as の型に当たらなければ、述語を呼ばずに偽。
// ない側のケースは、述語なしに決まる。述語の失敗は、最初のもの
func (requirements) PredicateClassification(t *testing.T) {
	behaveOnly(t, "matchswitch", "TestClassifyExactlyOne|TestClassifyPredicateError|TestClassifyTwoSided|TestClassifyPresenceGuard|"+
		"TestPureWiringReturnsPredicateError")
	behaveOnly(t, "rowstate", "TestAbsentCaseHasNoPredicate|TestClassifyWithAbsentCase")
}

// 分類の誤りの届き方: 配線は、そのまま返す。仕様の例外ではなく、配線の catch も、本体のあるデコレータの catch も、受けない
// （宣言の節 catches から、基底は、何も出さない: GO_REQ9。受けるのは、人の書く継ぎ目で、基底のテストの口は、確かめない）
func (requirements) ClassificationError(t *testing.T) {
	behaveOnly(t, "matchswitch", "TestPureWiringReturnsClassificationError")
	behaveOnly(t, "try", "TestCatchDoesNotReceiveClassificationError")
}

// 効果の入口の確かめ: 宣言の順に、一つずつ。判定の失敗は、そのまま。違えば、ケースの誤りで、効果は起きない
func (requirements) EntryCheck(t *testing.T) {
	behaveOnly(t, "unittest", "TestEntryCheck|TestEntryCheckOfTwoParams|TestEntryCheckPassesClassifyErrors|TestUncheckedEffects|TestEntryCheckStopsWrongLeaf")
	behaveOnly(t, "rowstate", "TestRowCaseIsCheckedAtEntry")
}

// 状態を読む時点: 文の直前に、文ごとに一度。match の対象は、前に一度。絞り込んだ状態は、アームの頭に一度
func (requirements) StateRead(t *testing.T) {
	behaveOnly(t, "states", "TestStateReads")
	behaveOnly(t, "matchswitch", "TestNarrowedStateInBlockArm|TestNarrowedStateIsReadOnceInArm|TestSubjectStateIsNotReadAgainInBlockArm")
}

// 配線の失敗の伝わり方: そこで止まり、包まずに返す。catch が受けるのは、仕様の例外だけ
func (requirements) Failure(t *testing.T) {
	behaveOnly(t, "states", "TestEffects|TestStateReadFails")
	behaveOnly(t, "try", "TestRethrow|TestSwallow|TestLoopStopsAtFailure|TestCatchDropsWhatTryCollected|TestCatchDropsEveryCollectedVal")
}

// 配線の文がすること: val と値を入れる文、値を返す match の値、アームのブロックの return、throw の引数、「返らない」呼び出し、
// 省略可能な位置（型を書いた val、値を入れる文、return）に置いた空の値
func (requirements) Statements(t *testing.T) {
	behaveOnly(t, "armblock", "TestReturnBlock|TestValBlock|TestStatementBlock|TestNestedBlock|TestNeverCallValue")
	behaveOnly(t, "throws", "TestThrowSeveralArguments|TestThrowInStatement")
	behaveOnly(t, "statements", "TestValEvaluatesItsExpressionOnce|TestEmptyValIsFilledByAnAssignment|TestNeverCallFailsAfterTheStatementsBefore|"+
		"TestEmptyListStaysEmptyInOptional|TestEmptyListStaysEmptyInOptionalVal|TestEmptyListStaysEmptyFromCall")
}

// 配線の動く順: 文は、書いた順。for は、並びの順に、一回ずつ。集めた値は、回の順（受けて、集めなかった回は、抜ける）。
// 同じ val に集める文が、二つあっても、文が動いた順
func (requirements) Order(t *testing.T) {
	behaveOnly(t, "try", "TestLoopOrder|TestTryInLoop|TestNested")
	behaveOnly(t, "statements", "TestForRunsInOrderAndCollects")
	behaveOnly(t, "unionarm", "TestStmts")
}

// disjoint の動かし方: どのアームも、一度ずつ動く。アームの失敗は、disjoint の文の失敗で、後ろのアームは、動かない（直列）。
// アームの中の try が受けた例外は、外へ出ない
func (requirements) Disjoint(t *testing.T) {
	behaveOnly(t, "armblock", "TestDisjointArms|TestTryInDisjoint")
	behaveOnly(t, "statements", "TestDisjointArmsAndCollectOrder")
}

// デコレータの重なる順: 先に書いたものほど、外。op を包まないデコレータは、層にならない。外が、包んだものを呼ばなければ、
// 内も、中身も、動かない。配線から呼んでも、外から通る
func (requirements) DecoratorOrder(t *testing.T) {
	behaveOnly(t, "seams", "TestSeamsNesting")
	behaveOnly(t, "wraps", "TestLayers")
}

// 例外の表示: FQN だけ
func (requirements) ExceptionDisplay(t *testing.T) {
	behaveOnly(t, "throws", "TestThrowOneArgument")
}

// 出力の対象: 型、状態、read と効果は、すべて。op は、単位の対象と、それが呼ぶもの。何も出さない宣言
func (requirements) Targets(t *testing.T) { runFixtures(t, "Targets") }

// 単体テストの口: 葉の op の結果ごとのケースと、分類の判定の例。ラベルと、走らせる関数の確かめ
func (requirements) UnitTests(t *testing.T) {
	runFixtures(t, "UnitTests")
	behaveOnly(t, "unittest", "TestLeafCases|TestStage|TestLife|TestLookup|TestLevel")
	t.Run("unitTestNames", unitTestNames)
	t.Run("unitTestSeamFails", unitTestSeamFails)
}

// デコレータのテストの口: 結果ごとの確かめと、受けるケース
func (requirements) DecoratorTests(t *testing.T) {
	runFixtures(t, "DecoratorTests")
	behaveOnly(t, "wraps", "TestSeamCases|TestCatchCases")
	t.Run("catchCasesFail", catchCasesFail)
}

func (requirements) GO_REQ6(t *testing.T) {
	t.Run("everyFunctionTakesCtxAndReturnsError", everyFunctionTakesCtxAndReturnsError)
	t.Run("pureOpsHaveTheSameShape", pureOpsHaveTheSameShape)
}

func (requirements) GO_REQ7(t *testing.T) {
	runFixtures(t, "GO_REQ7")
	t.Run("incompleteUnitDoesNotCompile", incompleteUnitDoesNotCompile)
	t.Run("leafOfAnotherShapeDoesNotCompile", leafOfAnotherShapeDoesNotCompile)
}

func (requirements) GO_REQ8(t *testing.T) {
	runFixtures(t, "GO_REQ8")
	t.Run("elseArmSameCode", elseArmSameCode)
	t.Run("literalMatchBodies", literalMatchBodies)
	t.Run("literalPredicateGuard", literalPredicateGuard)
	t.Run("literalTypeBodies", literalTypeBodies)
	t.Run("optionalLiteralPredicateGuard", optionalLiteralPredicateGuard)
	t.Run("noGeneratedPanic", noGeneratedPanic)
}

func (requirements) GO_REQ9(t *testing.T) { runFixtures(t, "GO_REQ9") }

func (requirements) GO_REQ10(t *testing.T) { runFixtures(t, "GO_REQ10") }

func (requirements) GO_REQ11(t *testing.T) { runFixtures(t, "GO_REQ11") }

func (requirements) GO_REQ12(t *testing.T) {
	runFixtures(t, "GO_REQ12")
	t.Run("incompleteCasesDoNotCompile", incompleteCasesDoNotCompile)
	t.Run("unitTestSplitOutput", unitTestSplitOutput)
	t.Run("coverageLines", coverageLines)
}

func (requirements) GO_REQ13(t *testing.T) { runFixtures(t, "GO_REQ13") }

func (requirements) GO_REQ14(t *testing.T) { runFixtures(t, "GO_REQ14") }

func (requirements) GO_REQ15(t *testing.T) {
	t.Run("sameNamespaceOtherDir", sameNamespaceOtherDir)
	t.Run("readsNothing", readsNothing)
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）。GO_REQ22 は、設定を手で変えた View（noModule）、GO_REQ25 は、分類を手で変えた View（judgedMatch）

func (requirements) GO_REQ16(t *testing.T) { rejects(t, "go2", codeCollision) }
func (requirements) GO_REQ17(t *testing.T) { rejects(t, "go3", codeImportCycle) }
func (requirements) GO_REQ18(t *testing.T) { rejects(t, "go4", codeInnerDir) }
func (requirements) GO_REQ19(t *testing.T) {
	rejects(t, "go5", codeOption)
	t.Run("unknownKeyBesideModule", unknownKeyBesideModule)
}
func (requirements) GO_REQ20(t *testing.T) { rejects(t, "go6", codeVariant) }
func (requirements) GO_REQ21(t *testing.T) { rejects(t, "go7", codeSeamOnBody) }
func (requirements) GO_REQ22(t *testing.T) { noModule(t) }
func (requirements) GO_REQ23(t *testing.T) { rejects(t, "go9", codeLiteralType) }
func (requirements) GO_REQ24(t *testing.T) { rejects(t, "go24", codeNoGoName) }
func (requirements) GO_REQ25(t *testing.T) { judgedMatch(t) }

// TestEveryFixtureIsRequired は、入力（goldenFixtures）が、どれも、要求のケースを一つ持つこと: req のない入力は、どの要求からも
// 走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{
		"GO_REQ1": true, "GO_REQ2": true, "GO_REQ3": true, "GO_REQ4": true, "GO_REQ5": true, "GO_REQ6": true, "GO_REQ7": true, "GO_REQ8": true, "GO_REQ9": true,
		"GO_REQ10": true, "GO_REQ11": true, "GO_REQ12": true, "GO_REQ13": true, "GO_REQ14": true, "GO_REQ15": true,
		// 言語の約束 language.contracts.Base のケース（golden_test.go の goldenFixtures の also にだけ書く）
		"Targets": true, "UnitTests": true, "DecoratorTests": true,
	}
	for _, fx := range goldenFixtures {
		if !cases[fx.req] {
			t.Errorf("入力 %s の req %q は、要求のケースでない", fx.name, fx.req)
		}
		for _, also := range fx.also {
			if !cases[also] {
				t.Errorf("入力 %s の also %q は、要求のケースでない", fx.name, also)
			}
		}
	}
}
