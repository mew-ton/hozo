package tests

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestL10nVocabulary は l10n 語彙の @l10n.label(lang, text) が ambient 値に対して正しく解決され、
// ambient 以外や不正な引数でエラーになることを検証する。
func TestL10nVocabulary(t *testing.T) {
	t.Run("ValidUsages", func(t *testing.T) {
		dir := t.TempDir()
		write := func(name, content string) {
			t.Helper()
			if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		write("hozo.toml", "[hozo]\nsources = [\"app.hozo\"]\nvocabularies = [\"l10n\"]\n")
		write("app.hozo", `namespace app {
  /** ハーネスレベルのラベル */
  @l10n.label("en", "Harness Level")
  @l10n.label("ja", "ハーネスレベル")
  ambient harnessLevel: string;

  @l10n.label(lang: "en", text: "Slot")
  @l10n.label(lang: "ja", text: "枠")
  ambient slot: string;
}
`)
		var stdout, stderr bytes.Buffer
		code := hozocCorpus(t, dir, []string{"build", "--no-emit", "--format", "json"}, &stdout, &stderr)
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

		spec := hozotest.Spec(t, dir, hozotest.Options{
			PluginDirs:   []string{repoPlugins(t)},
			Vocabularies: []string{"l10n"},
			Sources:      []string{"app.hozo"},
		})
		appNS := findNamespace(&spec.Program, "app")
		if appNS == nil {
			t.Fatal("名前空間 app が IR にない")
		}
		got := map[string]int{}
		for _, d := range appNS.Decls {
			if am, ok := d.(ir.Ambient); ok {
				for _, app := range am.Decorators {
					if app.Decorator != "l10n.label" {
						t.Errorf("%s のデコレータ = %q, want %q", am.Name, app.Decorator, "l10n.label")
					}
				}
				got[am.Name] = len(am.Decorators)
			}
		}
		for name, want := range map[string]int{"app.harnessLevel": 2, "app.slot": 2} {
			if got[name] != want {
				t.Errorf("%s の @l10n.label 数 = %d, want %d", name, got[name], want)
			}
		}
	})

	t.Run("RejectsInvalidTargetsAndArgs", func(t *testing.T) {
		cases := []struct {
			name     string
			src      string
			wantCode string
		}{
			{
				name: "applied to model",
				src: `namespace app {
  @l10n.label("en", "Order")
  model Order { id: string; }
}
`,
				wantCode: "DEC_REQ1",
			},
			{
				name: "applied to state",
				src: `namespace app {
  @l10n.label("en", "Count")
  state count: int;
}
`,
				wantCode: "DEC_REQ1",
			},
			{
				name: "applied to classify case",
				src: `namespace app {
  classify Term of never {
    @l10n.label("en", "Harness Level")
    HarnessLevel;
  }
}
`,
				wantCode: "DEC_REQ1",
			},
			{
				name: "missing text argument",
				src: `namespace app {
  @l10n.label("en")
  ambient msg: string;
}
`,
				wantCode: "DEC_REQ11",
			},
			{
				name: "non-string text argument",
				src: `namespace app {
  @l10n.label("en", 123)
  ambient msg: string;
}
`,
				wantCode: "TYPE_REQ4",
			},
		}
		for _, tc := range cases {
			t.Run(tc.name, func(t *testing.T) {
				dir := t.TempDir()
				if err := os.WriteFile(filepath.Join(dir, "hozo.toml"), []byte("[hozo]\nsources = [\"app.hozo\"]\nvocabularies = [\"l10n\"]\n"), 0o644); err != nil {
					t.Fatal(err)
				}
				if err := os.WriteFile(filepath.Join(dir, "app.hozo"), []byte(tc.src), 0o644); err != nil {
					t.Fatal(err)
				}
				var stdout, stderr bytes.Buffer
				code := hozocCorpus(t, dir, []string{"build", "--no-emit", "--format", "json"}, &stdout, &stderr)
				if code == 0 {
					t.Fatalf("エラーになるべき仕様が通った:\n%s", stdout.String())
				}
				var res struct {
					Value struct {
						Diagnostics []struct {
							Code string `json:"code"`
						} `json:"diagnostics"`
					} `json:"value"`
				}
				if err := json.Unmarshal(stderr.Bytes(), &res); err != nil {
					t.Fatalf("エラー JSON の解析に失敗: %v\nstderr:\n%s\nstdout:\n%s", err, stderr.String(), stdout.String())
				}
				found := false
				for _, d := range res.Value.Diagnostics {
					if d.Code == tc.wantCode {
						found = true
						break
					}
				}
				if !found {
					t.Errorf("期待エラーコード %s がない: %+v\nstderr:\n%s", tc.wantCode, res.Value.Diagnostics, stderr.String())
				}
			})
		}
	})
}
