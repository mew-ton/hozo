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
// 走らせ、ケースに固有の確かめを足す。確かめるのは、実装した形だけ: 要求にあるが、まだ実装していない形は、TestNotYet が、断られる
// ことを確かめる。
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

// RUST_REQ12（単体テストの口）と RUST_REQ13（テストのにせもの）は、形を、まだ決めていない: 基底は、そのためのファイルを、出さない。
func (requirements) RUST_REQ12(t *testing.T) { onlyBaseFiles(t) }
func (requirements) RUST_REQ13(t *testing.T) { onlyBaseFiles(t) }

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
	t.Run("otherCrate", otherCrate)
}
func (requirements) RUST_REQ21(t *testing.T) { rejects(t, "rust21", codeLiteralType) }
func (requirements) RUST_REQ22(t *testing.T) {
	rejects(t, "rust22", codeNoForm)
	t.Run("bind", bindIsRejected)
}
func (requirements) RUST_REQ23(t *testing.T) { rejects(t, "rust23", codeNoWord) }

// TestEveryFixtureIsRequired は、入力（goldenFixtures）が、どれも、要求のケースを一つ持つこと: req のない入力は、どの要求からも
// 走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{
		"RUST_REQ1": true, "RUST_REQ2": true, "RUST_REQ3": true, "RUST_REQ4": true, "RUST_REQ5": true, "RUST_REQ6": true, "RUST_REQ7": true,
		"RUST_REQ8": true, "RUST_REQ9": true, "RUST_REQ10": true, "RUST_REQ14": true,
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
