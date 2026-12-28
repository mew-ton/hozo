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

// TestFSVocabulary は fs 語彙のデコレータ（@fs.file / @fs.files / @fs.globs）と
// スカラー型（fs.Path / fs.Glob）・読み込み形式オプション（fs.Format）が仕様検査で正しく扱われることを検証する。
func TestFSVocabulary(t *testing.T) {
	t.Run("ValidUsages", func(t *testing.T) {
		dir := t.TempDir()
		write := func(name, content string) {
			t.Helper()
			if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		write("hozo.toml", "[hozo]\nsources = [\"app.hozo\"]\nvocabularies = [\"fs\"]\n")
		write("app.hozo", `namespace app {
  export model Entry {
    path: fs.Path;
    pattern: fs.Glob;
    raw: string;
  }

  export model Config {
    name: string;
  }

  export model Row {
    id: string;
  }

  @fs.file("hozo.toml")
  state rawConfig: nullable<Entry>;

  @fs.file("config.json", format: "json")
  state jsonConfig: single<Config>;

  @fs.file("users.csv", "csv")
  state usersCsv: list<Row>;

  @fs.files(["a.json", "b.json"], format: "json")
  state fixedConfigs: list<Config>;

  @fs.files(["base.json", "override.json"], format: "json", merged: true)
  state mergedConfig: single<Config>;

  @fs.files(["a.json", "b.json"], "json", false)
  state unmergedConfigs: list<Config>;

  @fs.globs(["**/*.hozo"])
  state sources: list<Entry>;

  @fs.globs(["**/*.hozo"], merged: true)
  state mergedDesign: nullable<Entry>;

  @fs.globs(["tokens/*.json"], format: "json", merged: true)
  state mergedTokens: single<Config>;

  @fs.globs(["data/*.csv", "extra/*.csv"], format: "csv")
  state datasets: list<Row>;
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

		// IR 上でデコレータと型が解決されていることを検証
		spec := hozotest.Spec(t, dir, hozotest.Options{
			PluginDirs:   []string{repoPlugins(t)},
			Vocabularies: []string{"fs"},
			Sources:      []string{"app.hozo"},
		})
		appNS := findNamespace(&spec.Program, "app")
		if appNS == nil {
			t.Fatal("名前空間 app が IR にない")
		}
		wantStateDec := map[string]string{
			"app.rawConfig":       "fs.file",
			"app.jsonConfig":      "fs.file",
			"app.usersCsv":        "fs.file",
			"app.fixedConfigs":    "fs.files",
			"app.mergedConfig":    "fs.files",
			"app.unmergedConfigs": "fs.files",
			"app.sources":         "fs.globs",
			"app.mergedDesign":    "fs.globs",
			"app.mergedTokens":    "fs.globs",
			"app.datasets":        "fs.globs",
		}
		gotStateDec := map[string]string{}
		for _, d := range appNS.Decls {
			if st, ok := d.(ir.State); ok && len(st.Decorators) == 1 {
				gotStateDec[st.Name] = st.Decorators[0].Decorator
			}
		}
		for stateName, wantDec := range wantStateDec {
			if got := gotStateDec[stateName]; got != wantDec {
				t.Errorf("%s のデコレータ = %q, want %q", stateName, got, wantDec)
			}
		}
	})

	t.Run("RejectsInvalidFormatAndArgShape", func(t *testing.T) {
		cases := []struct {
			name     string
			src      string
			wantCode string
		}{
			{
				name: "unknown format literal",
				src: `namespace app {
  model Config { name: string; }
  @fs.file("config.xml", format: "xml")
  state cfg: single<Config>;
}
`,
				wantCode: "TYPE_REQ4",
			},
			{
				name: "non-array passed to @fs.files",
				src: `namespace app {
  model Config { name: string; }
  @fs.files("a.json")
  state cfgs: list<Config>;
}
`,
				wantCode: "TYPE_REQ4",
			},
			{
				name: "non-array passed to @fs.globs",
				src: `namespace app {
  model Config { name: string; }
  @fs.globs("**/*.hozo")
  state cfgs: list<Config>;
}
`,
				wantCode: "TYPE_REQ4",
			},
			{
				name: "non-boolean passed to merged in @fs.files",
				src: `namespace app {
  model Config { name: string; }
  @fs.files(["a.json", "b.json"], merged: "yes")
  state cfg: single<Config>;
}
`,
				wantCode: "TYPE_REQ4",
			},
			{
				name: "non-boolean passed to merged in @fs.globs",
				src: `namespace app {
  model Config { name: string; }
  @fs.globs(["*.json"], format: "json", merged: 1)
  state cfg: single<Config>;
}
`,
				wantCode: "TYPE_REQ4",
			},
			{
				name: "merged passed to @fs.file",
				src: `namespace app {
  model Config { name: string; }
  @fs.file("a.json", merged: true)
  state cfg: single<Config>;
}
`,
				wantCode: "DEC_REQ11",
			},
		}
		for _, tc := range cases {
			t.Run(tc.name, func(t *testing.T) {
				dir := t.TempDir()
				if err := os.WriteFile(filepath.Join(dir, "hozo.toml"), []byte("[hozo]\nsources = [\"app.hozo\"]\nvocabularies = [\"fs\"]\n"), 0o644); err != nil {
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
					Error string `json:"error"`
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
