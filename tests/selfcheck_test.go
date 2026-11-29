package tests

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/internal/app"
	"github.com/mew-ton/hozo/internal/gen/hozo/cli/cli"
)

// hozocMain は cmd/hozoc/main.go と同じ組み立て（internal/app（パッケージ app の説明））: 生成した cli.Main に
// internal/app の App の Ops（コマンドの行の Ops。葉の op と状態の単位の実装を compiler.New に渡したものを、呼ぶ）と Presenter を渡す。作業ディレクトリは tests/ で、
// hozo.toml は親（リポジトリ直下）に見つかる。
func hozocMain(args []string, stdout, stderr io.Writer) int {
	return hozocMainIn("", args, stdout, stderr)
}

// hozocMainIn は dir を作業ディレクトリ（hozo.toml を探し始める場所）にして hozoc を走らせる。空なら os の作業ディレクトリ。
func hozocMainIn(dir string, args []string, stdout, stderr io.Writer) int {
	a := &app.App{Dir: dir, Stderr: stderr}
	return cli.Main(context.Background(), a.Ops(), app.Presenter{}, args, func(string) string { return "" }, stdout, stderr)
}

// TestSelfCheck は hozoc 自身（spec/cli.hozo と、リポジトリ直下の hozo.toml）が hozoc build --no-emit を error なしで通ること
// （docs/testing.md「コーパス」の最後の段落、docs/requirements.md「段階」の 2）。warning は許し、表示する。
func TestSelfCheck(t *testing.T) {
	var stdout, stderr bytes.Buffer
	code := hozocMain([]string{"build", "--no-emit"}, &stdout, &stderr)
	if code != 0 {
		t.Fatalf("hozoc build --no-emit の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	t.Logf("hozoc build --no-emit:\n%s", stdout.String())
}

// splitUninterpreted は、hozoc の text の出力 stdout から、CFG-26（解釈するトランスパイラがいないデコレータ。docs/config.md
// 「解釈するトランスパイラ」）の warning の行と、それを数えた要約の行（"0 errors, N warnings"）を除いた残りと、除いた warning の行を返す。
// warning が CFG-26 だけの出力に使う: ほかの診断の行と、要約の数の食い違いは、残りに残るので、呼ぶ側の比べで、失敗する。
func splitUninterpreted(stdout string) (rest string, warnings []string) {
	var kept []string
	for _, l := range strings.SplitAfter(stdout, "\n") {
		if strings.Contains(l, ": warning[CFG-26]: @") {
			warnings = append(warnings, strings.TrimSuffix(l, "\n"))
			continue
		}
		kept = append(kept, l)
	}
	summary := "0 errors, " + strconv.Itoa(len(warnings)) + " warnings\n"
	if len(warnings) == 1 {
		summary = "0 errors, 1 warning\n"
	}
	for i, l := range kept {
		if len(warnings) > 0 && l == summary {
			kept = append(kept[:i:i], kept[i+1:]...)
			break
		}
	}
	return strings.Join(kept, ""), warnings
}

// TestSelfEmitDryRun は hozoc 自身への emit --dry-run が、コミット済みの生成物（四つの単位の出力。四つ目は、IR の型の ir/types.go と ir/doc.go。はじめの三つは、基底 go と go-valid の
// internal/gen/hozo/compiler/ と、それに go-cli を足した internal/gen/hozo/cli/ と、基底 go と go-design の internal/gen/hozo/lsp/server/）と、ちょうど同じファイルを書く予定にすること（出力先ごとの記録
// .hozoc-outputs.json は、トランスパイラのファイルではないので、予定には出ない）。書き出さないこと。プラグインの WASM は、
// go でビルドするので、go がなければ飛ばす。
func TestSelfEmitDryRun(t *testing.T) {
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
	before := map[string][]byte{}
	for _, dir := range generatedDirs {
		for p, content := range readTree(t, filepath.Join("..", filepath.FromSlash(dir))) {
			before[dir+"/"+p] = content
		}
	}
	// 四つ目と五つ目の単位（IR の型、やり取りの形）の置き場 mixedDirs には、手で書いたファイルもある: 生成物は、置き場の一覧が並べるファイルだけ
	var listed []string
	for _, dir := range mixedDirs {
		var names []string
		if data, err := os.ReadFile(filepath.Join("..", dir, ".hozoc-outputs.json")); err != nil {
			t.Fatalf("%s の置き場の一覧がない（make generate）: %v", dir, err)
		} else if err := json.Unmarshal(data, &names); err != nil {
			t.Fatal(err)
		}
		listed = append(listed, names...)
	}
	for _, name := range listed {
		content, err := os.ReadFile(filepath.Join("..", filepath.FromSlash(name)))
		if err != nil {
			t.Fatal(err)
		}
		before[name] = content
	}
	var stdout, stderr bytes.Buffer
	code := hozocMain([]string{"build", "--dry-run"}, &stdout, &stderr)
	if code != 0 {
		t.Fatalf("hozoc build --dry-run の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	// hozoc 自身の仕様の warning は、CFG-26 が二つ: @fs.files（状態 sources と config）。どのトランスパイラも
	// 解釈せず、中身は、人が書いている（docs/vocab.md「解釈されなくてよいデコレータ」、決定 D433）
	rest, warnings := splitUninterpreted(stdout.String())
	var marks []string
	for _, w := range warnings {
		_, after, _ := strings.Cut(w, "warning[CFG-26]: ")
		mark, _, _ := strings.Cut(after, " ")
		marks = append(marks, mark)
	}
	if got := strings.Join(marks, ","); got != "@fs.files,@fs.files" {
		t.Errorf("CFG-26 の warning = %v, want [@fs.files @fs.files]", marks)
	}
	var written []string
	for _, l := range strings.Split(strings.TrimSpace(rest), "\n") {
		if p, ok := strings.CutPrefix(l, "written: "); ok {
			written = append(written, p)
		} else {
			t.Errorf("書く予定でない行: %q", l)
		}
	}
	var committed []string
	for p := range before {
		if filepath.Base(p) != ".hozoc-outputs.json" {
			committed = append(committed, p)
		}
	}
	sort.Strings(committed)
	if len(committed) == 0 || strings.Join(written, "\n") != strings.Join(committed, "\n") {
		t.Errorf("書く予定のファイルが、コミット済みの生成物と違う:\n予定:\n  %s\nコミット済み:\n  %s", strings.Join(written, "\n  "), strings.Join(committed, "\n  "))
	}
	for _, want := range []string{"internal/gen/hozo/cli/cli/cli.go", "internal/gen/hozo/cli/types/validate.go", "internal/gen/hozo/cli/ops.go", "internal/gen/hozo/compiler/ops.go", "internal/gen/hozo/compiler/types/types.go"} {
		if _, ok := before[want]; !ok {
			t.Errorf("%s がコミットされていない", want)
		}
	}
	// --dry-run は書き出さない
	for _, name := range listed {
		if content, err := os.ReadFile(filepath.Join("..", filepath.FromSlash(name))); err != nil || !bytes.Equal(before[name], content) {
			t.Errorf("--dry-run が %s を書き換えた（%v）", name, err)
		}
	}
	for _, dir := range generatedDirs {
		for p, content := range readTree(t, filepath.Join("..", filepath.FromSlash(dir))) {
			if !bytes.Equal(before[dir+"/"+p], content) {
				t.Errorf("--dry-run が %s/%s を書き換えた", dir, p)
			}
		}
	}
	t.Logf("hozoc build --dry-run:\n%s", stdout.String())
}
