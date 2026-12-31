package godesign

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/go-design/internal/spec/godesigntest"
)

// TestRequirements は、go-design 自身の要求（plugins/go-design/spec/go-design.hozo の hozo.godesign.Requirement）と、語彙 prd の約束
// （plugins/design/spec/prd.hozo の prd.contracts.RequirementTests と prd.contracts.FlowTests）を、仕様から作った口
// （godesigntest.RunRequirements。作るのは、go-design 自身）で走らせる。要求を足せば、requirements のメソッドを書くまで、ここが
// コンパイルできない。
func TestRequirements(t *testing.T) {
	godesigntest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。確かめる中身は golden_test.go の関数。
type requirements struct{}

func (requirements) GODESIGN_REQ1(t *testing.T) {
	t.Run("unitTargets", unitTargets)
	t.Run("warnNothing", warnNothing)
}

func (requirements) GODESIGN_REQ2(t *testing.T) {
	t.Run("golden", func(t *testing.T) { golden(t, true) })
	t.Run("publicNames", publicNames)
}

func (requirements) GODESIGN_REQ3(t *testing.T) {
	t.Run("golden", func(t *testing.T) { golden(t, false) })
	t.Run("behavior", flowBehavior)
	t.Run("mismatch", flowMismatch)
	t.Run("incomplete", func(t *testing.T) { incomplete(t, flowOmissions) })
}

func (requirements) GODESIGN_REQ4(t *testing.T) {
	t.Run("golden", func(t *testing.T) { golden(t, false) })
	t.Run("behavior", requirementBehavior)
	t.Run("incomplete", func(t *testing.T) { incomplete(t, requirementOmissions) })
}

func (requirements) GODESIGN_REQ5(t *testing.T) {
	t.Run("golden", func(t *testing.T) { golden(t, false) })
	t.Run("warnUnreferenced", warnUnreferenced)
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) GODESIGN_REQ6(t *testing.T) { rejects(t, "godesign1", codeFlowExport) }
func (requirements) GODESIGN_REQ7(t *testing.T) {
	rejects(t, "godesign2", codeFlowShape)
	t.Run("messages", flowShapeMessages)
}
func (requirements) GODESIGN_REQ8(t *testing.T)  { rejects(t, "godesign3", codeFlowCalls) }
func (requirements) GODESIGN_REQ9(t *testing.T)  { rejects(t, "godesign4", codeFlowHome) }
func (requirements) GODESIGN_REQ10(t *testing.T) { rejects(t, "godesign5", codeOption) }
func (requirements) GODESIGN_REQ11(t *testing.T) { rejects(t, "godesign6", codeTestName) }
func (requirements) GODESIGN_REQ15(t *testing.T) { rejects(t, "godesign8", codeFlowBy) }
func (requirements) GODESIGN_REQ12(t *testing.T) {
	rejects(t, "godesign7", codeTestDir)
	t.Run("skipped", testDirSkipped)
}

// ---- 断らずに、warning で知らせる要求

func (requirements) GODESIGN_REQ13(t *testing.T) { warnNothing(t) }
func (requirements) GODESIGN_REQ14(t *testing.T) { warnUnreferenced(t) }

// ---- 語彙 prd の、言語に依らない約束（plugins/design/spec/prd.hozo の prd.contracts.RequirementTests）

func (requirements) Selection(t *testing.T) {
	t.Run("golden", func(t *testing.T) { golden(t, false) })
	t.Run("rejects", func(t *testing.T) { rejects(t, "godesign5", codeOption) })
}

func (requirements) Traces(t *testing.T)       { golden(t, false) }
func (requirements) Empty(t *testing.T)        { warnNothing(t) }
func (requirements) Unreferenced(t *testing.T) { warnUnreferenced(t) }

// ---- 語彙 prd の、言語に依らない約束（plugins/design/spec/prd.hozo の prd.contracts.FlowTests）

func (requirements) Flows(t *testing.T) {
	t.Run("unitTargets", unitTargets)
	t.Run("golden", func(t *testing.T) { golden(t, false) })
}

func (requirements) Run(t *testing.T) {
	t.Run("behavior", flowBehavior)
	t.Run("mismatch", flowMismatch)
}

func (requirements) Export(t *testing.T) { rejects(t, "godesign1", codeFlowExport) }
func (requirements) Wiring(t *testing.T) { rejects(t, "godesign2", codeFlowShape) }
func (requirements) Calls(t *testing.T)  { rejects(t, "godesign3", codeFlowCalls) }
func (requirements) Home(t *testing.T)   { rejects(t, "godesign4", codeFlowHome) }
func (requirements) By(t *testing.T)     { rejects(t, "godesign8", codeFlowBy) }
