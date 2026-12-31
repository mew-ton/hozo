package pwhttp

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

// bases は、出力が使うファイルを出すプラグイン。テストの間に一度だけビルドする。
var bases = []string{"ts", "playwright"}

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

// baseFiles は、views のうち bases を並べた単位を、そのプラグインの実行ファイルに、hozoc と同じに渡し（要求を標準入力に、応答を
// 標準出力から）、返ったファイルを集める。
func baseFiles(t *testing.T, views []*ir.View) map[string]string {
	t.Helper()
	built.once.Do(func() {
		built.dir, built.err = os.MkdirTemp("", "hozo-playwright-http-driver")
		for _, name := range bases {
			if built.err != nil {
				return
			}
			cmd := exec.Command("go", "build", "-o", filepath.Join(built.dir, name), ".")
			cmd.Dir = filepath.Join("..", "..", "..", name)
			if out, err := cmd.CombinedOutput(); err != nil {
				built.err = fmt.Errorf("プラグイン %s をビルドできない: %v\n%s", name, err, out)
			}
		}
	})
	if built.err != nil {
		t.Fatal(built.err)
	}
	files := map[string]string{}
	for _, v := range views {
		for _, name := range bases {
			if slices.Contains(v.Config.Transpilers, name) {
				run(t, v, name, files)
			}
		}
	}
	return files
}

func run(t *testing.T, v *ir.View, name string, files map[string]string) {
	t.Helper()
	req, err := ir.Marshal((&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: name, View: v}).Batch())
	if err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command(filepath.Join(built.dir, name))
	cmd.Stdin = bytes.NewReader(req)
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	if err := cmd.Run(); err != nil {
		t.Fatalf("%s（%s）: %v\n%s", name, v.Viewer, err, stderr.String())
	}
	resp, err := sdk.SingleResult(stdout.Bytes())
	if err != nil {
		t.Fatalf("%s（%s）の応答を読めない: %v", name, v.Viewer, err)
	}
	for _, d := range resp.Errors {
		t.Errorf("%s（%s）の診断 %s: %s", name, v.Viewer, d.Code, d.Message)
	}
	for _, f := range resp.Files {
		files[f.Path] = f.Content
	}
}
