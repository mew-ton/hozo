// Package rusttest は、Rust の基底 rust と、それに相乗りするトランスパイラの、統合テストの道具（決定 RUST_ADR69。docs/testing.md
// 「プラグインの統合テスト」）: 出力のファイルを、一時のディレクトリの Rust のクレートに組み、`rustfmt --check`、`cargo clippy`、`cargo` の
// 指図を走らせる。基底 rust の出力は、基底のプラグインを、その場でビルドして起動し、得る（BaseFiles。Go の相乗りのテストと同じ）。
//
// import してよいのは、テストのファイルだけ（docs/packages.md「依存の向き」）。基底の中身（plugins/rust/internal/rustbase）は、import しない
// （rustbase のテストも、これで、クレートを組む）。
//
// 公開の関数と型は、次で、すべて。
//
//	type Crate struct{ Dir, Package, SourceDir string; Dependencies []string } // 組むクレート一つ
//	type Project struct{ Crates []Crate; Files, Extra map[string]string; Lock string } // 組むプロジェクト（クレートが二つ以上なら、ワークスペース）
//	func BaseLock() string                                   // 基底の出力だけを使うクレート一つの Cargo.lock（このパッケージの Cargo.lock）
//	func Write(t testing.TB, p Project) string               // プロジェクトを一時のディレクトリに書き、そのルートを返す
//	func Check(t testing.TB, root string, p Project, cargoArgs ...string) (string, error) // rustfmt --check と clippy（誤りは t に）、cargo の指図
//	func Build(t testing.TB, p Project, cargoArgs ...string) (string, error) // Write と Check
//	func Tool(t testing.TB, name string) string              // Rust か Go の道具の実行ファイル。なければ t を落とす（飛ばさない）
//	func BaseFiles(t testing.TB, views []*ir.View) map[string]string // 基底 rust の出力（views のそれぞれ。パス → 内容）
//	func Cleanup()                                           // BaseFiles がビルドした実行ファイルを消す（TestMain で、m.Run の後に）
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

// baseLock は、hozo-runtime と serde と serde_json だけに依存する、パッケージ rusttest-crate の Cargo.lock（依存の版を固める）。
//
//go:embed Cargo.lock
var baseLock string

// BaseLock は、Crate の既定の Package（rusttest-crate）一つで、基底の出力だけを使うクレートの Cargo.lock。
func BaseLock() string { return baseLock }

// defaultPackage は、Crate.Package を書かないときの、パッケージの名前（BaseLock が持つ名前）。
const defaultPackage = "rusttest-crate"

// Crate は、組むクレート一つ。
type Crate struct {
	// Dir は、クレートのディレクトリ（Cargo.toml を置く所）。プロジェクトのルートからの相対パス。"" はルート。
	Dir string
	// Package は、パッケージの名前（Cargo.toml の [package] の name）。"" なら rusttest-crate。
	Package string
	// SourceDir は、クレートの source_dir（プロジェクトのルートからの相対パス。rustlang.SourceDirOf と同じ値。"" は既定の src）。
	// クレートのルートのファイル lib.rs を、ここに書く。
	SourceDir string
	// Dependencies は、Cargo.toml の [dependencies] に足す行（`hozo-common = { path = "../common" }`）。hozo-runtime（リポジトリの
	// plugins/rust/runtime を path で指す）、serde、serde_json は、いつも入る。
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

// Project は、組むプロジェクト。
type Project struct {
	// Crates は、クレート（一つなら、そのクレートが、ルートのワークスペース。二つ以上なら、ルートの Cargo.toml が、ワークスペースで、
	// どれもメンバー）。空なら、Crate{} 一つ。
	Crates []Crate
	// Files は、トランスパイラの出力のファイル（プロジェクトのルートからの相対パス → 内容）。
	Files map[string]string
	// Extra は、人が書くファイル（プロジェクトのルートからの相対パス → 内容）。クレートのルートのファイル lib.rs は、ここになければ、
	// Write が、出力から書く（出力先より上の mod の宣言だけ。Requirement.RUST_REQ2 の「mod.rs」: 基底は、書かない）。
	Extra map[string]string
	// Lock は、ルートに置く Cargo.lock の中身。"" なら BaseLock。
	Lock string
}

func (p Project) crates() []Crate {
	if len(p.Crates) == 0 {
		return []Crate{{}}
	}
	return p.Crates
}

// repoRoot は、リポジトリのルート（このファイルの置き場 plugins/rust/rusttest から、三つ上）。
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

// Write は、プロジェクト p を、一時のディレクトリ（t.TempDir）に書き、そのルートを返す: クレートごとの Cargo.toml、ルートの Cargo.lock、
// 出力のファイル、人が書くファイル、クレートのルートのファイル。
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

// modTree は、クレートのルートのファイルが宣言する、モジュールの木。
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

// rootModules は、出力 files のうち、source_dir sourceDir の下の mod.rs のあるディレクトリで、上に mod.rs のあるディレクトリを持たないもの
// （子孫の名前空間は、上の mod.rs が宣言する）の、モジュールの木。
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

// libModules は、クレートのルートのファイルの、mod の宣言（名前の辞書順。どれも pub: 別のクレートからも、型を指せる）。
// `#[rustfmt::skip]` は、付けない: 人が書くファイルに当たり、rustfmt は、ここから、出力の mod.rs を辿る（Check の rustfmt --check が、
// mod.rs を見る）。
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

// Tool は、道具 name（cargo、rustfmt、go）の実行ファイル。なければ、t を落とす（飛ばさない: `make test` は、どのみち cargo を使う。
// docs/testing.md「CI」）。
func Tool(t testing.TB, name string) string {
	t.Helper()
	bin, err := exec.LookPath(name)
	if err != nil {
		t.Fatalf("%s が PATH にない（生成した Rust のコードを、確かめられない）", name)
	}
	return bin
}

// targetDir は、cargo がビルドしたものの置き場: OS の一時ディレクトリの下の、決まった場所（二度目から、依存をビルドし直さない）。
func targetDir() string { return filepath.Join(os.TempDir(), "hozo-rusttest-target") }

// Check は、Write が書いたプロジェクト（ルート root）の、どのクレートにも、次を確かめ、最後に、ルートで `cargo <cargoArgs>` を、warning を
// 誤りにして（RUSTFLAGS=-D warnings）走らせて、その出力と誤りを返す。
//
//   - クレートのルートのファイルに `rustfmt --check` を掛けても、変える所がないこと（Requirement.RUST_REQ2 の「ファイル」の「整形」:
//     rustfmt は、ルートから、出力の mod.rs を辿る。基底のファイルは、mod.rs の #[rustfmt::skip] で、rustfmt が触れない）。
//   - `cargo clippy --locked --workspace -- -D warnings -W clippy::pedantic` を通ること（クレートのライブラリ。人が書くテストのファイルは、
//     見ない。Requirement.RUST_REQ2 の「mod.rs」の、clippy の lint を許す属性。決定 RUST_ADR70）。
//
// 前の二つの誤りは、t に書く（t.Errorf）。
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

// Build は、Write と Check。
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
