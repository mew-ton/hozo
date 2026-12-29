package tests

import (
	"bytes"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// testGo は、サンプルが動くこと: サンプルのモジュール（このリポジトリの外のモジュール。自分の go.mod を持つ）で
// `go vet ./...` と `go test ./...` を通す。期待する出力がコンパイルでき、人が書いたコードと合わせて仕様の通りに動く。
// 飛ばさない: 動くと確かめていないサンプルを、仕様として通さない。
//
// 依存はサンプルの go.sum の通りのもの（-mod=readonly）を、モジュールキャッシュから使う。キャッシュにあれば
// ネットワークは要らない。なければ go が GOPROXY から取りに行き、取れなければ（オフラインなど）このテストは失敗する。
// ツールチェーンは取りに行かない（GOTOOLCHAIN=local）。
func (s *sampleProject) testGo(t *testing.T) {
	if _, err := os.Stat(filepath.Join(s.dir, "go.mod")); err != nil {
		t.Skipf("%s は Go のモジュールではない", s.dir)
	}
	for _, args := range [][]string{{"vet", "./..."}, {"test", "./..."}} {
		cmd := exec.Command("go", args...)
		cmd.Dir = s.dir
		cmd.Env = append(os.Environ(), "GOTOOLCHAIN=local", "GOFLAGS=-mod=readonly", "GOWORK=off")
		out, err := cmd.CombinedOutput()
		if err != nil {
			t.Fatalf("%s で go %s が通らない: %v\n%s\n"+
				"（依存を取れないという誤りなら: サンプルの依存がモジュールキャッシュになく、ネットワークからも取れなかった。"+
				"ネットワークのあるところで、%s で `go mod download` を一度走らせる）",
				s.dir, strings.Join(args, " "), err, out, s.dir)
		}
		t.Logf("go %s:\n%s", strings.Join(args, " "), out)
	}
}

// cargoManifest は、サンプルが Rust のクレートでもあるときに、サンプルのルートに置くファイル（tests/samples/README.md「置き方」）。
const cargoManifest = "Cargo.toml"

// rustOuts は、基底が rust の単位の out（gen/rust/ の下。unitBase）。
func (s *sampleProject) rustOuts() []string {
	var outs []string
	for _, u := range s.cfg.Units {
		if unitBase(u) == "rust" {
			outs = append(outs, u.Out)
		}
	}
	return outs
}

// hasCargo は、サンプルのルートに Cargo.toml があるか。
func (s *sampleProject) hasCargo() bool {
	_, err := os.Stat(filepath.Join(s.dir, cargoManifest))
	return err == nil
}

// testRust は、サンプルの Rust の出力が動くこと: サンプルのクレート（自分の Cargo.toml と Cargo.lock を持つ）で、warning を誤りにして
// `cargo test --locked` を通す。Rust の期待する出力がコンパイルでき、人が書いたコードと合わせて仕様の通りに動く。
// go と同じく、飛ばさない: cargo がなければ、失敗する。動くと確かめていないサンプルを、仕様として通さない。
//
// 依存は Cargo.lock の通りのもの（--locked）。cargo のキャッシュにあればネットワークは要らず、なければ cargo が取りに行く。
// ビルドしたものは、サンプルのディレクトリに置かない（CARGO_TARGET_DIR を、OS の一時ディレクトリの下の、決まった場所にする:
// 二度目から、依存をビルドし直さない）。
func (s *sampleProject) testRust(t *testing.T) {
	if _, err := exec.LookPath("cargo"); err != nil {
		t.Fatalf("cargo がない: %s は Rust のクレート（%s）を持つので、Rust の道具（cargo）が要る（tests/samples/README.md「テスト」）", s.dir, cargoManifest)
	}
	cmd := exec.Command("cargo", "test", "--locked")
	cmd.Dir = s.dir
	cmd.Env = append(os.Environ(), "RUSTFLAGS=-D warnings", "CARGO_TARGET_DIR="+filepath.Join(os.TempDir(), "hozo-samples-target", s.name))
	out, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("%s で cargo test --locked が通らない: %v\n%s", s.dir, err, out)
	}
	t.Logf("cargo test --locked:\n%s", out)
}

// testMaps は、期待する出力のうち、テストの対応表（plugins/language/spec/plugin-protocol.hozo「テストの対応表」）のパス（辞書順）。
func (s *sampleProject) testMaps() []string {
	var out []string
	for p := range s.owner {
		if _, ok := sdk.TestMapTranspiler(p); ok {
			out = append(out, p)
		}
	}
	sort.Strings(out)
	return out
}

// testTests は、求めるテストが走ったかを、カバレッジと突き合わせられること（cli/spec/cli.hozo の coverage-analyze、tests/samples/README.md
// 「テスト」）。サンプルのモジュールで、カバレッジを取りながらテストを走らせ、サンプルのディレクトリ（期待する出力が、置き場に
// ある）で、突き合わせるコマンド（`hozoc coverage-analyze`）を走らせる。hozoc は、何も書き出さない。
//
//   - all: すべてのテストを走らせたカバレッジで、終了コード 0。ran が、期待する出力の対応表のテストのすべて。
//   - missing: sample.json の tests.skip の Go のテストを除いて走らせたカバレッジ（口を渡す一行を、書かなかったのと同じ）で、
//     終了コード 4。走っていないと名指しされるテストが、ちょうど tests.missing。
func (s *sampleProject) testTests(t *testing.T) {
	const what = "カバレッジとの突き合わせを、このサンプルに掛けられない"
	s.skipIfAhead(t, what)
	s.skipIfBlocked(t, what)
	// まだないトランスパイラのうち、期待する出力に対応表を持つものと、サンプルのディレクトリに代役を置く必要があるもの（サンプルの中の、
	// 実装のないプラグイン。サンプルは、書き換えない）があれば、飛ばす。ほか（対応表を持たず、プラグインそのものがないもの）は、
	// HOZO_PLUGIN_PATH に足した一時ディレクトリの代役に置き換えて、走らせる。
	var lacking []string
	owned := map[string]bool{}
	for _, p := range s.testMaps() {
		owned[s.owner[p]] = true
	}
	for _, in := range s.standIns {
		if in.manifest != "" || owned[in.transpiler] {
			lacking = append(lacking, s.absent[in.transpiler])
		}
	}
	if len(lacking) > 0 {
		t.Skipf("飛ばす（求めるテストは、対応表を持つトランスパイラが、すべてそろってから比べる）。足りないもの:\n  - %s\nそろえば、何も変えずに走る",
			strings.Join(lacking, "\n  - "))
	}
	plugins, err := filepath.Abs(repoPluginsDir)
	if err != nil {
		t.Fatal(err)
	}
	env := pluginPathEnv(plugins)
	if len(s.standIns) > 0 {
		standIns := filepath.Join(t.TempDir(), "stand-ins")
		s.placeStandIns(t, "", standIns)
		env = pluginPathEnv(plugins + string(filepath.ListSeparator) + standIns)
		t.Logf("対応表を持たない、まだないトランスパイラを、ファイルを返さない代役に置き換えた:\n  - %s", strings.Join(s.absentReasons(), "\n  - "))
	}
	// 求めるテスト: 期待する出力の対応表（手で書いたもの）の、<トランスパイラの名前>: <テストの名前>
	var want []string
	for _, p := range s.testMaps() {
		data, err := os.ReadFile(filepath.Join(s.dir, filepath.FromSlash(p)))
		if err != nil {
			t.Fatal(err)
		}
		var m protocol.TestMap
		if err := json.Unmarshal(data, &m); err != nil {
			t.Fatalf("%s/%s が JSON でない: %v", s.dir, p, err)
		}
		transpiler, _ := sdk.TestMapTranspiler(p)
		for _, e := range m.Tests {
			want = append(want, transpiler+": "+e.Name)
		}
	}
	sort.Strings(want)
	// cover は、サンプルのモジュールで、カバレッジを取りながらテストを走らせ、カバレッジのファイルを返す。skip が空でなければ、
	// そのパターンの Go のテストを除く。-coverpkg が要る理由は plugins/go/spec/go.hozo の Requirement.GO_REQ12 の「カバレッジを読む」。
	cover := func(t *testing.T, skip string) string {
		t.Helper()
		file := filepath.Join(t.TempDir(), "cover.out")
		args := []string{"test", "-count=1", "-coverprofile=" + file, "-coverpkg=./..."}
		if skip != "" {
			args = append(args, "-skip", skip)
		}
		cmd := exec.Command("go", append(args, "./...")...)
		cmd.Dir = s.dir
		cmd.Env = append(os.Environ(), "GOTOOLCHAIN=local", "GOFLAGS=-mod=readonly", "GOWORK=off")
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("%s で go %s が通らない: %v\n%s", s.dir, strings.Join(args, " "), err, out)
		}
		return file
	}
	t.Run("all", func(t *testing.T) {
		var stdout, stderr bytes.Buffer
		code := hozocMainEnv(s.hozoc, s.dir, env, s.command.coverageArgs(cover(t, "")), &stdout, &stderr)
		if code != 0 {
			t.Fatalf("終了コード %d で終わった（want 0: 求めるテストが、すべて走っている）:\n%s%s", code, stdout.String(), stderr.String())
		}
		ran, err := s.command.ranTests(stdout.Bytes())
		if err != nil {
			t.Fatalf("出力を読めない: %v\n%s", err, stdout.String())
		}
		sort.Strings(ran)
		if strings.Join(ran, "\n") != strings.Join(want, "\n") {
			t.Errorf("走ったと言ったテストが、期待する出力の対応表のテストと違う:\n got:\n  %s\nwant:\n  %s", strings.Join(ran, "\n  "), strings.Join(want, "\n  "))
		}
		t.Logf("%d tests ran", len(ran))
	})
	t.Run("missing", func(t *testing.T) {
		var stdout, stderr bytes.Buffer
		code := hozocMainEnv(s.hozoc, s.dir, env, s.command.coverageArgs(cover(t, s.tests.Skip)), &stdout, &stderr)
		if code != 4 {
			t.Fatalf("終了コード %d で終わった（want 4: TestsNotRun）:\n%s%s", code, stdout.String(), stderr.String())
		}
		errors, err := s.command.testErrors(stderr.Bytes())
		if err != nil {
			t.Fatalf("例外を読めない: %v\n%s", err, stderr.String())
		}
		var named []string
		for _, d := range errors {
			label, _, ok := strings.Cut(strings.TrimPrefix(d.message, "求めるテスト "), " が、")
			if d.code != "TESTS_REQ1" || !strings.HasPrefix(d.message, "求めるテスト ") || !ok {
				t.Errorf("TESTS_REQ1 でない error: %s: %s", d.code, d.message)
				continue
			}
			named = append(named, label)
		}
		sort.Strings(named)
		missing := append([]string{}, s.tests.Missing...)
		sort.Strings(missing)
		if strings.Join(named, "\n") != strings.Join(missing, "\n") {
			t.Errorf("走っていないと名指しされたテストが、%s の tests.missing と違う:\n got:\n  %s\nwant:\n  %s", sampleManifestFile, strings.Join(named, "\n  "), strings.Join(missing, "\n  "))
		}
		for _, m := range missing {
			if !containsString(want, m) {
				t.Errorf("%s の tests.missing の %q が、期待する出力の対応表にない", sampleManifestFile, m)
			}
		}
	})
}
