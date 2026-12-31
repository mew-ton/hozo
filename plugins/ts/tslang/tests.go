package tslang

// TestsFile は、出力 (U, N) の単体テストの枠のファイルの名前（TS_REQ26）。
const TestsFile = "tests.ts"

// 単体テストの枠の名前（TS_REQ26〜28、TS_REQ30）。
const (
	TestOption     = "test"
	LeafCasesIface = "LeafCases"
	RunLeavesFunc  = "runLeaves"
	SeamCasesIface = "SeamCases"
	RunSeamsFunc   = "runSeams"
)

// TestRunners は、オプション test に書ける値（TS_REQ26）。最初が、書かないときの値。
var TestRunners = []string{"vitest", "node:test", "bun:test"}

// ExamplesIface は、分類 c の例を受け取る口の名前（TS_REQ28）。
func ExamplesIface(c string) string { return c + "Examples" }

// RunFunc は、分類 c のテストを走らせる関数の名前（TS_REQ28）。
func RunFunc(c string) string { return "run" + upper(c) }
