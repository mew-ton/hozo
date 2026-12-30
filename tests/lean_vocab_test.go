package tests

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestLeanVocabulary は、@lean.designProof が、分類と要件のケースに、Lean を書き出す単位がなくても警告なしで付き、
// ほかの宣言と、文字列でない引数では誤りになることを確かめる。
func TestLeanVocabulary(t *testing.T) {
	const config = "[hozo]\nsources = [\"app.hozo\"]\nvocabularies = [\"design\", \"lean\"]\n\n" +
		"[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"app\"\ntranspilers = [\"go\"]\nout = \"gen\"\n"
	cases := []struct {
		name string
		src  string
		want string // 標準出力の最後の行に含まれるか、誤りのコード
	}{
		{"classify and requirement", `namespace app {
  model Shipment { id: string; }
  classify Requirement of never {
    @lean.designProof("Proofs.picked_stays")
    STOCK_1;
  }
  @lean.designProof("Proofs.gathered_exactlyOne", "Proofs.other")
  @prd.satisfies(Requirement.STOCK_1)
  classify Gathered of Shipment { Complete; Awaiting; }
}
`, "0 errors, 0 warnings"},
		{"applied to model", `namespace app {
  @lean.designProof("Proofs.x")
  model Shipment { id: string; }
}
`, "error[DEC_REQ1]"},
		{"applied to case of a classification with a subject", `namespace app {
  model Shipment { id: string; }
  classify Gathered of Shipment {
    @lean.designProof("Proofs.x")
    Complete;
    Awaiting;
  }
}
`, "error[DEC_REQ1]"},
		{"non-string theorem", `namespace app {
  model Shipment { id: string; }
  @lean.designProof(1)
  classify Gathered of Shipment { Complete; Awaiting; }
}
`, "error[TYPE_REQ4]"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			dir := t.TempDir()
			for name, content := range map[string]string{"hozo.toml": config, "app.hozo": tc.src} {
				if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
					t.Fatal(err)
				}
			}
			var stdout, stderr bytes.Buffer
			code := hozocCorpus(t, dir, []string{"build", "--no-emit"}, &stdout, &stderr)
			out := stdout.String() + stderr.String()
			if !strings.Contains(out, tc.want) {
				t.Fatalf("%q がない（終了コード %d）:\n%s", tc.want, code, out)
			}
			if wantOK := !strings.HasPrefix(tc.want, "error"); wantOK != (code == 0) {
				t.Fatalf("終了コード %d:\n%s", code, out)
			}
		})
	}
}
