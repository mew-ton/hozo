package tests

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"sort"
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
	{"new-product/order-app/phase2b-rules-ui", []string{"browser", "db", "design", "ui", "valid"}},
	{"new-product/order-app/phase3-wired", []string{"browser", "db", "design", "http", "ui", "valid"}},
	{"new-product/order-app/phase4-exceptions", []string{"browser", "db", "design", "http", "ui", "valid"}},
	{"legacy-import/order-app/step1-imported", []string{"db", "design", "http", "valid"}},
	{"legacy-import/order-app/step2-analyzed", []string{"db", "design", "http", "valid"}},
	{"legacy-import/order-app/step3-restructured", []string{"db", "design", "http", "valid"}},
	{"maintenance/order-app/step1-stable", []string{"browser", "db", "design", "http", "ui", "valid"}},
	{"maintenance/order-app/step2-changed", []string{"browser", "db", "design", "http", "ui", "valid"}},
	{"maintenance/order-app/step3-exception-checked", []string{"browser", "db", "design", "http", "ui", "valid"}},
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
		"prd", "prd.actor", "prd.usecase", "prd.business", "prd.contracts", "adr", "spec", "e2e", "fs":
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
