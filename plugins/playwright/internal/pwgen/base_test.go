package pwgen

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"sync"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// built は、ベース ts のプラグインの実行ファイル（テストの間に一度だけビルドする）。
var built struct {
	once sync.Once
	dir  string
	err  error
}

func TestMain(m *testing.M) {
	code := m.Run()
	if built.dir != "" {
		os.RemoveAll(built.dir)
	}
	os.Exit(code)
}

// baseFiles は、views のうちベース ts を並べた単位を、ts のプラグインの実行ファイルに、hozoc と同じに渡し（要求を標準入力に、応答を
// 標準出力から）、返ったファイルを集める。playwright の出力が使う ops.ts と types.ts を、期待出力に並べるためのもの。
func baseFiles(t *testing.T, views []*ir.View) map[string]string {
	t.Helper()
	built.once.Do(func() {
		built.dir, built.err = os.MkdirTemp("", "hozo-playwright-ts")
		if built.err != nil {
			return
		}
		cmd := exec.Command("go", "build", "-o", filepath.Join(built.dir, "ts"), "github.com/mew-ton/hozo/plugins/ts")
		if out, err := cmd.CombinedOutput(); err != nil {
			built.err = fmt.Errorf("プラグイン ts をビルドできない: %v\n%s", err, out)
		}
	})
	if built.err != nil {
		t.Fatal(built.err)
	}
	files := map[string]string{}
	for _, v := range views {
		if !slices.Contains(v.Config.Transpilers, "ts") {
			continue
		}
		req, err := ir.Marshal((&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: "ts", View: v}).Batch())
		if err != nil {
			t.Fatal(err)
		}
		cmd := exec.Command(filepath.Join(built.dir, "ts"))
		cmd.Stdin = bytes.NewReader(req)
		var stdout, stderr bytes.Buffer
		cmd.Stdout, cmd.Stderr = &stdout, &stderr
		if err := cmd.Run(); err != nil {
			t.Fatalf("ts（%s）: %v\n%s", v.Viewer, err, stderr.String())
		}
		resp, err := sdk.SingleResult(stdout.Bytes())
		if err != nil {
			t.Fatalf("ts（%s）の応答を読めない: %v", v.Viewer, err)
		}
		for _, d := range resp.Errors {
			t.Errorf("ts（%s）の診断 %s: %s", v.Viewer, d.Code, d.Message)
		}
		for _, f := range resp.Files {
			files[f.Path] = f.Content
		}
	}
	return files
}
