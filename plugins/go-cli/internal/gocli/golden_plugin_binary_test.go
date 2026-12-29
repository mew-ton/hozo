package gocli

import (
	"bytes"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TestPluginBinary は、プラグインの main を、ふつうの Go のプログラムとして（go run で）動かし、標準入出力で一往復する
// （plugins/language/spec/plugin-protocol.hozo「要求と応答」）。hozoc が起動する形（WASM）は、tests のサンプルと、生成物の一致が確かめる。
func TestPluginBinary(t *testing.T) {
	goBin := goTool(t)
	root := newRoot(t)
	view := loadViews(t, "commands")[0]
	req, err := ir.Marshal(request(view, TranspilerName).Batch())
	if err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command(goBin, "run", "github.com/mew-ton/hozo/plugins/go-cli")
	cmd.Env = os.Environ()
	cmd.Stdin = bytes.NewReader(req)
	var out, errOut bytes.Buffer
	cmd.Stdout, cmd.Stderr = &out, &errOut
	if err := cmd.Run(); err != nil {
		t.Fatalf("go run: %v\n%s", err, errOut.String())
	}
	resp, err := sdk.SingleResult(out.Bytes())
	if err != nil {
		t.Fatalf("応答が JSON でない: %v\n%s", err, out.String())
	}
	want, _, _ := emitViews(t, root, []*ir.View{view})
	if len(resp.Files) != 1 || resp.Files[0].Path != "gen/tool/cli/cli.go" || resp.Files[0].Content != want["gen/tool/cli/cli.go"] {
		t.Errorf("応答が Emit の結果と違う: %d 個のファイル", len(resp.Files))
	}
}

// TestManifest は、マニフェスト（plugins/go-cli/hozo-plugin.toml）。外部の TOML は使えないので、行で見る。
func TestManifest(t *testing.T) {
	b, err := os.ReadFile(filepath.Join("..", "..", "hozo-plugin.toml"))
	if err != nil {
		t.Fatal(err)
	}
	s := string(b)
	checks := map[string]*regexp.Regexp{
		"name":     regexp.MustCompile(`(?m)^name\s*=\s*"go-cli"$`),
		"wasm":     regexp.MustCompile(`(?m)^wasm\s*=\s*"plugin\.wasm"$`),
		"protocol": regexp.MustCompile(`(?m)^protocol\s*=\s*"` + regexp.QuoteMeta(ir.Version) + `"$`),
		// 提供するトランスパイラは一つ: 名前は TranspilerName、言語は go
		"transpiler": regexp.MustCompile(`(?m)^\[\[transpiler\]\]\nname\s*=\s*"` + regexp.QuoteMeta(TranspilerName) + `"\nlanguage\s*=\s*"go"$`),
		// Go の基底 go と、検証の go-valid に相乗りし、語彙 cli は、語彙のプラグイン cli から読む（決定 CLI_ADR1）
		"requires": regexp.MustCompile(`(?m)^requires\s*=\s*\["go", "go-valid", "cli"\]$`),
	}
	for name, re := range checks {
		if !re.MatchString(s) {
			t.Errorf("マニフェストに %s がない:\n%s", name, s)
		}
	}
	if strings.Count(s, "[[transpiler]]") != 1 {
		t.Errorf("提供するトランスパイラは一つ:\n%s", s)
	}
	// 語彙は、配らない（語彙 cli を配るのは、語彙のプラグイン cli）
	if regexp.MustCompile(`(?m)^vocabulary\s*=`).MatchString(s) {
		t.Errorf("マニフェストに vocabulary がある:\n%s", s)
	}
}
