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

// built は、ベース ts と ts-sqlite のプラグインの実行ファイル（テストの間に一度だけビルドする）。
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

// builds は、並べた単位を出力するプラグインと、そのビルド（go build の -C のディレクトリと、パッケージ）。ts-sqlite は、このモジュールが
// 依存しないので、そのモジュールのディレクトリでビルドする。
var builds = []struct{ name, dir, pkg string }{
	{"ts", ".", "github.com/mew-ton/hozo/plugins/ts"},
	{"ts-sqlite", filepath.Join("..", "..", "..", "ts-sqlite"), "."},
}

// baseFiles は、views のうち ts か ts-sqlite を並べた単位を、そのプラグインの実行ファイルに、hozoc と同じに渡し（要求を標準入力に、
// 応答を標準出力から）、返ったファイルを集める。playwright の出力が使う ops.ts・types.ts・sqlite.ts を、期待出力に並べるためのもの。
func baseFiles(t *testing.T, views []*ir.View) map[string]string {
	t.Helper()
	built.once.Do(func() {
		built.dir, built.err = os.MkdirTemp("", "hozo-playwright-ts")
		if built.err != nil {
			return
		}
		for _, b := range builds {
			cmd := exec.Command("go", "build", "-C", b.dir, "-o", filepath.Join(built.dir, b.name), b.pkg)
			if out, err := cmd.CombinedOutput(); err != nil {
				built.err = fmt.Errorf("プラグイン %s をビルドできない: %v\n%s", b.name, err, out)
				return
			}
		}
	})
	if built.err != nil {
		t.Fatal(built.err)
	}
	files := map[string]string{}
	for _, v := range views {
		for _, b := range builds {
			if slices.Contains(v.Config.Transpilers, b.name) {
				run(t, v, b.name, files)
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
		if _, dup := files[f.Path]; dup {
			t.Errorf("二つのプラグインが同じパス %s を返した", f.Path)
		}
		files[f.Path] = f.Content
	}
}
