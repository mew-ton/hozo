package rustlang

import (
	"strings"
	"testing"
)

// TestTestMap は TestMap（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ12 の「テストの対応表」）: ケース一つは、
// `<名前>.case("<ラベル>", || {` の行から、同じ字下げの `});` の行まで。lines は、その間（クロージャの本体）。
func TestTestMap(t *testing.T) {
	content := strings.Join([]string{
		"pub fn run(c: &dyn Cases) {", // 1
		"    let mut s = hozo_runtime::testing::Suite::new();",
		"    s.case(\"app.a/OK\", || {", // 3
		"        let k = c.a();",
		"        if k {",
		"        });",                        // 6: 字下げの違う閉じは、閉じる行でない
		"    });",                            // 7
		"    s.case(\"app.b/\\u00e9\", || {", // 8
		"        c.b();",
		"    });", // 10
		"    s.finish();",
		"}",
	}, "\n")
	got, err := TestMap("src/app/testkit/leaves.rs", content)
	if err != nil {
		t.Fatal(err)
	}
	if len(got) != 2 {
		t.Fatalf("テストが %d 個（2 個のはず）: %+v", len(got), got)
	}
	if got[0].Name != "app.a/OK" || got[0].File != "src/app/testkit/leaves.rs" || got[0].Lines.Start != 4 || got[0].Lines.End != 6 {
		t.Errorf("一つ目: %+v", got[0])
	}
	if got[1].Name != "app.b/é" || got[1].Lines.Start != 9 || got[1].Lines.End != 9 {
		t.Errorf("二つ目: %+v", got[1])
	}
	for name, bad := range map[string]string{
		"名前が、文字列のリテラルでない": "    s.case(name, || {\n        x();\n    });",
		"閉じる行がない":         "    s.case(\"a\", || {\n        x();\n",
		"本体が空":            "    s.case(\"a\", || {\n    });",
	} {
		if _, err := TestMap("f.rs", bad); err == nil {
			t.Errorf("%s: 誤りにならない", name)
		}
	}
}
