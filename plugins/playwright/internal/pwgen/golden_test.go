package pwgen

import "testing"

// TestGolden は、出力が、ゴールデン testdata/flows/expected/ とバイト単位で同じで、同じ View から同じバイト列を返すこと
// （PLAYWRIGHT_REQ1〜5・15）。ゴールデンには、出力が使うベース ts と ts-sqlite の出力も並べる: 型の検査と、Playwright で走らせる確認は、
// plugins/playwright/goldens が、この木でする。
func TestGolden(t *testing.T) {
	views := loadViews(t, "flows")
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
			t.Errorf("ベース ts か ts-sqlite と同じパス %s を返した", p)
		}
		tree[p] = content
	}
	compareTree(t, "flows", tree)
}
