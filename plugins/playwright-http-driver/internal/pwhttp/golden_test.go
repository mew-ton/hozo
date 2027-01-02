package pwhttp

import "testing"

// TestGolden は、出力が、ゴールデン testdata/http/expected/ とバイト単位で同じで、同じ View から同じバイト列を返すこと
// （PLAYWRIGHTHTTP_REQ1・2）。ゴールデンには、出力が使う ts と playwright の出力も並べる: 型の検査と、走らせる確認は、
// plugins/playwright-http-driver/goldens が、この木でする。
func TestGolden(t *testing.T) {
	views := loadViews(t, "http")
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
	compareTree(t, "http", tree)
}

// TestFew は、入力も値もない一歩だけなら $rt と型を引かず、入口を持つ op を使わないアプリの単位に何も出さないこと（PLAYWRIGHTHTTP_REQ1）。
func TestFew(t *testing.T) {
	files, diags := emitViews(t, loadViews(t, "few"))
	for _, d := range diags {
		t.Errorf("診断 %s: %s", d.Code, d.Message)
	}
	compareTree(t, "few", files)
}
