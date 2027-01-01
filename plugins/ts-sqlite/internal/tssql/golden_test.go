package tssql

import "testing"

// TestGolden は、testdata/<名前> の出力を、ベース ts の出力と並べて、ゴールデンと比べる（TSSQL_REQ1〜3・10〜13・16）。
func TestGolden(t *testing.T) {
	for _, name := range []string{"tables", "seams"} {
		t.Run(name, func(t *testing.T) {
			views := loadViews(t, name)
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
			compareTree(t, name, files)
		})
	}
}
