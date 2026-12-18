// Command selfgen は `make generate` の中身: プロジェクトの生成物を生成し直す（CONTRIBUTING.md「生成するもの」「自己生成の手順」）。
// 本体のプロジェクト main/hozo.toml（hozoc 自身の仕様 main/spec/ から main/internal/gen/hozo/**）と、プラグインのプロジェクト
// plugins/<名前>/hozo.toml（そのプラグイン自身の要求から plugins/<名前>/internal/spec/**。pluginProjects。language は、IR の型と、
// やり取りの形）と、作り直す hozoc のプロジェクト（rustProjects。そのツール自身の仕様から <ルート>/src/generated/**。Rust）。
// 単位の out を、以下、「置き場」。
//
// 本体の置き場は main/cmd/hozoc-old が import するパッケージなので、hozoc がそこへ直に書くと、プラグインの不具合で
// コンパイルできない Go が出たときに、hozoc 自身がビルドできなくなり、生成し直すこともできなくなる。そうならないように、
// 置き場には、コンパイルできると確かめたものしか置かない:
//
//  1. 今のソース（今の置き場を含む）で hozoc をビルドする（main/ で）。使うプラグイン（plugins/ の go、go-valid、go-cli、go-design、
//     rust、rust-cli、rust-design）を、WASM にビルドして、それぞれのディレクトリの plugin.wasm に置く（CONTRIBUTING.md「プラグインの WASM」）。
//  2. プロジェクトごとに、別の一時ディレクトリに、リポジトリの中身を、置き場への道の上のディレクトリだけを本物にし、仕様の置き場
//     （main/spec、plugins/<名前>/spec）は複製し、ほかをシンボリックリンクで足して（mirror）、そのプロジェクトのルートで hozoc build を
//     走らせる。生成されるコードの import パスは、hozo.toml の [options.go] の module から決まる（plugins/go/spec/go.hozo の
//     Requirement.GO_REQ2 の「パッケージと import パス」）ので、リポジトリで生成したときと同じになる。
//  3. 生成した置き場の中身を、その一時ディレクトリで vet に通し、次に、リポジトリの今のものの代わりに置いたつもりで（go の -overlay）、
//     それを使うパッケージごと、使う側の Go のモジュールで、ビルドする。
//  4. 通ったときだけ、リポジトリの置き場を生成したものに置き換える。通らなければ何も変えず、
//     生成したものを残した一時ディレクトリの場所を示して失敗する。
//
// 作り直す hozoc のプロジェクト（rustProjects）の置き場は、3 を通さない: 生成に使う hozoc（main/cmd/hozoc-old）は、その置き場を
// import しないので、コンパイルできない Rust が出ても、生成し直せる。コンパイルできることは、make build が確かめる。
//
// このディレクトリは、自分の Go のモジュール（ほかの、どのモジュールも import しない: 生成物が壊れていても動く）。
// 使い方（リポジトリのルートで）: make generate（cd tools/selfgen && go run . -C ../..）
package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
)

// 自己生成の入力と出力（リポジトリのルートからの相対パス）。
var (
	// mainDir は、本体のプロジェクトのルート（main/hozo.toml。Go のモジュールのルートでもある）。
	mainDir = "main"
	// genDirs は、本体の仕様からの生成物の置き場（main/hozo.toml の三つの単位の out）。三つ目は、言語サーバー自身の要求
	// （main/spec/lsp.hozo の hozo.lsp.server.Requirement）の、テストの入れ物の口。はじめの二つは main/spec/cli.hozo から: 名前空間
	// hozo.compiler（ユースケース）の出力（入口、内側の inner）と、名前空間 hozo.cli（コマンドの行）の出力（入口、go-cli の cli）。
	genDirs = []string{filepath.Join(mainDir, "internal", "gen", "hozo", "compiler"), filepath.Join(mainDir, "internal", "gen", "hozo", "cli"), filepath.Join(mainDir, "internal", "gen", "hozo", "lsp", "server")}
	// mixed は、置き場（リポジトリのルートからの相対パス）のうち、手で書いたファイルも置いてあるもの → その置き場の、プロジェクトの
	// ルートからの相対パス（置き場の一覧 .hozoc-outputs.json は、ファイルを、プロジェクトのルートからの相対パスで並べる）。
	// plugins/language/go/ir: 生成した types.go と doc.go のほかは、手で書いた、型を引く関数とテスト。そこでは、生成物は、置き場の一覧が
	// 並べるファイルと、一覧そのものだけ: ほかのファイルには、触れない。
	mixed = map[string]string{filepath.Join("plugins", "language", "go", "ir"): filepath.Join("go", "ir")}
	// plugins は、生成に使うプラグイン（hozo.toml の単位の transpilers。plugins/ の下の名前）。生成の前に、WASM に
	// ビルドする: マニフェストの wasm は plugin.wasm（plugins/go/hozo-plugin.toml）。
	plugins = []string{"go", "go-valid", "go-cli", "go-design", "rust", "rust-cli", "rust-design"}
	// mainUsers は、本体の生成物を置き換えたつもりでビルドするパッケージ（main/ のモジュールの中）: 生成物そのものと、それを import するもの。
	mainUsers = []string{"./internal/gen/...", "./internal/app/...", "./cmd/hozoc-old"}

	// pluginProjects は、プラグインのプロジェクト（plugins/ の下の名前）。仕様は、トランスパイラが plugins/<名前>/spec/<名前>.hozo、語彙の
	// プラグイン（cli、db、http、valid）が plugins/<名前>/spec/requirements.hozo。置き場は
	// plugins/<名前>/internal/spec で、置き換えたつもりでビルドするのは、そのプラグインのモジュールの、全部。
	pluginProjects = []string{"cli", "db", "go", "go-cli", "go-design", "go-http", "go-sqlite", "go-valid", "http", "rust", "rust-cli", "rust-design", "rust-valid", "valid"}
	// languageDirs は、語彙のプラグイン language のプロジェクト（plugins/language/hozo.toml）の置き場: IR の型（go/ir。手で書いたファイルも
	// 置いてある）と、プラグインとのやり取りの形（go/plugin）。
	languageDirs = []string{filepath.Join("plugins", "language", "go", "ir"), filepath.Join("plugins", "language", "go", "plugin")}
	// languageUsers は、language の生成物を置き換えたつもりでビルドする、Go のモジュール（リポジトリのルートからの相対パス）:
	// language が外へ出すパッケージを require するもの、全部。
	languageUsers = []string{"plugins/language", "plugins/go", "plugins/rust", "plugins/valid", "plugins/db", "plugins/http", "plugins/cli", "plugins/go-valid", "plugins/go-sqlite", "plugins/go-http", "plugins/go-cli", "plugins/go-design", "plugins/rust-valid", "plugins/rust-design", "plugins/rust-cli", mainDir}
	// rustProjects は、作り直す hozoc のプロジェクトのルート（決定 REPO_ADR177）。仕様は <ルート>/spec、置き場は <ルート>/src/generated。
	// 並びは、設定の projects で読まれる側が先。
	rustProjects = []string{filepath.Join("apps", "common"), filepath.Join("apps", "config"), filepath.Join("apps", "analyzer"), "cli"}
)

// user は、生成物を置き換えたつもりでビルドする先: Go のモジュール dir（リポジトリのルートからの相対パス）の、パッケージ pkgs。
type user struct {
	dir  string
	pkgs []string
}

// project は、プロジェクト一つ: ルート root（hozo.toml の置き場。Go のモジュールのルートでもある）、置き場 dirs、複製する仕様の置き場 specs
// （どれも、リポジトリのルートからの相対パス）、生成物を使う側 users（なければ、コンパイルできることを確かめない）、写した先の
// 一時ディレクトリ work。
type project struct {
	root  string
	dirs  []string
	specs []string
	users []user
	work  string
}

func main() {
	repo := flag.String("C", ".", "リポジトリのルート")
	flag.Parse()
	if err := run(*repo, os.Stdout, os.Stderr); err != nil {
		fmt.Fprintln(os.Stderr, "selfgen:", err)
		os.Exit(1)
	}
}

func run(repo string, stdout, stderr io.Writer) error {
	repo, err := filepath.Abs(repo)
	if err != nil {
		return err
	}
	for _, name := range []string{"hozo.toml", "go.mod"} {
		if _, err := os.Stat(filepath.Join(repo, mainDir, name)); err != nil {
			return fmt.Errorf("%s/%s がない（-C に、リポジトリのルートを渡す）: %w", mainDir, name, err)
		}
	}
	tmp, err := os.MkdirTemp("", "hozoc-selfgen-")
	if err != nil {
		return err
	}
	keep := false
	defer func() {
		if !keep {
			_ = os.RemoveAll(tmp)
		}
	}()

	// 1. 今のソースで hozoc をビルドする
	hozoc := filepath.Join(tmp, "hozoc")
	if err := command(filepath.Join(repo, mainDir), stdout, stderr, "go", "build", "-o", hozoc, "./cmd/hozoc-old"); err != nil {
		return fmt.Errorf("hozoc をビルドできない（main/internal/gen/ が壊れているなら、git で元に戻してからやり直す）: %w", err)
	}

	for _, name := range plugins {
		dir := filepath.Join(repo, "plugins", name)
		wasmEnv := append(os.Environ(), "GOOS=wasip1", "GOARCH=wasm", "CGO_ENABLED=0")
		if err := commandEnv(dir, wasmEnv, stdout, stderr, "go", "build", "-o", filepath.Join(dir, "plugin.wasm"), "."); err != nil {
			return fmt.Errorf("プラグイン %s を WASM にビルドできない: %w", name, err)
		}
	}

	// 2. プロジェクトごとに、一時ディレクトリで emit する
	env, err := isolatedEnv(repo, filepath.Join(tmp, "home"))
	if err != nil {
		return err
	}
	sets := []project{{root: mainDir, dirs: genDirs, specs: []string{"spec", filepath.Join("plugins", "design", "spec"), filepath.Join("plugins", "language", "spec"), filepath.Join(mainDir, "spec")}, users: []user{{mainDir, mainUsers}}}}
	for _, name := range pluginProjects {
		root := filepath.Join("plugins", name)
		sets = append(sets, project{root: root, dirs: []string{filepath.Join(root, "internal", "spec")}, specs: []string{filepath.Join(root, "spec")}, users: []user{{root, []string{"./..."}}}})
	}
	language := project{root: filepath.Join("plugins", "language"), dirs: languageDirs, specs: []string{"spec", filepath.Join("plugins", "design", "spec"), filepath.Join("plugins", "language", "spec")}}
	for _, dir := range languageUsers {
		language.users = append(language.users, user{dir, []string{"./..."}})
	}
	sets = append(sets, language)
	// 作り直す hozoc のプロジェクトは、設定の projects で、互いの仕様を読む: どのプロジェクトの仕様も、複製する
	var rustSpecs []string
	for _, root := range rustProjects {
		rustSpecs = append(rustSpecs, filepath.Join(root, "spec"))
	}
	for _, root := range rustProjects {
		sets = append(sets, project{root: root, dirs: []string{filepath.Join(root, "src", "generated")}, specs: rustSpecs})
	}
	for i := range sets {
		set := &sets[i]
		set.work = filepath.Join(tmp, "work-"+strings.ReplaceAll(filepath.ToSlash(set.root), "/", "-"))
		if err := mirror(repo, set.work, ".", set.dirs, set.specs); err != nil {
			return fmt.Errorf("一時ディレクトリに写せない: %w", err)
		}
		if err := commandEnv(filepath.Join(set.work, set.root), env, io.Discard, stderr, hozoc, "build"); err != nil {
			return fmt.Errorf("%s で hozoc build が失敗した: %w", filepath.ToSlash(set.root), err)
		}
		// 手で書いたファイルも置いてある置き場: 生成物の隣に、リポジトリの、手で書いたファイルを複製する（vet が、パッケージの全体を見る）
		for _, dir := range set.dirs {
			if _, ok := mixed[dir]; !ok {
				continue
			}
			if err := copyHandwritten(filepath.Join(repo, dir), filepath.Join(set.work, dir), dir); err != nil {
				return fmt.Errorf("%s の、手で書いたファイルを写せない: %w", filepath.ToSlash(dir), err)
			}
		}
	}

	// 3. vet と、置き換えたつもりでのビルド
	for _, set := range sets {
		if len(set.users) == 0 {
			if err := generated(set); err != nil {
				return err
			}
			continue
		}
		if err := verify(repo, set, tmp, stderr); err != nil {
			keep = true
			return fmt.Errorf("生成したコードがコンパイルできないので、%s は置き換えていない（生成したものは %s に残した）: %w", places(set.dirs), set.work, err)
		}
	}

	// 4. 置き換える
	for _, set := range sets {
		for _, dir := range set.dirs {
			changed, err := replace(filepath.Join(repo, dir), filepath.Join(set.work, dir), dir)
			for _, c := range changed {
				fmt.Fprintln(stdout, strings.Replace(c, ": ", ": "+filepath.ToSlash(dir)+"/", 1))
			}
			if err != nil {
				return err
			}
		}
	}
	return nil
}

// mirror は、repo の dir（リポジトリのルートからの相対パス）を、work に足す: 置き場（outs。同じく相対パス）への道の上の
// ディレクトリは、本物のディレクトリにして中を同じに足し、置き場そのものは足さない（hozoc が書く）。仕様のファイルの置き場
// （copies。同じく相対パス）は、中を複製する（hozo.toml の sources の glob は、普通のファイルにだけ合い、シンボリックリンクには
// 合わない）。ほかは、シンボリックリンク。
func mirror(repo, work, dir string, outs, copies []string) error {
	onPath := dir == "."
	for _, c := range copies {
		if c == dir {
			return copyTree(filepath.Join(repo, dir), filepath.Join(work, dir))
		}
		if strings.HasPrefix(c, dir+string(filepath.Separator)) {
			onPath = true
		}
	}
	for _, out := range outs {
		if out == dir {
			return nil
		}
		if strings.HasPrefix(out, dir+string(filepath.Separator)) {
			onPath = true
		}
	}
	if !onPath {
		return os.Symlink(filepath.Join(repo, dir), filepath.Join(work, dir))
	}
	if err := os.MkdirAll(filepath.Join(work, dir), 0o755); err != nil {
		return err
	}
	entries, err := os.ReadDir(filepath.Join(repo, dir))
	if err != nil {
		return err
	}
	for _, e := range entries {
		if err := mirror(repo, work, filepath.Join(dir, e.Name()), outs, copies); err != nil {
			return err
		}
	}
	return nil
}

// copyTree は、ディレクトリ src の下を、dst に複製する（ディレクトリと普通のファイルだけ。シンボリックリンクは、たどらない）。
func copyTree(src, dst string) error {
	return filepath.WalkDir(src, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(src, p)
		if err != nil {
			return err
		}
		target := filepath.Join(dst, rel)
		if d.IsDir() {
			return os.MkdirAll(target, 0o755)
		}
		if !d.Type().IsRegular() {
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		return os.WriteFile(target, data, 0o644)
	})
}

// places は、置き場の一覧（メッセージ用）。
func places(dirs []string) string {
	var out []string
	for _, dir := range dirs {
		out = append(out, filepath.ToSlash(dir))
	}
	return strings.Join(out, " と ")
}

// isolatedEnv は、生成のために hozoc を走らせるときの環境変数: 今の環境から、プラグインの探索が見る場所
// （plugins/language/spec/plugin-protocol.hozo「探索」の HOZO_PLUGIN_PATH とホーム）を外したもの。生成物が、実行する人の環境に入っている
// プラグインに左右されないようにする（使うのは hozo.toml の plugin_dirs のものだけ）。ホームを空のディレクトリ home に
// 向けるので、ホームから決まるキャッシュの場所は、今の値を明示して渡す: go のものと、hozoc が、プラグインの WASM を、機械の
// 言葉に直したものを覚える置き場（HOZO_CACHE_DIR。plugins/language/spec/plugin-protocol.hozo「起動」。答えは、変わらない）。
func isolatedEnv(repo, home string) ([]string, error) {
	if err := os.MkdirAll(home, 0o755); err != nil {
		return nil, err
	}
	out, err := exec.Command("go", "env", "-json", "GOCACHE", "GOMODCACHE", "GOPATH").Output()
	if err != nil {
		return nil, fmt.Errorf("go env: %w", err)
	}
	var goEnv map[string]string
	if err := json.Unmarshal(out, &goEnv); err != nil {
		return nil, fmt.Errorf("go env: %w", err)
	}
	env := os.Environ()
	for _, name := range []string{"GOCACHE", "GOMODCACHE", "GOPATH"} {
		env = append(env, name+"="+goEnv[name])
	}
	if os.Getenv("HOZO_CACHE_DIR") == "" {
		if base, err := os.UserCacheDir(); err == nil {
			env = append(env, "HOZO_CACHE_DIR="+filepath.Join(base, "hozo"))
		}
	}
	return append(env, "HOME="+home, "USERPROFILE="+home, "HOZO_PLUGIN_PATH=", "HOZO_CONFIG=", "GOWORK=off"), nil
}

// generated は、プロジェクト set の置き場のどれにも、何かが生成されたことを確かめる。
func generated(set project) error {
	for _, rel := range set.dirs {
		files, err := outputs(filepath.Join(set.work, rel), rel)
		if err != nil {
			return err
		}
		if len(files) == 0 {
			return fmt.Errorf("%s に何も生成されなかった", filepath.ToSlash(rel))
		}
	}
	return nil
}

// verify は、プロジェクト set の置き場に生成したもの（set.work は、リポジトリを写したもの）がコンパイルできることを確かめる: まず、
// set.work の、そのプロジェクトのモジュールで、生成したパッケージを vet に通す。次に、リポジトリ repo の置き場の中身をそれに
// 置き換えたつもりで、使う側（set.users）を、それぞれのモジュールでビルドする。ディスクの上の repo の置き場には触れない
// （go の -overlay で差し替える。なくなるファイルは消えたものとして扱う）。置き場の一つにでも何も生成されていなければ、誤り。
// scratch は overlay の JSON を置く一時ディレクトリ。
func verify(repo string, set project, scratch string, stderr io.Writer) error {
	overlay := struct {
		Replace map[string]string
	}{Replace: map[string]string{}}
	vet := []string{"vet"}
	for _, rel := range set.dirs {
		fresh := filepath.Join(set.work, rel)
		oldFiles, err := outputs(filepath.Join(repo, rel), rel)
		if err != nil {
			return err
		}
		newFiles, err := outputs(fresh, rel)
		if err != nil {
			return err
		}
		if len(newFiles) == 0 {
			return fmt.Errorf("%s に何も生成されなかった", filepath.ToSlash(rel))
		}
		for f := range oldFiles {
			overlay.Replace[filepath.Join(repo, rel, f)] = "" // なくなるファイル
		}
		for f := range newFiles {
			overlay.Replace[filepath.Join(repo, rel, f)] = filepath.Join(fresh, f)
		}
		inModule, err := filepath.Rel(set.root, rel)
		if err != nil {
			return err
		}
		vet = append(vet, "./"+filepath.ToSlash(inModule)+"/...")
	}
	if len(set.dirs) == 0 {
		return errors.New("置き場がない")
	}
	if err := command(filepath.Join(set.work, set.root), io.Discard, stderr, "go", vet...); err != nil {
		return err
	}
	data, err := json.Marshal(overlay)
	if err != nil {
		return err
	}
	file := filepath.Join(scratch, "overlay.json")
	if err := os.WriteFile(file, data, 0o644); err != nil {
		return err
	}
	for _, u := range set.users {
		if err := command(filepath.Join(repo, u.dir), io.Discard, stderr, "go", append([]string{"build", "-overlay", file}, u.pkgs...)...); err != nil {
			return fmt.Errorf("%s: %w", filepath.ToSlash(u.dir), err)
		}
	}
	return nil
}

// replace は dst の中身を src の中身と同じにする: src にないファイルを消し、違うファイルと新しいファイルを書く。
// 同じ内容のファイルには触れない。変えたことを「written: <dst からの相対パス>」「removed: <同>」の行で返す（辞書順）。
func replace(dst, src, rel string) ([]string, error) {
	oldFiles, err := outputs(dst, rel)
	if err != nil {
		return nil, err
	}
	newFiles, err := outputs(src, rel)
	if err != nil {
		return nil, err
	}
	var changed []string
	for f := range oldFiles {
		if _, ok := newFiles[f]; ok {
			continue
		}
		if err := os.Remove(filepath.Join(dst, f)); err != nil {
			return changed, err
		}
		changed = append(changed, "removed: "+filepath.ToSlash(f))
	}
	for f, content := range newFiles {
		if old, ok := oldFiles[f]; ok && bytes.Equal(old, content) {
			continue
		}
		path := filepath.Join(dst, f)
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return changed, err
		}
		if err := os.WriteFile(path, content, 0o644); err != nil {
			return changed, err
		}
		changed = append(changed, "written: "+filepath.ToSlash(f))
	}
	sort.Strings(changed)
	return changed, nil
}

// manifest は、置き場の一覧のファイルの名前（hozoc build が、置き場ごとに書く。中身は、ルートからの相対パスの、JSON の配列）。
const manifest = ".hozoc-outputs.json"

// outputs は、置き場 dir（リポジトリのルートからの相対パスは rel）の、生成物を、dir からの相対パス → 内容で返す。ふつうの置き場では、
// 下の、すべてのファイル（tree）。手で書いたファイルも置いてある置き場（mixed）では、置き場の一覧が並べるファイルと、一覧そのものだけ
// （一覧がなければ、空）。
func outputs(dir, rel string) (map[string][]byte, error) {
	inProject, ok := mixed[rel]
	if !ok {
		return tree(dir)
	}
	out := map[string][]byte{}
	data, err := os.ReadFile(filepath.Join(dir, manifest))
	if os.IsNotExist(err) {
		return out, nil
	}
	if err != nil {
		return nil, err
	}
	var listed []string
	if err := json.Unmarshal(data, &listed); err != nil {
		return nil, fmt.Errorf("%s: %w", filepath.Join(dir, manifest), err)
	}
	out[manifest] = data
	for _, name := range listed {
		f, err := filepath.Rel(inProject, filepath.FromSlash(name))
		if err != nil || strings.HasPrefix(f, "..") {
			return nil, fmt.Errorf("%s が、置き場 %s の外のファイル %s を並べている", manifest, filepath.ToSlash(rel), name)
		}
		content, err := os.ReadFile(filepath.Join(dir, f))
		if err != nil {
			return nil, err
		}
		out[f] = content
	}
	return out, nil
}

// copyHandwritten は、置き場 src の、手で書いたファイル（生成物でないもの）を、dst に複製する。dst に、もうあるファイル（生成した
// もの）と、src の生成物（古い生成物）は、写さない。
func copyHandwritten(src, dst, rel string) error {
	generated, err := outputs(src, rel)
	if err != nil {
		return err
	}
	all, err := tree(src)
	if err != nil {
		return err
	}
	for f, content := range all {
		if _, ok := generated[f]; ok {
			continue
		}
		path := filepath.Join(dst, f)
		if _, err := os.Stat(path); err == nil {
			continue
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return err
		}
		if err := os.WriteFile(path, content, 0o644); err != nil {
			return err
		}
	}
	return nil
}

// tree は dir の下の普通のファイルを、dir からの相対パス → 内容で返す。dir がなければ空。
func tree(dir string) (map[string][]byte, error) {
	out := map[string][]byte{}
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		if !d.Type().IsRegular() {
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		out[rel], err = os.ReadFile(p)
		return err
	})
	if err != nil && !os.IsNotExist(err) {
		return nil, err
	}
	return out, nil
}

// command は dir で name を走らせる。失敗したら、何を走らせたかを添えた誤りを返す。
func command(dir string, stdout, stderr io.Writer, name string, args ...string) error {
	return commandEnv(dir, nil, stdout, stderr, name, args...)
}

// commandEnv は command と同じで、環境変数を env にする（nil なら今の環境）。
func commandEnv(dir string, env []string, stdout, stderr io.Writer, name string, args ...string) error {
	cmd := exec.Command(name, args...)
	cmd.Dir = dir
	cmd.Env = env
	cmd.Stdout = stdout
	cmd.Stderr = stderr
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s %s: %w", filepath.Base(name), strings.Join(args, " "), err)
	}
	return nil
}
