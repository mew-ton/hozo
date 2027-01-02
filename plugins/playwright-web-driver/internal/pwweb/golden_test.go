package pwweb

import "testing"

// TestGolden は、出力が、ゴールデン testdata/web/expected/ とバイト単位で同じで、同じ View から同じバイト列を返すこと
// （PLAYWRIGHTWEB_REQ1〜3）。ゴールデンには、出力が使う ts と playwright の出力も並べる: 型の検査と、Playwright で走らせる確認は、
// plugins/playwright-web-driver/goldens が、この木でする。
func TestGolden(t *testing.T) {
	views := loadViews(t, "web")
	files, diags := emitViews(t, views)
	for _, d := range diags {
		t.Errorf("診断 %s: %s", d.Code, d.Message)
	}
	again, _ := emitViews(t, views)
	for p, content := range files {
		if again[p] != content {
			t.Errorf("%s が、二度目の出力で変わった", p)
		}
	}
	tree := baseFiles(t, views)
	for p, content := range files {
		if _, clash := tree[p]; clash {
			t.Errorf("ts か playwright と同じパス %s を返した", p)
		}
		tree[p] = content
	}
	compareTree(t, "web", tree)
}

// TestFew は、使わない補う関数と import を出さず、@e2e.param のない入力を書かず、入口を持つ op を使わないアプリの単位に何も出さないこと（PLAYWRIGHTWEB_REQ1・2）。
func TestFew(t *testing.T) {
	files, diags := emitViews(t, loadViews(t, "few"))
	for _, d := range diags {
		t.Errorf("診断 %s: %s", d.Code, d.Message)
	}
	compareTree(t, "few", files)
}
