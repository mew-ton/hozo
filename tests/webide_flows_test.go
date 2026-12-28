package tests

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const webIDEFlowsDir = "../web/ide/testdata/flows"

type flowSnapshotSpec struct {
	relDir       string
	vocabularies []string
}

var webIDEFlowSnapshots = []flowSnapshotSpec{
	{"new-product/order-app/phase1-concept", []string{"design"}},
	{"new-product/order-app/phase2a-structure", []string{"db", "design", "valid"}},
	{"new-product/order-app/phase2b-rules-ui", []string{"browser", "db", "design", "valid"}},
	{"new-product/order-app/phase3-wired", []string{"browser", "db", "design", "http", "valid"}},
	{"new-product/order-app/phase4-exceptions", []string{"browser", "db", "design", "http", "valid"}},
	{"legacy-import/order-app/step1-imported", []string{"db", "design", "http", "valid"}},
	{"legacy-import/order-app/step2-analyzed", []string{"db", "design", "http", "valid"}},
	{"legacy-import/order-app/step3-restructured", []string{"db", "design", "http", "valid"}},
	{"maintenance/order-app/step1-stable", []string{"browser", "db", "design", "http", "valid"}},
	{"maintenance/order-app/step2-changed", []string{"browser", "db", "design", "http", "valid"}},
	{"maintenance/order-app/step3-exception-checked", []string{"browser", "db", "design", "http", "valid"}},
}

// TestWebIDEFlowSnapshots は Web IDE 業務フローのフェーズ別ゴールデン期待値群について、
// 各スナップショットの独立検査通過とフェーズ進行に伴う IR・到達例外・ハーネス段の変化を検証する。
func TestWebIDEFlowSnapshots(t *testing.T) {
	t.Run("AllSnapshotsRegistered", func(t *testing.T) {
		var discovered []string
		err := filepath.WalkDir(webIDEFlowsDir, func(path string, d os.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if !d.IsDir() && d.Name() == configFile {
				rel, err := filepath.Rel(webIDEFlowsDir, filepath.Dir(path))
				if err != nil {
					return err
				}
				discovered = append(discovered, filepath.ToSlash(rel))
			}
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
		sort.Strings(discovered)

		registered := make([]string, len(webIDEFlowSnapshots))
		for i, s := range webIDEFlowSnapshots {
			registered[i] = s.relDir
		}
		sort.Strings(registered)

		if !slices.Equal(discovered, registered) {
			t.Fatalf("検出されたスナップショット一覧と登録一覧が一致しない:\n  検出: %v\n  登録: %v", discovered, registered)
		}
	})

	t.Run("BuildNoEmit", func(t *testing.T) {
		for _, snap := range webIDEFlowSnapshots {
			t.Run(snap.relDir, func(t *testing.T) {
				dir := filepath.Join(webIDEFlowsDir, filepath.FromSlash(snap.relDir))
				var stdout, stderr bytes.Buffer
				code := hozocMainIn(t, dir, []string{"build", "--no-emit", "--format", "json"}, &stdout, &stderr)
				if code != 0 {
					t.Fatalf("hozoc build --no-emit の終了コード %d:\nstdout:\n%s\nstderr:\n%s", code, stdout.String(), stderr.String())
				}
				var res struct {
					Warnings []struct {
						Code    string `json:"code"`
						Message string `json:"message"`
					} `json:"warnings"`
				}
				if err := json.Unmarshal(stdout.Bytes(), &res); err != nil {
					t.Fatalf("JSON 出力の解析に失敗: %v\nstdout:\n%s", err, stdout.String())
				}
				if len(res.Warnings) != 0 {
					t.Errorf("warning が %d 件発生した（0 件を期待）: %+v", len(res.Warnings), res.Warnings)
				}
			})
		}
	})

	t.Run("NewProductProgression", func(t *testing.T) {
		p1 := loadFlowSnapshotIR(t, "new-product/order-app/phase1-concept")
		p2a := loadFlowSnapshotIR(t, "new-product/order-app/phase2a-structure")
		p2b := loadFlowSnapshotIR(t, "new-product/order-app/phase2b-rules-ui")
		p3 := loadFlowSnapshotIR(t, "new-product/order-app/phase3-wired")
		p4 := loadFlowSnapshotIR(t, "new-product/order-app/phase4-exceptions")

		// Phase 1: 要求・アクター・空ユースケース・業務フローのみ（到達例外 0、状態 0）
		assertOpExceptions(t, p1, "ordering.place")
		assertOpExceptions(t, p1, "payment.begin")
		assertOpExceptions(t, p1, "payment.prepayExpiring")
		assertOpExceptions(t, p1, "notice.accepted")
		if got := countUserStates(p1); got != 0 {
			t.Errorf("phase1 の state 数 = %d, want 0", got)
		}

		// Phase 2a: 型・状態・ドメイン例外・契約付き葉 op が出現（HTTP outer throws は未出現）
		assertOpExceptions(t, p2a, "ordering.place", "ordering.OutOfStock", "ordering.UnknownProduct")
		assertOpExceptions(t, p2a, "payment.begin", "payment.ProviderUnavailable")
		assertOpExceptions(t, p2a, "payment.prepayExpiring", "payment.HoldExpired")
		assertOpExceptions(t, p2a, "notice.accepted", "notice.Undelivered")
		if got := countUserStates(p2a); got < 2 {
			t.Errorf("phase2a の state 数 = %d, want >= 2", got)
		}

		// Phase 2b: 状態遷移（行遷移）・DMN 意味的分類・IFML UI が追加
		if got := countRowTransitions(p2b); got < 6 {
			t.Errorf("phase2b の行遷移 effect 数 = %d, want >= 6", got)
		}
		if findOp(t, p2b, "storefront.onPlaceOrder") == nil {
			t.Fatal("phase2b に storefront.onPlaceOrder がない")
		}

		// Phase 3: 正常系配線＋HTTP 境界設定により outer throws とドメイン例外が未対処のまま入口へ出揃う
		assertOpExceptions(t, p3, "notice.accepted", "mailer.Undelivered")
		assertOpExceptions(t, p3, "payment.begin", "http.NetworkError", "http.ServerError")
		assertOpExceptions(t, p3, "payment.prepayExpiring", "http.NetworkError", "http.ServerError", "psp.HoldExpired")
		assertOpExceptions(t, p3, "storefront.openCheckout", "http.NetworkError", "http.ServerError")
		assertOpExceptions(t, p3, "storefront.onPlaceOrder",
			"http.NetworkError", "http.ServerError", "mailer.Undelivered", "ordering.OutOfStock", "ordering.UnknownProduct")
		if hasTryStmt(findOp(t, p3, "payment.prepay")) {
			t.Error("phase3 の payment.prepay にまだ try-catch がないことを期待")
		}

		// Phase 4: 例外設計表による境界デコレータ・try-catch・doc コメント適用で未対処例外を解消
		assertOpExceptions(t, p4, "notice.accepted")
		assertOpExceptions(t, p4, "payment.begin", "payment.ProviderUnavailable")
		assertOpExceptions(t, p4, "payment.prepayExpiring")
		assertOpExceptions(t, p4, "storefront.openCheckout")
		assertOpExceptions(t, p4, "storefront.onPlaceOrder")
		if !hasTryStmt(findOp(t, p4, "payment.prepay")) {
			t.Error("phase4 の payment.prepay に try-catch による例外処理がない")
		}
		assertHasDecorator(t, findOp(t, p4, "notice.accepted"), "notice.bestEffort")
		assertHasDecorator(t, findOp(t, p4, "payment.openSession"), "payment.failsAs")
		assertHasDecorator(t, findOp(t, p4, "storefront.openCheckout"), "storefront.unavailableOnFailure")
		assertHasDecorator(t, findOp(t, p4, "storefront.onPlaceOrder"), "storefront.recover")
		assertHasThrowsDoc(t, findOp(t, p4, "shopApi.checkout"), "ordering.UnknownProduct", "ordering.OutOfStock", "payment.ProviderUnavailable")

		// ハーネス段（段 1 → 段 4）の段階的上昇を検証
		h1 := measureHarness(p1)
		h2a := measureHarness(p2a)
		h2b := measureHarness(p2b)
		h3 := measureHarness(p3)
		h4 := measureHarness(p4)

		if h1.level1 == 0 || h1.level2 != 0 || h1.level4Domain != 0 {
			t.Errorf("phase1 ハーネス分布が期待と違う: %+v", h1)
		}
		if h2a.level2 <= h1.level2 || h2a.level3 <= h1.level3 || h2a.level4Domain <= h1.level4Domain {
			t.Errorf("phase1 -> phase2a で段 2〜4 が上昇していない: p1=%+v p2a=%+v", h1, h2a)
		}
		if h2b.level2 <= h2a.level2 || h2b.level3 <= h2a.level3 {
			t.Errorf("phase2a -> phase2b で状態・UI 要素（段 2〜3）が増えていない: p2a=%+v p2b=%+v", h2a, h2b)
		}
		if h3.level4Domain <= h2b.level4Domain {
			t.Errorf("phase2b -> phase3 で正常系配線・語彙境界による段 4 が上昇していない: p2b=%+v p3=%+v", h2b, h3)
		}
		if h4.level4Domain < h3.level4Domain {
			t.Errorf("phase3 -> phase4 で段 4 が低下している: p3=%+v p4=%+v", h3, h4)
		}
		if h4.unhandledBoundaryExceptions >= h3.unhandledBoundaryExceptions || h4.unhandledBoundaryExceptions != 0 {
			t.Errorf("phase3 -> phase4 で入口の未対処例外が 0 に解消されていない: p3=%d p4=%d",
				h3.unhandledBoundaryExceptions, h4.unhandledBoundaryExceptions)
		}
	})

	t.Run("LegacyImportProgression", func(t *testing.T) {
		s1 := loadFlowSnapshotIR(t, "legacy-import/order-app/step1-imported")
		s2 := loadFlowSnapshotIR(t, "legacy-import/order-app/step2-analyzed")
		s3 := loadFlowSnapshotIR(t, "legacy-import/order-app/step3-restructured")

		// Step 1: モノリス単一境界で HTTP 入口→effect 直結と同一名前空間の自己 HTTP 呼び出しが存在
		if got := countHTTPDirectEffectCalls(s1); got == 0 {
			t.Errorf("step1-imported で HTTP 入口→effect 直結違反を検出できない（got %d）", got)
		}
		if got := countSameNamespaceHTTPLoopbacks(s1); got == 0 {
			t.Errorf("step1-imported で同一名前空間の自己 API ループバックを検出できない（got %d）", got)
		}
		if findNamespace(s1, "architecture") != nil {
			t.Error("step1-imported にまだ architecture 名前空間がないことを期待")
		}

		// Step 2: 目標境界 architecture が追加され課題が可視化されている
		if findNamespace(s2, "architecture") == nil {
			t.Error("step2-analyzed に目標境界 architecture 名前空間がない")
		}

		// Step 3: 境界分割・ロバストネス違反解消・自己 API ループバック解消・例外境界変換が完了
		for _, ns := range []string{"ordering", "payment", "shopApi", "psp"} {
			if findNamespace(s3, ns) == nil {
				t.Errorf("step3-restructured に分割先名前空間 %s がない", ns)
			}
		}
		if got := countHTTPDirectEffectCalls(s3); got != 0 {
			t.Errorf("step3-restructured に HTTP 入口→effect 直結違反が残っている: %d", got)
		}
		if got := countSameNamespaceHTTPLoopbacks(s3); got != 0 {
			t.Errorf("step3-restructured に自己 API ループバックが残っている: %d", got)
		}
		assertOpExceptions(t, s3, "payment.begin", "payment.ProviderUnavailable")
	})

	t.Run("MaintenanceProgression", func(t *testing.T) {
		m1 := loadFlowSnapshotIR(t, "maintenance/order-app/step1-stable")
		m2 := loadFlowSnapshotIR(t, "maintenance/order-app/step2-changed")
		m3 := loadFlowSnapshotIR(t, "maintenance/order-app/step3-exception-checked")

		// Stable: 未対処例外 0 件
		assertOpExceptions(t, m1, "storefront.onPlaceOrder")
		// Changed: クーポン変更採択直後は coupon.CouponExpired が未対処で到達
		assertOpExceptions(t, m2, "storefront.onPlaceOrder", "coupon.CouponExpired")
		// ExceptionChecked: 再点検で @recover と doc コメントを追加し未対処例外 0 件へ復帰
		assertOpExceptions(t, m3, "storefront.onPlaceOrder")
		assertHasThrowsDoc(t, findOp(t, m3, "shopApi.checkout"), "coupon.CouponExpired", "ordering.OutOfStock")
	})
}

func loadFlowSnapshotIR(t *testing.T, relDir string) *ir.Program {
	t.Helper()
	var vocabs []string
	for _, s := range webIDEFlowSnapshots {
		if s.relDir == relDir {
			vocabs = s.vocabularies
			break
		}
	}
	if vocabs == nil {
		t.Fatalf("未登録のスナップショット: %s", relDir)
	}
	specDir := filepath.Join(webIDEFlowsDir, filepath.FromSlash(relDir), "spec")
	spec := hozotest.Spec(t, specDir, hozotest.Options{
		PluginDirs:   []string{repoPlugins(t)},
		Vocabularies: vocabs,
	})
	return &spec.Program
}

func isVocabNamespace(ns *ir.Namespace) bool {
	switch ns.Name {
	case "browser", "browser.page", "db", "db.contracts", "http", "http.contracts", "valid", "valid.contracts",
		"prd", "prd.actor", "prd.usecase", "prd.business", "prd.contracts", "adr", "spec", "fs":
		return true
	}
	return false
}

func findNamespace(prog *ir.Program, name string) *ir.Namespace {
	for i := range prog.Namespaces {
		if prog.Namespaces[i].Name == name {
			return &prog.Namespaces[i]
		}
	}
	return nil
}

func findOp(t *testing.T, prog *ir.Program, fqn string) *ir.Op {
	t.Helper()
	for i := range prog.Namespaces {
		for _, d := range prog.Namespaces[i].Decls {
			if op, ok := d.(ir.Op); ok && op.Name == fqn {
				return &op
			}
		}
	}
	return nil
}

func assertOpExceptions(t *testing.T, prog *ir.Program, fqn string, want ...string) {
	t.Helper()
	op := findOp(t, prog, fqn)
	if op == nil {
		t.Fatalf("op %s が見つからない", fqn)
	}
	got := append([]string(nil), op.Signature.Exceptions...)
	sort.Strings(got)
	expected := append([]string(nil), want...)
	sort.Strings(expected)
	if !slices.Equal(got, expected) {
		t.Errorf("%s の到達例外 = %v, want %v", fqn, got, expected)
	}
}

func assertHasDecorator(t *testing.T, op *ir.Op, decName string) {
	t.Helper()
	if op == nil {
		t.Fatalf("op が nil（期待デコレータ: %s）", decName)
	}
	for _, d := range op.Decorators {
		if d.Decorator == decName || (d.Via != nil && *d.Via == decName) {
			return
		}
	}
	t.Errorf("%s にデコレータ %s が付いていない", op.Name, decName)
}

func assertHasThrowsDoc(t *testing.T, op *ir.Op, wantNames ...string) {
	t.Helper()
	if op == nil {
		t.Fatal("op が nil")
	}
	if op.Description == nil {
		t.Fatalf("%s に doc コメントがない", op.Name)
	}
	got := map[string]bool{}
	for _, th := range op.Description.Throws {
		if strings.TrimSpace(th.Text) != "" {
			got[th.Exception] = true
		}
	}
	for _, name := range wantNames {
		if !got[name] {
			t.Errorf("%s の @throws doc コメントに %s の方針記述がない（got=%v）", op.Name, name, got)
		}
	}
}

func countUserStates(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if _, ok := d.(ir.State); ok {
				n++
			}
		}
	}
	return n
}

func countRowTransitions(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if eff, ok := d.(ir.Effect); ok && eff.Row != nil {
				n++
			}
		}
	}
	return n
}

func hasTryStmt(op *ir.Op) bool {
	if op == nil || op.Body == nil {
		return false
	}
	return stmtsContainTry(op.Body.Statements)
}

func stmtsContainTry(stmts []ir.Statement) bool {
	for _, st := range stmts {
		switch s := st.(type) {
		case ir.TryStmt:
			return true
		case ir.ForStmt:
			if stmtsContainTry(s.Body) {
				return true
			}
		case ir.MatchStmt:
			for _, arm := range s.Match.Arms {
				if blk, ok := arm.Body.(ir.BlockBody); ok && stmtsContainTry(blk.Statements) {
					return true
				}
			}
		}
	}
	return false
}

type harnessSummary struct {
	level1                      int
	level2                      int
	level3                      int
	level4Domain                int
	unhandledBoundaryExceptions int
}

// measureHarness は仕様 IR の各要素をハーネス段 1〜4 へ分類して集計する。
// 業務フロー名前空間（flows）は段 4 の進捗比較から除き、プロダクト本体の設計成熟度を測る。
func measureHarness(prog *ir.Program) harnessSummary {
	var h harnessSummary
	boundaryTargets := map[string]bool{
		"notice.accepted":         true,
		"payment.prepayExpiring":  true,
		"storefront.openCheckout": true,
		"storefront.onPlaceOrder": true,
	}
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			switch decl := d.(type) {
			case ir.Classify:
				switch decl.DecidedBy.(type) {
				case ir.DecidedByNone:
					h.level1++
				case ir.DecidedByPredicate:
					h.level3++
				case ir.DecidedByType:
					if ns.Name != "flows" {
						h.level4Domain++
					}
				}
			case ir.Scalar:
				if hasDecoratorPrefix(decl.Decorators, "valid.") {
					h.level4Domain++
				} else {
					h.level2++
				}
			case ir.Model:
				h.level2++
				for _, f := range decl.Fields {
					if hasDecoratorPrefix(f.Decorators, "valid.") || hasDecoratorPrefix(f.Decorators, "db.") {
						h.level4Domain++
					}
				}
			case ir.Union, ir.State, ir.Exception:
				h.level2++
			case ir.Read:
				if hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Effect:
				if hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Decorator:
				if decl.Body != nil {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Op:
				if boundaryTargets[decl.Name] {
					h.unhandledBoundaryExceptions += len(decl.Signature.Exceptions)
				}
				if ns.Name == "flows" {
					continue
				}
				if decl.Body != nil || hasDecoratorPrefix(decl.Decorators, "http.") || hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else if len(decl.Params) == 0 && decl.Returns == nil && len(decl.Throws) == 0 && len(decl.Reads) == 0 && len(decl.Effects) == 0 {
					h.level1++
				} else {
					h.level3++
				}
			}
		}
	}
	return h
}

func hasDecoratorPrefix(decs []ir.Application, prefix string) bool {
	for _, d := range decs {
		if strings.HasPrefix(d.Decorator, prefix) {
			return true
		}
	}
	return false
}

// countHTTPDirectEffectCalls は @http.* 入口 op の配線が直接 effect fn を呼んでいる件数を数える。
func countHTTPDirectEffectCalls(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			op, ok := d.(ir.Op)
			if !ok || op.Body == nil || !hasDecoratorPrefix(op.Decorators, "http.") {
				continue
			}
			for _, callee := range collectCallees(op.Body.Statements) {
				if _, isEff := callee.(ir.EffectCallee); isEff {
					n++
				}
			}
		}
	}
	return n
}

// countSameNamespaceHTTPLoopbacks は同一名前空間内の @http.* 入口同士を直接呼び出している件数を数える。
func countSameNamespaceHTTPLoopbacks(prog *ir.Program) int {
	httpOps := map[string]string{}
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if op, ok := d.(ir.Op); ok && hasDecoratorPrefix(op.Decorators, "http.") {
				httpOps[op.Name] = ns.Name
			}
		}
	}
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			op, ok := d.(ir.Op)
			if !ok || op.Body == nil || !hasDecoratorPrefix(op.Decorators, "http.") {
				continue
			}
			for _, callee := range collectCallees(op.Body.Statements) {
				if oc, isOp := callee.(ir.OpCallee); isOp {
					if targetNS, ok := httpOps[oc.Op]; ok && targetNS == ns.Name {
						n++
					}
				}
			}
		}
	}
	return n
}

func collectCallees(stmts []ir.Statement) []ir.Callee {
	var out []ir.Callee
	for _, st := range stmts {
		switch s := st.(type) {
		case ir.CallStmt:
			out = append(out, s.Call.Callee)
		case ir.ValStmt:
			if s.Expr != nil {
				out = append(out, collectExprCallees(s.Expr)...)
			}
		case ir.ReturnStmt:
			if s.Expr != nil {
				out = append(out, collectExprCallees(s.Expr)...)
			}
		case ir.MatchStmt:
			for _, arm := range s.Match.Arms {
				if blk, ok := arm.Body.(ir.BlockBody); ok {
					out = append(out, collectCallees(blk.Statements)...)
					if blk.Value != nil {
						out = append(out, collectExprCallees(blk.Value)...)
					}
				} else if expr, ok := arm.Body.(ir.Expr); ok {
					out = append(out, collectExprCallees(expr)...)
				}
			}
		case ir.ForStmt:
			out = append(out, collectCallees(s.Body)...)
		case ir.TryStmt:
			out = append(out, collectCallees(s.Body)...)
			out = append(out, collectCallees(s.Catch.Body)...)
		}
	}
	return out
}

func collectExprCallees(expr ir.Expr) []ir.Callee {
	switch e := expr.(type) {
	case ir.CallExpr:
		return []ir.Callee{e.Call.Callee}
	case ir.MatchExpr:
		var out []ir.Callee
		for _, arm := range e.Match.Arms {
			if blk, ok := arm.Body.(ir.BlockBody); ok {
				out = append(out, collectCallees(blk.Statements)...)
				if blk.Value != nil {
					out = append(out, collectExprCallees(blk.Value)...)
				}
			} else if sub, ok := arm.Body.(ir.Expr); ok {
				out = append(out, collectExprCallees(sub)...)
			}
		}
		return out
	}
	return nil
}
