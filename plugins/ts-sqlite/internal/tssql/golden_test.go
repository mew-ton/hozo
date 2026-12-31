package tssql

import "testing"

// TestGolden は、testdata/tables の出力を、ベース ts の出力と並べて、ゴールデンと比べる（TSSQL_REQ1〜3）。
func TestGolden(t *testing.T) {
	views := loadViews(t, "tables")
	files, diags, warnings := emitViews(t, views)
	for _, d := range diags {
		t.Errorf("診断 %s: %s", d.Code, d.Message)
	}
	for _, w := range warnings {
		t.Errorf("warning: %s", w.Message)
	}
	for p, content := range baseFiles(t, views) {
		files[p] = content
	}
	compareTree(t, "tables", files)
}
