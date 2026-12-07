package tests

import (
	"bytes"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// このファイルは、プラグインの診断が、hozoc build --no-emit で出ることを、本物のプラグインで確かめる（main/spec/cli.hozo の check の手順の 4、
// plugins/language/docs/plugin-protocol.md「語彙のプラグイン」「起動」「read」「emit」、決定 LANG_ADR55、LANG_ADR57、LANG_ADR61）。
//
// 検査は、プラグインに emit を頼み、その答えの診断を使う。SDK が、要求の並びを回すことは、plugin の TestRunEmitBatch、hozoc が、
// プラグインごとに一回、受け持つ出力を並べて頼むことは、main/internal/project の TestPluginAnswersPerOutput。ここは、その二つが、
// コマンドとして、つながっていること。

// pluginCheckProject は、プラグインの単体テストの入力 plugins/<plugin>/internal/<pkg>/testdata/<name>/ を、一時ディレクトリの
// プロジェクトに写す: hozo.toml と .hozo と、Go の基底が import パスを決めるための go.mod（goModFor）。プラグインは、
// マニフェストの wasm（TestMain がビルドしたもの）を動かす。
func pluginCheckProject(t *testing.T, plugin, pkg, name string) string {
	t.Helper()
	src := filepath.Join(repoPluginsDir, plugin, "internal", pkg, "testdata", name)
	root := t.TempDir()
	entries, err := os.ReadDir(src)
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range entries {
		if e.IsDir() || !(e.Name() == "hozo.toml" || strings.HasSuffix(e.Name(), ".hozo")) {
			continue
		}
		data, err := os.ReadFile(filepath.Join(src, e.Name()))
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, e.Name()), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(filepath.Join(root, "go.mod"), []byte(goModFor(t, "example.com/app")), 0o644); err != nil {
		t.Fatal(err)
	}
	return root
}

// TestPluginDiagnosticsAtCheck は、トランスパイラの診断（省略可能な配列を返す経路の GOHTTP_REQ13。plugins/go-http/docs/plugin-go-http.md「対象」）が、
// hozoc build --no-emit で、位置と一緒に出て、0 でない終了コードで終わること。hozoc build も、同じ診断で止まり、何も書き出さない。
// この入力は、http の語彙の検査（語彙のプラグイン http）を通る: 語彙のプラグインの後に、go-http が、頼まれている。
func TestPluginDiagnosticsAtCheck(t *testing.T) {
	root := pluginCheckProject(t, "go-http", "gohttp", "gohttp16")
	want, err := os.ReadFile(filepath.Join(repoPluginsDir, "go-http", "internal", "gohttp", "testdata", "gohttp16", "expected", "errors.txt"))
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSpace(string(want)), "\n")

	var stdout, stderr bytes.Buffer
	code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr)
	out := stderr.String()
	if code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, out)
	}
	// プラグインの統合テストが待つ診断（コード、位置の宣言、文面）が、すべて、位置（ファイル、行、列）と一緒に出る
	located := regexp.MustCompile(`(?m)^app\.hozo:\d+:\d+: error\[GOHTTP_REQ13\]: `)
	if got := len(located.FindAllString(out, -1)); got != len(lines) {
		t.Errorf("位置の付いた GOHTTP_REQ13 が %d 件（期待は %d 件）\n%s", got, len(lines), out)
	}
	for _, l := range lines {
		f := strings.SplitN(l, "\t", 3)
		if len(f) != 3 || !strings.Contains(out, "error[GOHTTP_REQ13]: "+f[2]) {
			t.Errorf("診断が出ない: %s", l)
		}
	}
	if !strings.Contains(out, fmt.Sprintf("%d errors, 0 warnings", len(lines))) {
		t.Errorf("数が合わない（期待は %d errors）\n%s", len(lines), out)
	}

	// emit も、同じ診断で止まり、何も書き出さない
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 1 || !strings.Contains(stderr.String(), "error[GOHTTP_REQ13]") {
		t.Errorf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen")); err == nil {
		t.Error("診断があるのに、emit が、ファイルを書き出した")
	}
}

// TestCheckPassesThenEmitPasses は、hozoc build --no-emit が通った仕様は、hozoc build で、プラグインの errors に止められないこと:
// 通信に出せる union を持つ入力（go-http の unions）で、check も emit も、0 で終わる。
func TestCheckPassesThenEmitPasses(t *testing.T) {
	root := pluginCheckProject(t, "go-http", "gohttp", "unions")
	var stdout, stderr bytes.Buffer
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 || stdout.String() != "0 errors, 0 warnings\n" {
		t.Fatalf("hozoc build --no-emit の終了コード = %d\n%s%s", code, stdout.String(), stderr.String())
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 0 {
		t.Fatalf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen", "api", "http.go")); err != nil {
		t.Errorf("emit が、gen/api/http.go を書き出していない: %v", err)
	}
}

// vocabularyProject は、語彙の読み解きの単体テストの入力 plugins/<語彙>/<library>/testdata/<name>/ の .hozo を、一時ディレクトリの
// プロジェクトに写し、hozo.toml を config の中身で置く。期待する診断（その expected/errors.txt の行）も返す。
func vocabularyProject(t *testing.T, library, name, config string) (root string, lines []string) {
	t.Helper()
	src := filepath.Join("..", "plugins", strings.TrimSuffix(library, "vocab"), library, "testdata", name)
	root = t.TempDir()
	sources, err := filepath.Glob(filepath.Join(src, "*.hozo"))
	if err != nil || len(sources) == 0 {
		t.Fatalf("%s に .hozo がない（%v）", src, err)
	}
	for _, path := range sources {
		data, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, filepath.Base(path)), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(filepath.Join(root, "hozo.toml"), []byte(config), 0o644); err != nil {
		t.Fatal(err)
	}
	want, err := os.ReadFile(filepath.Join(src, "expected", "errors.txt"))
	if err != nil {
		t.Fatal(err)
	}
	return root, strings.Split(strings.TrimSpace(string(want)), "\n")
}

// wantVocabularyDiagnostics は、hozoc の出力 out に、期待する診断 lines（コード code、位置の宣言、文面）が、どれも、位置（ファイル、行、列）と
// 一緒に、一度ずつ出ていて、数が合うことを確かめる。
func wantVocabularyDiagnostics(t *testing.T, out, code string, lines []string) {
	t.Helper()
	located := regexp.MustCompile(`(?m)^app\.hozo:\d+:\d+: error\[` + regexp.QuoteMeta(code) + `\]: `)
	if got := len(located.FindAllString(out, -1)); got != len(lines) {
		t.Errorf("位置の付いた %s が %d 件（期待は %d 件）\n%s", code, got, len(lines), out)
	}
	for _, l := range lines {
		f := strings.SplitN(l, "\t", 3)
		if len(f) != 3 || strings.Count(out, "error["+code+"]: "+f[2]+"\n") != 1 {
			t.Errorf("診断が、ちょうど一度、出ていない: %s", l)
		}
	}
	if !strings.Contains(out, fmt.Sprintf("%d errors, 0 warnings", len(lines))) {
		t.Errorf("数が合わない（期待は %d errors）\n%s", len(lines), out)
	}
}

// TestVocabularyDiagnosticsWithoutUnits は、語彙のプラグインが、出力の単位がなくても、働くこと（plugins/language/docs/plugin-protocol.md
// 「語彙のプラグイン」、決定 LANG_ADR57）: 単位を一つも持たない設定の仕様が、通信に出せない union を、経路に
// 使っていれば（HTTP_REQ11。plugins/http/spec/http.hozo の Wire.HTTP_REQ3（union））、hozoc build --no-emit が、本物の語彙のプラグイン http の診断を、
// 位置と一緒に出して、0 でない終了コードで終わる。
func TestVocabularyDiagnosticsWithoutUnits(t *testing.T) {
	root, lines := vocabularyProject(t, "httpvocab", "http5", "# 単位は、一つもない\n[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")
	var stdout, stderr bytes.Buffer
	code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr)
	if code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "HTTP_REQ11", lines)

	// http の語彙を、正しく使っている仕様（plugins/http/httpvocab の入力 namespaces）は、単位がなくても、通る
	root, _ = vocabularyProject(t, "httpvocab", "http5", "[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")
	ok, err := os.ReadFile(filepath.Join("..", "plugins", "http", "httpvocab", "testdata", "namespaces", "app.hozo"))
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "app.hozo"), ok, 0o644); err != nil {
		t.Fatal(err)
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 || !strings.HasPrefix(stdout.String(), "0 errors") {
		t.Errorf("正しい仕様の hozoc build --no-emit の終了コード = %d\n%s%s", code, stdout.String(), stderr.String())
	}
}

// TestVocabularyDiagnosticsBeforeEmit は、同じ仕様に、go-http の単位を足しても、語彙の使い方の診断（HTTP_REQ11）が、一度だけ出ること
// （plugins/language/docs/plugin-protocol.md「語彙のプラグイン」: 語彙のプラグインが error を返したら、emit は、頼まない。go-http は、同じ診断を、
// 自分では返さない）。hozoc build も、同じ診断で止まり、何も書き出さない。
func TestVocabularyDiagnosticsBeforeEmit(t *testing.T) {
	config := "[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"app\"\ntranspilers = [\"go\", \"go-valid\", \"go-http\"]\nout = \"gen/app\"\n"
	root, lines := vocabularyProject(t, "httpvocab", "http5", config)
	var stdout, stderr bytes.Buffer
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "HTTP_REQ11", lines)
	if strings.Contains(stderr.String(), "GOHTTP-") {
		t.Errorf("語彙の使い方の誤りが、go-http の診断としても出た\n%s", stderr.String())
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 1 || !strings.Contains(stderr.String(), "error[HTTP_REQ11]") {
		t.Errorf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen")); err == nil {
		t.Error("診断があるのに、build が、ファイルを書き出した")
	}
}

// TestValidVocabularyDiagnostics は、語彙のプラグイン valid が、制約の使い方の誤り（VALID_REQ3。plugins/valid/docs/plugin-valid.md「診断」）を、
// 出力の単位がなくても、位置と一緒に出すこと（決定 HTTP_ADR5）。同じ仕様に、go-valid の単位を足しても、
// 診断は、一度だけ出る: 語彙のプラグインが error を返したら、emit は、頼まない（go-valid は、同じ診断を、自分では返さない。
// plugins/go-valid/docs/plugin-go-valid.md「診断」）。hozoc build も、同じ診断で止まり、何も書き出さない。
func TestValidVocabularyDiagnostics(t *testing.T) {
	root, lines := vocabularyProject(t, "validvocab", "valid1", "# 単位は、一つもない\n[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")
	var stdout, stderr bytes.Buffer
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "VALID_REQ3", lines)

	// 制約を、正しく使っている仕様（plugins/valid/validvocab の入力 clean）は、単位がなくても、通る
	ok, err := os.ReadFile(filepath.Join("..", "plugins", "valid", "validvocab", "testdata", "clean", "app.hozo"))
	if err != nil {
		t.Fatal(err)
	}
	clean := t.TempDir()
	for name, data := range map[string][]byte{"app.hozo": ok, "hozo.toml": []byte("[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")} {
		if err := os.WriteFile(filepath.Join(clean, name), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, clean, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 || !strings.HasPrefix(stdout.String(), "0 errors") {
		t.Errorf("正しい仕様の hozoc build --no-emit の終了コード = %d\n%s%s", code, stdout.String(), stderr.String())
	}

	config := "[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"app\"\ntranspilers = [\"go\", \"go-valid\"]\nout = \"gen/app\"\n"
	root, lines = vocabularyProject(t, "validvocab", "valid1", config)
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "VALID_REQ3", lines)
	if strings.Contains(stderr.String(), "GOVALID_") || strings.Contains(stderr.String(), "PLG-") {
		t.Errorf("制約の使い方の誤りが、go-valid からも出た\n%s", stderr.String())
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 1 || !strings.Contains(stderr.String(), "error[VALID_REQ3]") {
		t.Errorf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen")); !os.IsNotExist(err) {
		t.Errorf("診断で止まったのに、gen/ がある（%v）", err)
	}
}

// TestCLIVocabularyDiagnostics は、語彙のプラグイン cli が、語彙 cli の使い方の誤り（CLI_REQ6。plugins/cli/spec/requirements.hozo の
// Requirement.CLI_REQ6）を、出力の単位がなくても、位置と一緒に出すこと（決定 HTTP_ADR5、CLI_ADR2）。同じ仕様に、go-cli の単位を足しても、
// 診断は、一度だけ出る: 語彙のプラグインが error を返したら、emit は、頼まない（go-cli は、同じ診断を、自分では返さない。
// plugins/go-cli/docs/plugin-go-cli.md「この文書が決めること」）。hozoc build も、同じ診断で止まり、何も書き出さない。
func TestCLIVocabularyDiagnostics(t *testing.T) {
	root, lines := vocabularyProject(t, "clivocab", "cli6", "# 単位は、一つもない\n[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"cli\"]\n")
	var stdout, stderr bytes.Buffer
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "CLI_REQ6", lines)

	// 語彙 cli を、正しく使っている仕様（plugins/cli/clivocab の入力 clean）は、単位がなくても、通る
	ok, err := os.ReadFile(filepath.Join("..", "plugins", "cli", "clivocab", "testdata", "clean", "app.hozo"))
	if err != nil {
		t.Fatal(err)
	}
	clean := t.TempDir()
	for name, data := range map[string][]byte{"app.hozo": ok, "hozo.toml": []byte("[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"cli\", \"valid\"]\n")} {
		if err := os.WriteFile(filepath.Join(clean, name), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, clean, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 || !strings.HasPrefix(stdout.String(), "0 errors") {
		t.Errorf("正しい仕様の hozoc build --no-emit の終了コード = %d\n%s%s", code, stdout.String(), stderr.String())
	}

	config := "[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"app\"\ntranspilers = [\"go\", \"go-valid\", \"go-cli\"]\nout = \"gen/app\"\n"
	root, lines = vocabularyProject(t, "clivocab", "cli6", config)
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "CLI_REQ6", lines)
	if strings.Contains(stderr.String(), "GOCLI_") || strings.Contains(stderr.String(), "PLG-") {
		t.Errorf("語彙 cli の使い方の誤りが、go-cli からも出た\n%s", stderr.String())
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 1 || !strings.Contains(stderr.String(), "error[CLI_REQ6]") {
		t.Errorf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen")); !os.IsNotExist(err) {
		t.Errorf("診断で止まったのに、gen/ がある（%v）", err)
	}
}

// TestDBVocabularyDiagnostics は、語彙のプラグイン db が、db のデコレータと宣言の食い違い（DB_REQ16。plugins/db/docs/plugin-db.md「診断」）を、
// 出力の単位がなくても、位置と一緒に出すこと（決定 HTTP_ADR5）。同じ仕様に、go-sqlite の単位を足しても、
// 診断は、一度だけ出る: 語彙のプラグインが error を返したら、emit は、頼まない（go-sqlite は、同じ診断を、自分では返さない。
// plugins/go-sqlite/docs/plugin-go-sqlite.md「診断」）。hozoc build も、同じ診断で止まり、何も書き出さない。
func TestDBVocabularyDiagnostics(t *testing.T) {
	root, lines := vocabularyProject(t, "dbvocab", "db6", "# 単位は、一つもない\n[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")
	var stdout, stderr bytes.Buffer
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "DB_REQ16", lines)

	// db の語彙を、正しく使っている仕様（単位のない名前空間の、表の状態と read を含む。plugins/db/dbvocab の入力 clean）は、単位がなくても、通る
	ok, err := os.ReadFile(filepath.Join("..", "plugins", "db", "dbvocab", "testdata", "clean", "app.hozo"))
	if err != nil {
		t.Fatal(err)
	}
	clean := t.TempDir()
	for name, data := range map[string][]byte{"app.hozo": ok, "hozo.toml": []byte("[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [\"browser\", \"db\", \"design\", \"fs\", \"http\", \"valid\"]\n")} {
		if err := os.WriteFile(filepath.Join(clean, name), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, clean, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 || !strings.HasPrefix(stdout.String(), "0 errors") {
		t.Errorf("正しい仕様の hozoc build --no-emit の終了コード = %d\n%s%s", code, stdout.String(), stderr.String())
	}

	config := "[options.go]\nmodule = \"example.com/app\"\n\n[[emit]]\nnamespace = \"app\"\ntranspilers = [\"go\", \"go-sqlite\"]\nout = \"gen/app\"\n"
	root, lines = vocabularyProject(t, "dbvocab", "db6", config)
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build", "--no-emit"}, &stdout, &stderr); code != 1 {
		t.Fatalf("hozoc build --no-emit の終了コード = %d（期待は 1: CheckFailed）\n%s", code, stderr.String())
	}
	wantVocabularyDiagnostics(t, stderr.String(), "DB_REQ16", lines)
	if strings.Contains(stderr.String(), "GOSQL-") || strings.Contains(stderr.String(), "PLG-") {
		t.Errorf("db の語彙の食い違いが、go-sqlite からも出た\n%s", stderr.String())
	}
	stdout.Reset()
	stderr.Reset()
	if code := hozocCorpus(t, root, []string{"build"}, &stdout, &stderr); code != 1 || !strings.Contains(stderr.String(), "error[DB_REQ16]") {
		t.Errorf("hozoc build の終了コード = %d\n%s", code, stderr.String())
	}
	if _, err := os.Stat(filepath.Join(root, "gen")); !os.IsNotExist(err) {
		t.Errorf("診断で止まったのに、gen/ がある（%v）", err)
	}
}
