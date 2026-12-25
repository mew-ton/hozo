package sema

import (
	"bytes"
	"path/filepath"
	"testing"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestCorpusDesign はコーパス design（CONTRIBUTING.md「コーパス」）を、語彙のプラグインの語彙と一緒に解析し、error が出ないことを確かめる。
// warning は許し、表示する（README.md の想定は error も warning もなし）。
func TestCorpusDesign(t *testing.T) {
	dir := filepath.Join("..", "..", "..", "cli", "tests", "corpus", "design")
	p := loadDir(t, dir)
	fs, files := parseProject(t, p, true)
	res := Analyze(fs, files)

	var buf bytes.Buffer
	_ = diag.WriteText(&buf, res.Diags, fs)
	if errors, _ := diag.Count(res.Diags); errors > 0 {
		t.Fatalf("コーパスに error がある:\n%s", buf.String())
	}
	t.Logf("診断:\n%s", buf.String())

	// Program は JSON に書けて、読み戻せる（plugins/language/spec/ir-spec.hozo「JSON」）。
	data, err := ir.Marshal(res.Program)
	if err != nil {
		t.Fatal(err)
	}
	if len(data) == 0 {
		t.Fatal("JSON が空")
	}
	// 設計書の例の要点が IR に残っている。
	for _, fqn := range []string{"server.User", "server.PublicUser", "client.OrderPage.Ready", "client.openOrders", "client.WarrantyAvailable", "db.table", "browser.localStorage", "browser.page.fallback"} {
		if res.Program.Lookup(fqn) == nil {
			t.Errorf("%s が Program にない", fqn)
		}
	}
	if len(res.Program.Binds) != 1 || res.Program.Binds[0].State != "client.token" || res.Program.Binds[0].Target.Namespace != "server" {
		t.Errorf("bind が正規化されていない: %+v", res.Program.Binds)
	}
	if len(res.Refs) == 0 {
		t.Error("Refs が空")
	}
}
