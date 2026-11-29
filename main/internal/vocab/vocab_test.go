package vocab

import (
	"os"
	"path/filepath"
	"testing"
)

func TestPluginPath(t *testing.T) {
	cases := map[[2]string]string{
		{"react-router", "vocab/page.hozo"}:   "hozo:plugin/react-router/vocab/page.hozo",
		{"x", "./a/../b.hozo"}:                "hozo:plugin/x/b.hozo",
		{"x", filepath.Join("sub", "y.hozo")}: "hozo:plugin/x/sub/y.hozo",
	}
	for in, want := range cases {
		if got := PluginPath(in[0], in[1]); got != want {
			t.Errorf("PluginPath(%q, %q) = %q, want %q", in[0], in[1], got, want)
		}
	}
}

func TestPluginFiles(t *testing.T) {
	dir := t.TempDir()
	if err := os.MkdirAll(filepath.Join(dir, "vocab"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "vocab", "x.hozo"), []byte("namespace x {}"), 0o644); err != nil {
		t.Fatal(err)
	}
	files, err := PluginFiles("p", dir, []string{"vocab/x.hozo"})
	if err != nil {
		t.Fatal(err)
	}
	if len(files) != 1 || files[0].Path != "hozo:plugin/p/vocab/x.hozo" || string(files[0].Content) != "namespace x {}" {
		t.Errorf("unexpected %+v", files)
	}
	if _, err := PluginFiles("p", dir, []string{"missing.hozo"}); err == nil {
		t.Error("missing file: want error")
	}
	if _, err := PluginFiles("p", dir, []string{"../x.hozo"}); err == nil {
		t.Error("escaping path: want error")
	}
	var n int
	if err := AddPluginTo(func(string, []byte) { n++ }, "p", dir, []string{"vocab/x.hozo"}); err != nil || n != 1 {
		t.Errorf("AddPluginTo: n=%d err=%v", n, err)
	}
}
