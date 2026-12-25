package sema

import (
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/source"
)

// TestValDiagnosticPositions は、名前を宣言する所についての診断（WIRE_REQ4、WIRE_REQ8、WIRE_REQ12）の位置が、
// 宣言した所（val の文、for の文、catch の節）の頭であること。名前を並べた val は、どの名前も、その文の頭。
func TestValDiagnosticPositions(t *testing.T) {
	const src = `namespace a {
  exception Busy;
  fn lookup(): string throws Busy;
  fn run(x: string, xs: string[]): string {
    val unused = lookup();
    val empty: string;
    val x = lookup();
    val first, second: string;
    first = lookup();
    val kept, xs: string;
    kept = lookup();
    for (val x of xs) {
      lookup();
    }
    try {
      lookup();
    } catch (x) {
      lookup();
    }
    return x;
  }
}`
	res, _ := analyzeProject(t, project{"a.hozo": src}, false)
	want := []struct{ code, at string }{
		{"WIRE_REQ8", "val unused"},
		{"WIRE_REQ12", "val empty"},
		{"WIRE_REQ4", "val x = "},
		{"WIRE_REQ12", "val first,"},
		{"WIRE_REQ8", "val first,"},
		{"WIRE_REQ4", "val kept, "},
		{"WIRE_REQ8", "val kept, "},
		{"WIRE_REQ4", "for (val x"},
		{"WIRE_REQ4", "catch (x)"},
	}
	got := map[string]bool{}
	for _, d := range res.Diags {
		if d.Span != nil {
			got[d.Code+"@"+src[d.Span.Start:][:min(10, len(src)-int(d.Span.Start))]] = true
		}
	}
	for _, w := range want {
		at := source.Offset(strings.Index(src, w.at))
		key := w.code + "@" + src[at:][:min(10, len(src)-int(at))]
		if !got[key] {
			t.Errorf("%s が、%q の頭にない。診断: %v", w.code, w.at, got)
		}
	}
	if len(res.Diags) != len(want) {
		t.Errorf("診断の数 = %d, want %d: %+v", len(res.Diags), len(want), res.Diags)
	}
}
