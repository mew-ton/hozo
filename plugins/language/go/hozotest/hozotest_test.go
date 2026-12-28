package hozotest_test

import (
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
)

// repoPlugins は、リポジトリの plugins/（plugins/language/go/hozotest/ からの相対パス）。
var repoPlugins = filepath.Join("..", "..", "..")

// TestViews は、Views が、単位の順、その中は名前空間の辞書順に、単位が出力する名前空間ごとの View を返すこと
// （コーパス units: 四つの単位。cli/tests/corpus/units/hozo.toml）。
func TestViews(t *testing.T) {
	views := hozotest.Views(t, filepath.Join("..", "..", "..", "..", "cli", "tests", "corpus", "units"), hozotest.Options{PluginDirs: []string{repoPlugins}})
	var got []string
	for _, v := range views {
		got = append(got, v.Viewer)
		if v.Config.Base != "go" {
			t.Errorf("%s: config.base = %q, want go", v.Viewer, v.Config.Base)
		}
	}
	index := 0
	for i, v := range views {
		if int(v.Config.Index) < index {
			t.Errorf("%d 番目の View（%s）の単位の番号 %d が、前より小さい: %v", i, v.Viewer, v.Config.Index, got)
		}
		if i > 0 && v.Config.Index == views[i-1].Config.Index && v.Viewer < views[i-1].Viewer {
			t.Errorf("同じ単位の中の View が、名前空間の辞書順でない: %v", got)
		}
		index = int(v.Config.Index)
	}
	if len(views) < 4 {
		t.Errorf("View が %d 個（%v）。単位は四つ", len(views), got)
	}
}

// TestViewsSorted は、仕様に書いた順が辞書順でない名前空間も、Views が辞書順に返すこと。
func TestViewsSorted(t *testing.T) {
	dir := t.TempDir()
	for name, content := range map[string]string{
		"hozo.toml": "[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"p\"\ntranspilers = [\"go\"]\nout = \"gen\"\n",
		"app.hozo":  "namespace p.b { model B { id: string; } }\nnamespace p.a { model A { id: string; } }\n",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	abs, err := filepath.Abs(repoPlugins)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, v := range hozotest.Views(t, dir, hozotest.Options{PluginDirs: []string{abs}}) {
		got = append(got, v.Viewer)
	}
	if want := []string{"p.a", "p.b"}; !slices.Equal(got, want) {
		t.Errorf("Views の名前空間 = %v, want %v", got, want)
	}
}

// TestSpec は、Spec が、ディレクトリの直下の .hozo を、単位のないプロジェクトとして読み、語彙のプラグインの語彙を使えること。単位が
// ないので、spec の namespaces は、空（plugins/language/spec/plugin-protocol.hozo「read」）。ディレクトリの hozo.toml は、読まない。
func TestSpec(t *testing.T) {
	dir := t.TempDir()
	write := func(name, content string) {
		t.Helper()
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	write("app.hozo", "namespace app {\n  model Item {\n    @valid.min(1) count: int;\n  }\n}\n")
	write("hozo.toml", "これは、読まれない\n")
	spec := hozotest.Spec(t, dir, hozotest.Options{PluginDirs: []string{repoPlugins}, Vocabularies: []string{"valid"}})
	if len(spec.Namespaces) != 0 {
		t.Errorf("単位のない仕様の spec.namespaces が、空でない: %v", spec.Namespaces)
	}
	names := map[string]bool{}
	for _, ns := range spec.Program.Namespaces {
		names[ns.Name] = true
	}
	if !names["app"] || !names["valid"] {
		t.Errorf("spec の名前空間 = %v。app と、語彙 valid が、要る", names)
	}
}

// TestSpecSources は、Options.Sources があれば、Spec が、その名前のファイルだけを読むこと: 同じディレクトリの、読めない .hozo
// （語彙の名前空間を足すファイル。RES_REQ8）は、読まない。
func TestSpecSources(t *testing.T) {
	dir := t.TempDir()
	for name, content := range map[string]string{
		"app.hozo":   "namespace app {\n  model Item {\n    @valid.min(1) count: int;\n  }\n}\n",
		"valid.hozo": "namespace valid {\n  decorator more for field;\n}\n",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	spec := hozotest.Spec(t, dir, hozotest.Options{PluginDirs: []string{repoPlugins}, Vocabularies: []string{"valid"}, Sources: []string{"app.hozo"}})
	if spec.Program.Lookup("app.Item") == nil {
		t.Error("Sources に書いた app.hozo の app.Item がない")
	}
	if spec.Program.Lookup("valid.more") != nil {
		t.Error("Sources に書いていない valid.hozo を読んだ")
	}
}

// TestErrorCodes は、ErrorCodes が、デコレータ error の付いた例外から、エラーコード（指した要求のケースの名前）と、重さを引くこと
// （plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）。error のない例外と、ほかの名前空間の例外は、入らない。
func TestErrorCodes(t *testing.T) {
	dir := t.TempDir()
	src := `namespace app {
  classify Requirement of never { APP_REQ1; APP_REQ2; }
  @prd.satisfies(Requirement.APP_REQ1)
  @error(Requirement.APP_REQ1)
  exception Bad;
  @error(Requirement.APP_REQ2, error.Severity.Warning)
  exception Note;
  exception Plain;
}
namespace other {
  classify Requirement of never { OTHER_REQ1; }
  @error(Requirement.OTHER_REQ1)
  exception Elsewhere;
}
`
	if err := os.WriteFile(filepath.Join(dir, "app.hozo"), []byte(src), 0o644); err != nil {
		t.Fatal(err)
	}
	spec := hozotest.Spec(t, dir, hozotest.Options{PluginDirs: []string{repoPlugins}, Vocabularies: []string{"design", "language"}})
	got := hozotest.ErrorCodes(spec, "app")
	want := []hozotest.ErrorCode{
		{Exception: "app.Bad", Code: "APP_REQ1", Requirement: "app.Requirement.APP_REQ1"},
		{Exception: "app.Note", Code: "APP_REQ2", Requirement: "app.Requirement.APP_REQ2", Warning: true},
	}
	if len(got) != len(want) {
		t.Fatalf("ErrorCodes = %+v。%+v のはず", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Errorf("ErrorCodes[%d] = %+v。%+v のはず", i, got[i], want[i])
		}
	}
}
