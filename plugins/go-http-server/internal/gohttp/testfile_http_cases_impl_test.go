package gohttp

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// httpCasesImpl は、口を満たす型を持つパッケージのテキスト。omit の宣言を、書かない。
func httpCasesImpl(omit string) string {
	var b strings.Builder
	b.WriteString(`package impl

import (
	"testing"

	"example.com/app/gen/api/apitest"
	"example.com/app/gen/bare/baretest"
)

type (
	bareCases  struct{}
	touchCases struct{}
	firstCases struct{}
)

// Run は、口を満たす型を、走らせる関数に渡す。口のメソッドが、一つでも足りなければ、ここで、コンパイルできない。
func Run(t *testing.T) {
	baretest.RunHTTP(t, nil, bareCases{})
	var _ apitest.FirstHTTPCases = firstCases{}
}

`)
	for name, decl := range httpCaseMethods {
		if name != omit {
			b.WriteString(decl + "\n")
		}
	}
	return b.String()
}

// incompleteHTTPCasesDoNotCompile は、インテグレーションテストのケースの漏れが、コンパイルエラーになること（「口の形」「必要なケース」。
// CLAUDE.md「実装の漏れは、コンパイルエラーにする」）: 入口を一つ欠いた HTTPCases、人か AI が書くケース（正常、op を呼ぶ前の失敗）を一つ欠いた
// <Op>HTTPCases は、走らせる関数に渡すところで、コンパイルできない。Hozo が作る、例外のケース（葉が投げる bare.Unknown、type.NotFound など）は、
// 口にないので、書かなくても、コンパイルできる。作れない出どころのケースが、口に出ることは、サンプル shop-server の
// TestIncompleteHTTPCasesAreRejected が、確かめる。
func incompleteHTTPCasesDoNotCompile(t *testing.T) {
	t.Parallel()
	root := writeRoutes(t)
	impl := filepath.Join(root, "impl", "impl.go")

	// すべてのメソッドを持つ型は、コンパイルできる（下の失敗が、ほかの理由でないこと）
	writeFile(t, impl, httpCasesImpl(""))
	if out, err := runGo(t, root, "vet", "./impl"); err != nil {
		t.Fatalf("すべてのケースを持つ実装が、コンパイルできない: %v\n%s", err, out)
	}
	for _, tt := range []struct{ omit, what string }{
		{"bareCases.Touch", "入口 touch のケース"},
		{"bareCases.ViaAlias", "入口 viaAlias のケース"},
		{"touchCases.OK", "入口 touch の、正常のケース"},
		{"firstCases.OK", "入口 first の、正常のケース"},
		{"firstCases.BadRequest", "入口 first の、op を呼ぶ前の失敗のケース"},
	} {
		method := tt.omit[strings.IndexByte(tt.omit, '.')+1:]
		writeFile(t, impl, httpCasesImpl(tt.omit))
		out, err := runGo(t, root, "vet", "./impl")
		if err == nil {
			t.Errorf("%sを持たない実装が、コンパイルできた", tt.what)
			continue
		}
		if !strings.Contains(out, "missing method "+method) {
			t.Errorf("%sを持たない実装のコンパイルエラーが、足りないメソッド %s を示さない:\n%s", tt.what, method, out)
		}
	}
}

// httpCaseDir は GOHTTP_REQ15 の条件: 基底も、テストのパッケージを作る出力（葉の op がある）では、基底が GO_REQ18 を返すので、重ねて返さない。
// 置き場が要るので、module がないときも、返さない（基底が GO_REQ22 を返す）。
func httpCaseDir(t *testing.T) {
	views := loadViews(t, "gohttp21")
	_, diags, _ := emitViews(t, newRoot(t), views)
	if len(diags) != 1 || diags[0].Code != codeHTTPTestDir || ir.Val(diags[0].At) != "n.first" {
		t.Errorf("診断 = %+v, want n.first の GOHTTP_REQ15 が一つ（m は、基底が GO_REQ18 を返す）", diags)
	}
	if _, diags, _ = emitViews(t, "", noModule(views)); len(diags) != 0 {
		t.Errorf("module がないとき: 診断 = %+v, want なし", diags)
	}
}
