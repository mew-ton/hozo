package rusttest

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sync"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func sourceDir() string {
	_, file, _, _ := runtime.Caller(0)
	return filepath.Dir(file)
}

// basePlugin はプロセス内で 1 度だけビルドする基底 rust プラグインバイナリのキャッシュ。
var basePlugin struct {
	once sync.Once
	dir  string
	path string
	err  error
}

// Cleanup は BaseFiles がビルドした一時バイナリを削除する（TestMain から呼ぶ）。
func Cleanup() {
	if basePlugin.dir != "" {
		os.RemoveAll(basePlugin.dir)
	}
}

// BaseFiles は基底 rust プラグインをビルド・実行し、views に対する生成ファイル群を返す。
func BaseFiles(t testing.TB, views []*ir.View) map[string]string {
	t.Helper()
	goBin := Tool(t, "go")
	basePlugin.once.Do(func() {
		basePlugin.dir, basePlugin.err = os.MkdirTemp("", "hozo-rusttest-base")
		if basePlugin.err != nil {
			return
		}
		basePlugin.path = filepath.Join(basePlugin.dir, "hozoc-plugin-rust")
		cmd := exec.Command(goBin, "build", "-o", basePlugin.path, ".")
		cmd.Dir = filepath.Join(sourceDir(), "..")
		cmd.Env = append(os.Environ(), "GOWORK=off")
		if out, err := cmd.CombinedOutput(); err != nil {
			basePlugin.err = fmt.Errorf("基底のプラグイン rust をビルドできない: %v\n%s", err, out)
		}
	})
	if basePlugin.err != nil {
		t.Fatal(basePlugin.err)
	}
	files := map[string]string{}
	for _, v := range views {
		req, err := ir.Marshal((&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: v.Config.Base, View: v}).Batch())
		if err != nil {
			t.Fatal(err)
		}
		cmd := exec.Command(basePlugin.path)
		cmd.Stdin = bytes.NewReader(req)
		var stdout, stderr bytes.Buffer
		cmd.Stdout, cmd.Stderr = &stdout, &stderr
		if err := cmd.Run(); err != nil {
			t.Fatalf("基底 rust（%s）: %v\n%s", v.Viewer, err, stderr.String())
		}
		resp, err := sdk.SingleResult(stdout.Bytes())
		if err != nil {
			t.Fatalf("基底 rust（%s）の応答を読めない: %v", v.Viewer, err)
		}
		for _, d := range resp.Errors {
			t.Errorf("基底 rust（%s）の診断 %s: %s", v.Viewer, d.Code, d.Message)
		}
		for _, f := range resp.Files {
			files[f.Path] = f.Content
		}
	}
	if t.Failed() {
		t.FailNow()
	}
	return files
}
