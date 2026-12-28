// Command selfgen はプロジェクトの自己生成物を再生成する（`make generate`）。
//
// Go 向けの生成先は hozoc 自身が import するため、一時ディレクトリへ生成して
// `go vet` と `-overlay` ビルドを通した後にのみリポジトリへ反映する（生成器の不具合で
// 再生成不能になるのを防ぐ）。Rust 向けの生成先は hozoc から import しないため検証を省略する。
// 生成物が壊れていても動作するよう、独立した Go モジュールにしている。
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

var (
	mainDir = "main"
	genDirs = []string{filepath.Join(mainDir, "internal", "gen", "hozo", "compiler"), filepath.Join(mainDir, "internal", "gen", "hozo", "cli"), filepath.Join(mainDir, "internal", "gen", "hozo", "lsp", "server")}
	// mixed は手書きファイルが混在する出力先 → プロジェクトルートからの相対パス。マニフェスト記載ファイルのみ差し替える。
	mixed     = map[string]string{filepath.Join("plugins", "language", "go", "ir"): filepath.Join("go", "ir")}
	plugins   = []string{"go", "go-valid", "go-cli", "go-design", "rust", "rust-cli", "rust-design"}
	mainUsers = []string{"./internal/gen/...", "./internal/app/...", "./cmd/hozoc-old"}

	pluginProjects = []string{"cli", "db", "go", "go-cli", "go-design", "go-http", "go-sqlite", "go-valid", "http", "rust", "rust-cli", "rust-design", "rust-valid", "valid"}
	languageDirs   = []string{filepath.Join("plugins", "language", "go", "ir"), filepath.Join("plugins", "language", "go", "plugin")}
	// languageRust は Go のコンパイル検証の対象外で、生成されたことだけを確かめて反映する。
	languageRust  = []string{filepath.Join("plugins", "language", "rust", "src", "generated"), filepath.Join("plugins", "language", "rust", "src", "plugin")}
	languageUsers = []string{"plugins/language", "plugins/go", "plugins/rust", "plugins/valid", "plugins/db", "plugins/http", "plugins/cli", "plugins/go-valid", "plugins/go-sqlite", "plugins/go-http", "plugins/go-cli", "plugins/go-design", "plugins/rust-valid", "plugins/rust-design", "plugins/rust-cli", mainDir}
	// rustProjects は依存される側が先になる順序。
	rustProjects = []string{filepath.Join("apps", "common"), filepath.Join("apps", "config"), filepath.Join("apps", "analyzer"), filepath.Join("apps", "lint"), filepath.Join("apps", "plugin-host"), filepath.Join("apps", "transpile"), filepath.Join("apps", "coverage"), filepath.Join("apps", "language-server"), "cli"}
)

// user は生成物を差し替えた想定でビルド検証する対象モジュールとパッケージ。
type user struct {
	dir  string
	pkgs []string
}

// project は生成対象のプロジェクト定義。
type project struct {
	root string
	dirs []string
	// plain は dirs と同じく反映するが、Go のコンパイル検証はしない出力先。
	plain []string
	specs []string
	users []user
	work  string
}

func (p project) places() []string {
	return append(append([]string{}, p.dirs...), p.plain...)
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

	env, err := isolatedEnv(repo, filepath.Join(tmp, "home"))
	if err != nil {
		return err
	}
	sets := []project{{root: mainDir, dirs: genDirs, specs: []string{"spec", filepath.Join("plugins", "design", "spec"), filepath.Join("plugins", "language", "spec"), filepath.Join(mainDir, "spec")}, users: []user{{mainDir, mainUsers}}}}
	for _, name := range pluginProjects {
		root := filepath.Join("plugins", name)
		sets = append(sets, project{root: root, dirs: []string{filepath.Join(root, "internal", "spec")}, specs: []string{filepath.Join(root, "spec")}, users: []user{{root, []string{"./..."}}}})
	}
	language := project{root: filepath.Join("plugins", "language"), dirs: languageDirs, plain: languageRust, specs: []string{"spec", filepath.Join("plugins", "design", "spec"), filepath.Join("plugins", "language", "spec")}}
	for _, dir := range languageUsers {
		language.users = append(language.users, user{dir, []string{"./..."}})
	}
	sets = append(sets, language)
	// 各 Rust プロジェクトはルート仕様と互いの仕様を参照するため対象仕様ディレクトリを複製する。
	rustSpecs := []string{"spec"}
	for _, root := range rustProjects {
		rustSpecs = append(rustSpecs, filepath.Join(root, "spec"))
	}
	for _, root := range rustProjects {
		sets = append(sets, project{root: root, dirs: []string{filepath.Join(root, "src", "generated")}, specs: rustSpecs})
	}
	for i := range sets {
		set := &sets[i]
		set.work = filepath.Join(tmp, "work-"+strings.ReplaceAll(filepath.ToSlash(set.root), "/", "-"))
		if err := mirror(repo, set.work, ".", set.places(), set.specs); err != nil {
			return fmt.Errorf("一時ディレクトリに写せない: %w", err)
		}
		if err := commandEnv(filepath.Join(set.work, set.root), env, io.Discard, stderr, hozoc, "build"); err != nil {
			return fmt.Errorf("%s で hozoc build が失敗した: %w", filepath.ToSlash(set.root), err)
		}
		// 手書き混在ディレクトリでは vet がパッケージ全体を見られるよう手書きファイルも複製する。
		for _, dir := range set.dirs {
			if _, ok := mixed[dir]; !ok {
				continue
			}
			if err := copyHandwritten(filepath.Join(repo, dir), filepath.Join(set.work, dir), dir); err != nil {
				return fmt.Errorf("%s の、手で書いたファイルを写せない: %w", filepath.ToSlash(dir), err)
			}
		}
	}

	for _, set := range sets {
		if len(set.users) == 0 {
			if err := generated(set, set.dirs); err != nil {
				return err
			}
			continue
		}
		if err := generated(set, set.plain); err != nil {
			return err
		}
		if err := verify(repo, set, tmp, stderr); err != nil {
			keep = true
			return fmt.Errorf("生成したコードがコンパイルできないので、%s は置き換えていない（生成したものは %s に残した）: %w", places(set.dirs), set.work, err)
		}
	}

	for _, set := range sets {
		for _, dir := range set.places() {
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

// mirror は repo を work に構築する。出力先への経路は実ディレクトリ、仕様ディレクトリは実コピー
// （glob がシンボリックリンクに一致しないため）、出力先自体は除外し、それ以外はシンボリックリンクにする。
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

// copyTree はディレクトリと通常ファイルのみを複製する（シンボリックリンクは辿らない）。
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

func places(dirs []string) string {
	var out []string
	for _, dir := range dirs {
		out = append(out, filepath.ToSlash(dir))
	}
	return strings.Join(out, " と ")
}

// isolatedEnv は実行環境のプラグイン設定（HOZO_PLUGIN_PATH・HOME）を遮断しつつキャッシュ環境変数を引き継ぐ。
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

func generated(set project, dirs []string) error {
	for _, rel := range dirs {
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

// verify は一時ディレクトリで vet した後、リポジトリに書き込まず `-overlay` で利用側モジュールをビルド検証する。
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
			overlay.Replace[filepath.Join(repo, rel, f)] = ""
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

// replace は差分があるファイルのみ dst へ反映し、変更一覧を辞書順で返す。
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

const manifest = ".hozoc-outputs.json"

// outputs は生成物の一覧を返す（混在ディレクトリではマニフェスト記載ファイルとマニフェスト自身のみ）。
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

// copyHandwritten は src の手書きファイルのみを dst へ複製する（既存の生成物や旧生成物は除外）。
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

func command(dir string, stdout, stderr io.Writer, name string, args ...string) error {
	return commandEnv(dir, nil, stdout, stderr, name, args...)
}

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
