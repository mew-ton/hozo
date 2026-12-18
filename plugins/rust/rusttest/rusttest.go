// Package rusttest は Rust プラグインの統合テスト用ヘルパー（テスト専用）。
// 出力を一時 Rust クレートに組み立て、`rustfmt --check` / `cargo clippy` / `cargo` を実行する。
package rusttest

import (
	_ "embed"
	"os"
	"os/exec"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// baseLock は hozo-runtime / serde / serde_json のみに依存する既定クレートの Cargo.lock。
//
//go:embed Cargo.lock
var baseLock string

func BaseLock() string { return baseLock }

const defaultPackage = "rusttest-crate"

// Crate はテスト用に組み立てる Rust クレート 1 件。
type Crate struct {
	Dir     string
	Package string
	// SourceDir はクレートの source_dir（既定 src）。lib.rs をここに置く。
	SourceDir string
	// Dependencies は Cargo.toml に追加する依存行（hozo-runtime / serde / serde_json は自動追加）。
	Dependencies []string
}

func (c Crate) sourceDir() string {
	if c.SourceDir == "" {
		return rustlang.DefaultSourceDir
	}
	return path.Clean(filepath.ToSlash(c.SourceDir))
}

func (c Crate) dir() string {
	if c.Dir == "" {
		return "."
	}
	return path.Clean(filepath.ToSlash(c.Dir))
}

// Project はテスト用に組み立てる Rust プロジェクト（2 クレート以上はワークスペース）。
type Project struct {
	Crates []Crate
	Files  map[string]string
	// Extra は手書きファイル（lib.rs 未指定時は Write が生成 mod 宣言のみの lib.rs を補う: RUST_REQ2）。
	Extra map[string]string
	Lock  string
}

func (p Project) crates() []Crate {
	if len(p.Crates) == 0 {
		return []Crate{{}}
	}
	return p.Crates
}

func repoRoot(t testing.TB) string {
	t.Helper()
	dir, err := filepath.Abs(filepath.Join(sourceDir(), "..", "..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	return dir
}

func writeFile(t testing.TB, p, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(p, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// Write はプロジェクト p を t.TempDir() に書き出してルートを返す。
func Write(t testing.TB, p Project) string {
	t.Helper()
	root := t.TempDir()
	runtime := filepath.ToSlash(filepath.Join(repoRoot(t), "plugins", "rust", "runtime"))
	crates := p.crates()
	workspace := "\n[workspace]\n"
	if len(crates) > 1 {
		var members []string
		for _, c := range crates {
			members = append(members, `"`+c.dir()+`"`)
		}
		writeFile(t, filepath.Join(root, "Cargo.toml"), "[workspace]\nmembers = ["+strings.Join(members, ", ")+"]\nresolver = \"2\"\n")
		workspace = ""
	}
	for _, c := range crates {
		name := c.Package
		if name == "" {
			name = defaultPackage
		}
		lib, err := filepath.Rel(filepath.FromSlash(c.dir()), filepath.FromSlash(path.Join(c.sourceDir(), "lib.rs")))
		if err != nil {
			t.Fatal(err)
		}
		deps := append([]string{`hozo-runtime = { path = "` + runtime + `" }`, `serde = "1"`, `serde_json = "1"`}, c.Dependencies...)
		writeFile(t, filepath.Join(root, filepath.FromSlash(c.dir()), "Cargo.toml"), "[package]\nname = \""+name+"\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n[lib]\npath = \""+
			filepath.ToSlash(lib)+"\"\n\n[dependencies]\n"+strings.Join(deps, "\n")+"\n"+workspace)
	}
	lock := p.Lock
	if lock == "" {
		lock = baseLock
	}
	writeFile(t, filepath.Join(root, "Cargo.lock"), lock)
	for _, f := range sortedKeys(p.Files) {
		writeFile(t, filepath.Join(root, filepath.FromSlash(f)), p.Files[f])
	}
	for _, f := range sortedKeys(p.Extra) {
		writeFile(t, filepath.Join(root, filepath.FromSlash(f)), p.Extra[f])
	}
	for _, c := range crates {
		libPath := path.Join(c.sourceDir(), "lib.rs")
		if _, written := p.Extra[libPath]; !written {
			writeFile(t, filepath.Join(root, filepath.FromSlash(libPath)), libModules(t, rootModules(t, c.sourceDir(), p.Files), ""))
		}
	}
	return root
}

func sortedKeys(m map[string]string) []string {
	var out []string
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

type modTree struct{ kids map[string]*modTree }

func (t *modTree) add(segs []string) {
	if len(segs) == 0 {
		return
	}
	if t.kids == nil {
		t.kids = map[string]*modTree{}
	}
	k := t.kids[segs[0]]
	if k == nil {
		k = &modTree{}
		t.kids[segs[0]] = k
	}
	k.add(segs[1:])
}

// rootModules は sourceDir 下で最上位の mod.rs 群から lib.rs のモジュール木を作る。
func rootModules(t testing.TB, sourceDir string, files map[string]string) *modTree {
	t.Helper()
	tree := &modTree{}
	for _, p := range sortedKeys(files) {
		if path.Base(p) != "mod.rs" {
			continue
		}
		dir := path.Dir(p)
		mods, ok := rustlang.ModulesOf(sourceDir, dir)
		if !ok {
			continue // 別のクレートの出力
		}
		nested := false
		for up := path.Dir(dir); up != "." && up != "/"; up = path.Dir(up) {
			_, has := files[path.Join(up, "mod.rs")]
			nested = nested || has
		}
		if !nested {
			tree.add(mods)
		}
	}
	return tree
}

// libModules は lib.rs の `pub mod` 宣言を出力する（`#[rustfmt::skip]` を付けないことで rustfmt が配下の mod.rs を検査できるようにする）。
func libModules(t testing.TB, tree *modTree, indent string) string {
	var names []string
	for name := range tree.kids {
		names = append(names, name)
	}
	sort.Strings(names)
	var b strings.Builder
	for _, name := range names {
		if k := tree.kids[name]; len(k.kids) > 0 {
			b.WriteString(indent + "pub mod " + name + " {\n" + libModules(t, k, indent+"    ") + indent + "}\n")
			continue
		}
		b.WriteString(indent + "pub mod " + name + ";\n")
	}
	return b.String()
}

// Tool は cargo / rustfmt / go を検索し、見つからなければスキップせずテストを落とす。
func Tool(t testing.TB, name string) string {
	t.Helper()
	bin, err := exec.LookPath(name)
	if err != nil {
		t.Fatalf("%s が PATH にない（生成した Rust のコードを、確かめられない）", name)
	}
	return bin
}

// targetDir は依存の再ビルドを避けるための固定一時ビルドディレクトリを返す。
func targetDir() string { return filepath.Join(os.TempDir(), "hozo-rusttest-target") }

// Check は `rustfmt --check`・`cargo clippy --locked --workspace -- -D warnings -W clippy::pedantic` を検証し、
// 最後に `RUSTFLAGS=-D warnings` 付きで `cargo <cargoArgs>` を実行する（RUST_REQ2）。
func Check(t testing.TB, root string, p Project, cargoArgs ...string) (string, error) {
	t.Helper()
	for _, c := range p.crates() {
		lib := filepath.Join(root, filepath.FromSlash(c.sourceDir()), "lib.rs")
		if out, err := exec.Command(Tool(t, "rustfmt"), "--check", "--edition", "2021", lib).CombinedOutput(); err != nil {
			t.Errorf("生成したコードのクレート %s が、rustfmt --check を通らない: %v\n%s", c.dir(), err, out)
		}
	}
	if out, err := cargo(t, root, "clippy", "--locked", "--workspace", "--", "-D", "warnings", "-W", "clippy::pedantic"); err != nil {
		t.Errorf("生成したコードのクレートが、cargo clippy -D warnings を通らない: %v\n%s", err, out)
	}
	return cargo(t, root, cargoArgs...)
}

func Build(t testing.TB, p Project, cargoArgs ...string) (string, error) {
	t.Helper()
	return Check(t, Write(t, p), p, cargoArgs...)
}

func cargo(t testing.TB, root string, args ...string) (string, error) {
	t.Helper()
	cmd := exec.Command(Tool(t, "cargo"), args...)
	cmd.Dir = root
	cmd.Env = append(os.Environ(), "RUSTFLAGS=-D warnings", "CARGO_TARGET_DIR="+targetDir())
	out, err := cmd.CombinedOutput()
	return string(out), err
}
