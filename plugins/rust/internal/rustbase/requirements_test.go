package rustbase

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/rust/internal/spec/rustbasetest"
)

// TestRequirements は、rust 自身の要求（plugins/rust/spec/rust.hozo の hozo.rustbase.Requirement）を、仕様から作った口
// （rustbasetest.RunRequirements）で走らせる。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	rustbasetest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。出したコードの形の要求は、そのケースの入力（goldenFixtures の req と also。runFixtures）を
// 走らせ、ケースに固有の確かめを足す。要求にあるが、まだ実装していない形の一覧の持ち主は、unimplemented.go の頭のコメント。
type requirements struct{}

func (requirements) RUST_REQ1(t *testing.T) { runFixtures(t, "RUST_REQ1") }

func (requirements) RUST_REQ2(t *testing.T) {
	runFixtures(t, "RUST_REQ2")
	t.Run("piggybackModules", piggybackModules)
}

func (requirements) RUST_REQ3(t *testing.T) {
	runFixtures(t, "RUST_REQ3")
	t.Run("nameForms", nameForms)
}

func (requirements) RUST_REQ4(t *testing.T) { runFixtures(t, "RUST_REQ4") }

func (requirements) RUST_REQ5(t *testing.T) { runFixtures(t, "RUST_REQ5") }

// ---- 言語の基底への約束（plugins/language/spec/language.hozo の language.contracts.Base。決定 LANG_ADR102）: それぞれの入力の
// 出力を、動かす（behaveOnly）。JSON の約束のうち、型の位置によらない読み方（null、同じキーが二度、日時の形、unknown）は、クレート
// hozo-runtime の impl が持ち、そのクレートのテスト（plugins/rust/runtime。make test が走らせる）が確かめる

func (requirements) JSON(t *testing.T) {
	behaveOnly(t, "types", "a_model_writes_its_fields_in_order_with_the_names_of_the_spec", "optional_fields_are_left_out_when_none_and_read_null_as_none",
		"an_empty_optional_list_is_not_an_absent_one",
		"a_missing_required_key_is_unreadable", "a_scalar_is_the_json_of_its_base",
		"datetime_fractions_have_at_most_nine_digits", "datetime_outside_the_form_is_unreadable", "integers_read_only_the_integer_form", "non_finite_floats_cannot_be_written",
		"unknown_numbers_keep_their_digits")
	behaveOnly(t, "unions", "an_index_model_is_an_object_keyed_by_the_string_of_its_key", "a_model_without_fields_is_an_empty_object_and_ignores_every_key",
		"a_literal_field_is_written_and_must_be_there_with_its_value")
}

func (requirements) UnionJSON(t *testing.T) {
	behaveOnly(t, "unions", "a_union_without_a_tag_is_told_apart_by_the_keys_only_one_arm_has", "a_union_with_a_tag_is_told_apart_by_the_value_of_the_tag",
		"a_literal_arm_is_the_json_of_its_literal", "a_union_that_cannot_be_read_is_still_written",
		"literal_numbers_are_compared_exactly")
}

// 述語が、宣言と食い違うケースを返したら、失敗の値（分類の誤り）を返して止まる
func (requirements) PredicateMismatch(t *testing.T) {
	// 値の形で判る食い違い（値がない。union の、別のアーム）は、アームの頭で、失敗の値で止まり、アームの本体の効果は、動かない
	behaveOnly(t, "predicates", "let_else_returns_a_classification_error_when_the_value_does_not_fit_the_case", "state_classify_let_else_returns_a_classification_error", "optional_union_is_bound_through_some_and_the_variant",
		"let_else_stops_before_the_effects_of_the_arm",
		// 確かめは、ほかの状態を読む前（決定 LANG_ADR102）: 一つ目の状態が食い違っていれば、二つ目の状態は、読まれない
		"state_classify_of_two_states_checks_the_first_state_before_reading_the_second", "let_else_stops_before_reading_the_other_states_of_the_arm")
}

// 型で決まる分類の判定: 当たるケースは、値の形で決まる。どのケースにも当たらない値は、分類の誤り
func (requirements) TypeClassification(t *testing.T) {
	behaveOnly(t, "matches", "presence_without_an_absent_case_is_a_classification_error_on_none", "boolean_value_without_a_case_is_a_classification_error",
		"variants_outside_every_case_including_a_literal_one_are_a_classification_error")
}

// 述語で決まる分類の判定: 述語を、宣言の順に、すべて呼ぶ。真がちょうど一つ。as の型に当たらなければ、述語を呼ばない。
// ない側のケースは、述語なしに決まる。述語の失敗は、最初のもの
func (requirements) PredicateClassification(t *testing.T) {
	behaveOnly(t, "classify", "one_true_predicate_decides", "zero_or_many_true_predicates_are_an_error", "failing_predicate_is_returned",
		"absent_case_is_decided_without_predicates", "variant_narrowing_skips_predicates_of_other_arms", "literal_narrowing_skips_predicates_of_the_other_value")
	behaveOnly(t, "predicates", "a_failing_predicate_fails_the_wiring_with_that_failure")
}

// 分類の誤りの届き方: 分類の FQN と、真だったケースの名前を持ち、配線は、そのまま返す。配線の catch は、受けない（本体のある
// デコレータは、基底 rust が、まだ形を持たない: RUST_REQ11。デコレータの catches が「受けない」は、確かめる所がない）
func (requirements) ClassificationError(t *testing.T) {
	behaveOnly(t, "predicates", "no_predicate_true_is_a_classification_error_with_no_hits", "two_predicates_true_is_a_classification_error_naming_both")
	behaveOnly(t, "try", "a_classification_error_does_not_go_through_the_catch")
}

// 効果の入口の確かめ: 宣言の順に、一つずつ。判定の失敗は、そのまま。違えば、ケースの誤りで、効果は起きない。ケースの誤りを、
// 配線の catch は、受けない
func (requirements) EntryCheck(t *testing.T) {
	behaveOnly(t, "checked", "effect_runs_when_the_argument_is_in_the_case", "effect_is_refused_when_the_argument_is_in_another_case",
		"two_checked_arguments_are_checked_in_order", "classification_error_is_returned_as_is", "other_methods_pass_through")
	behaveOnly(t, "try", "a_case_error_does_not_go_through_the_catch")
}

// 状態を読む時点: 文の直前に、文ごとに一度。match の対象は、前に一度。絞り込んだ状態は、アームの頭に一度
func (requirements) StateRead(t *testing.T) {
	behaveOnly(t, "statements", "a_state_is_read_before_the_statement_that_uses_it", "a_state_is_read_again_in_another_statement")
	behaveOnly(t, "matches", "state_subject_is_read_once_and_a_state_of_one_arm_only_in_that_arm", "state_used_by_one_arm_body_is_read_inside_that_arm")
	behaveOnly(t, "predicates", "state_classify_reads_the_state_only_in_the_arm_that_uses_it", "a_narrowed_state_is_read_once_at_the_head_of_the_arm")
}

// 配線の失敗の伝わり方: そこで止まり、包まずに返す。起きた効果は、取り消さない。受けるのは、try … catch だけ: 仕様の例外なら、
// try のブロックが止まり、catch のブロックが動いて、次の文へ進む。仕様の例外でない失敗は、catch を通らない。throw e は、受けた
// 例外を、そのまま投げ直す
func (requirements) Failure(t *testing.T) {
	behaveOnly(t, "states", "a_wiring_stops_at_the_first_failure")
	behaveOnly(t, "leaves", "a_wiring_calls_a_leaf_and_returns_its_failure")
	behaveOnly(t, "statements", "a_failure_in_a_for_stops_the_wiring_and_is_returned_as_is", "effects_before_a_failure_are_not_taken_back")
	behaveOnly(t, "try", "a_try_without_a_failure_skips_the_catch_block", "a_spec_exception_in_the_try_block_runs_the_catch_block_and_the_wiring_goes_on",
		"the_try_block_stops_at_the_failure", "throw_e_returns_the_caught_exception_as_is", "a_failure_that_is_not_a_spec_exception_does_not_go_through_the_catch",
		"a_failure_in_the_catch_block_is_returned_like_any_other", "an_outer_try_catches_what_the_inner_catch_throws_again",
		"a_for_with_a_try_goes_on_to_the_next_item_after_the_catch_block", "a_catch_block_starts_without_what_the_try_block_collected")
}

// 配線の文がすること: val と値を入れる文、集める文、値を返す match の値、アームのブロックの return、throw、「返らない」呼び出し、
// try と catch のブロックの、値を入れる文と集める文、受けた例外の match と値
func (requirements) Statements(t *testing.T) {
	behaveOnly(t, "statements", "a_val_holds_the_result_of_its_call", "an_empty_val_is_filled_by_an_assignment",
		"a_call_that_never_returns_ends_the_wiring_with_its_exception", "a_for_runs_its_block_per_item_and_collects")
	behaveOnly(t, "matches", "match_as_val_assign_collect_and_statement", "block_arms_run_their_statements_and_give_their_value",
		"block_arm_whose_value_is_a_never_call_runs_its_statements_then_fails", "nullable_some_arm_reads_the_bound_value_and_none_arm_throws")
	behaveOnly(t, "try", "a_val_filled_in_the_try_block_or_in_the_catch_block_is_read_after",
		"a_val_filled_only_in_the_try_block_is_read_after_when_the_catch_never_returns", "two_vals_are_filled_together_by_the_try_block_or_by_the_catch_block",
		"a_for_with_a_try_collects_in_the_try_block_and_in_the_catch_block", "a_catch_block_can_throw_another_exception",
		"a_caught_match_runs_the_arm_of_the_case_of_the_exception", "an_exception_outside_every_case_of_a_closed_classification_is_returned_as_is",
		"a_caught_match_gives_the_value_of_its_arm", "a_caught_value_is_the_argument_of_the_exception", "a_caught_value_can_be_the_argument_of_another_exception")
}

// 配線の動く順: 文は、書いた順。for は、並びの順に、一回ずつ（空なら、一回も）。集めた値は、回の順で、一つの回の中では、文の順
// （同じ val に集める文が、二つでも）
func (requirements) Order(t *testing.T) {
	behaveOnly(t, "statements", "a_for_runs_its_block_per_item_and_collects", "two_collects_into_one_val_keep_the_order_of_rounds_and_statements")
}

// disjoint の動かし方: どのアームも、一度ずつ動く。アームの失敗は、disjoint の文の失敗で、後ろのアームは、動かない（直列）
func (requirements) Disjoint(t *testing.T) {
	behaveOnly(t, "statements", "disjoint_arms_run_in_the_written_order", "a_failure_in_a_disjoint_arm_fails_the_disjoint")
}

// デコレータの重なる順（継ぎ目。本体のあるデコレータは、基底 rust が、まだ出さない: RUST_REQ11）: 先に書いたものほど、外。
// op を包まないデコレータは、層にならない。外が、包んだものを呼ばなければ、内も、中身も、動かない。配線から呼んでも、外から通る
func (requirements) DecoratorOrder(t *testing.T) {
	behaveOnly(t, "seams", "seams_nest_in_the_written_order", "seam_decides_whether_to_call_the_body", "call_from_wiring_goes_through_the_outer",
		"inner_seam_does_not_run_when_the_outer_does_not_call_it")
}

// 例外の表示: FQN だけ
func (requirements) ExceptionDisplay(t *testing.T) {
	behaveOnly(t, "types", "the_display_of_an_exception_is_its_fqn_without_its_arguments")
}

// 出力の対象: 型、状態、read と効果は、すべて。op は、単位の対象と、それが呼ぶもの。何も出さない宣言
func (requirements) Targets(t *testing.T) { runFixtures(t, "Targets") }

// 単体テストの口: 葉の op の結果ごとのケースと、分類の判定の例。走らせる関数の確かめ
func (requirements) UnitTests(t *testing.T) {
	runFixtures(t, "UnitTests")
	behaveOnly(t, "testkit", "run_leaves_passes_for_leaves_that_keep_their_cases", "run_leaves_counts_the_failed_cases",
		"run_leaves_checks_the_case_of_a_refined_return", "run_classify_passes_for_examples_of_each_case")
}

// デコレータのテストの口: 結果ごとの確かめ
func (requirements) DecoratorTests(t *testing.T) {
	runFixtures(t, "DecoratorTests")
	behaveOnly(t, "testkit", "run_seams_passes_for_seams_that_keep_the_declaration", "run_seams_fails_a_seam_that_calls_the_body_when_it_prevents_effects")
}

func (requirements) RUST_REQ6(t *testing.T) {
	runFixtures(t, "RUST_REQ6")
	t.Run("everyMethodReturnsResult", everyMethodReturnsResult)
}

func (requirements) RUST_REQ7(t *testing.T) {
	runFixtures(t, "RUST_REQ7")
	t.Run("incompleteUnitDoesNotCompile", incompleteUnitDoesNotCompile)
}

func (requirements) RUST_REQ8(t *testing.T) { runFixtures(t, "RUST_REQ8") }

func (requirements) RUST_REQ9(t *testing.T) { runFixtures(t, "RUST_REQ9") }

func (requirements) RUST_REQ10(t *testing.T) {
	runFixtures(t, "RUST_REQ10")
	t.Run("seamsFollowTheUnit", seamsFollowTheUnit)
}

// RUST_REQ11（本体のあるデコレータ）は、形を、まだ決めていない: 単位の対象の op に付けた仕様を、RUST_REQ22 が断る。
func (requirements) RUST_REQ11(t *testing.T) { bodyDecoratorIsRejected(t) }

func (requirements) RUST_REQ12(t *testing.T) {
	runFixtures(t, "RUST_REQ12")
	t.Run("missingCaseDoesNotCompile", missingCaseDoesNotCompile)
	t.Run("noTestkitWithoutTests", noTestkitWithoutTests)
	t.Run("coverage", coverage)
	t.Run("realCoverage", realCoverage)
}

// RUST_REQ13 の、にせものの振る舞い: 言われていないにせもの、言われたにせもの、呼ばれた引数、入口の確かめと is
func (requirements) RUST_REQ13(t *testing.T) {
	runFixtures(t, "RUST_REQ13")
	behaveOnly(t, "testkit", "new_ops_runs_the_real_wiring_on_the_fakes_and_records_the_calls", "a_told_fake_returns_or_throws_what_it_was_told",
		"an_untold_fake_that_returns_a_value_panics_with_its_name", "is_steers_the_predicates_and_the_entry_check_applies_to_the_fake_unit")
}

func (requirements) RUST_REQ14(t *testing.T) { runFixtures(t, "RUST_REQ14") }

func (requirements) RUST_REQ15(t *testing.T) {
	t.Run("sameNamespaceOtherDir", sameNamespaceOtherDir)
	t.Run("readsNothing", readsNothing)
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) RUST_REQ16(t *testing.T) { rejects(t, "rust16", codeCollision) }
func (requirements) RUST_REQ17(t *testing.T) { rejects(t, "rust17", codeModuleName) }
func (requirements) RUST_REQ18(t *testing.T) {
	rejects(t, "rust18", codeOverlap)
	t.Run("piggybackNamedLikeBaseFile", piggybackNamedLikeBaseFile)
}
func (requirements) RUST_REQ19(t *testing.T) { rejects(t, "rust19", codeOption) }
func (requirements) RUST_REQ20(t *testing.T) {
	rejects(t, "rust20", codeSourceDir)
	t.Run("badSourceDir", badSourceDir)
	t.Run("badCrate", badCrate)
	t.Run("otherCrate", otherCrate)
	// 別のプロジェクトから読んだ宣言の、型の置き場の単位が、別のクレートなのに、crate を書いていない
	t.Run("otherProject", func(t *testing.T) { rejects(t, "rust20projects/app", codeSourceDir) })
}
func (requirements) RUST_REQ21(t *testing.T) { rejects(t, "rust21", codeLiteralType) }
func (requirements) RUST_REQ22(t *testing.T) {
	rejects(t, "rust22", codeNoForm)
	t.Run("bind", bindIsRejected)
	// 出力する名前空間に、別のプロジェクトから読んだ宣言がある
	t.Run("otherProject", func(t *testing.T) { rejects(t, "rust22projects/app", codeNoForm) })
}
func (requirements) RUST_REQ23(t *testing.T) { rejects(t, "rust23", codeNoWord) }

// TestEveryFixtureIsRequired は、入力（goldenFixtures）が、どれも、要求のケースを一つ持つこと: req のない入力は、どの要求からも
// 走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{
		"RUST_REQ1": true, "RUST_REQ2": true, "RUST_REQ3": true, "RUST_REQ4": true, "RUST_REQ5": true, "RUST_REQ6": true, "RUST_REQ7": true,
		"RUST_REQ8": true, "RUST_REQ9": true, "RUST_REQ10": true, "RUST_REQ12": true, "RUST_REQ13": true, "RUST_REQ14": true,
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
