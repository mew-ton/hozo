package sema

import (
	"strings"
	"testing"
)

// TestMatchSubjectMessages は、MATCH_REQ7 と RES_REQ5 の文面が、直し方を、今の書き方（丸括弧のある match (値 by C)、match (by C)。
// plugins/language/spec/grammar.hozo「配線」）で言うこと。丸括弧のない書き方（match 値 by C、match by C）は、SYN_REQ3 になるので、勧めない。
func TestMatchSubjectMessages(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model M { id: string; }
  state items: M[];
  classify Kind of M { A; B; }
  classify Stock of items { Empty; Filled; }
  fn f(m: M) {
    match (by Kind) { A => none; B => none; };
    match (by list) { Empty => none; HasItems => none; };
    match (m by Stock) { Empty => none; Filled => none; };
    match (m by list) { Empty => none; HasItems => none; };
  }
}
`, "b.hozo": `namespace b {
  fn g() {
    match (by a.Stock) { Empty => none; Filled => none; };
  }
}
`}, false)
	want := map[string]map[int]string{
		"a.hozo": {
			7:  "match (値 by Kind) と書く",
			8:  "match (値 by list) と書く",
			9:  "match (by Stock) と書く",
			10: "match (… by list) の対象の型",
		},
		"b.hozo": {3: "match (by …) では読めない"},
	}
	seen := 0
	for _, d := range res.Diags {
		if d.Code != "MATCH_REQ7" && d.Code != "RES_REQ5" {
			continue
		}
		path, line := fs.Path(d.Span.File), fs.Position(d.Span.File, d.Span.Start).Line
		part, ok := want[path][line]
		if !ok {
			t.Errorf("想定しない診断: %s:%d %s %s", path, line, d.Code, d.Message)
			continue
		}
		seen++
		if !strings.Contains(d.Message, part) {
			t.Errorf("%s:%d の文面に %q がない: %s", path, line, part, d.Message)
		}
		for _, old := range []string{"match by ", "match 値 by "} {
			if strings.Contains(d.Message, old) {
				t.Errorf("%s:%d の文面が、丸括弧のない書き方 %q を言う: %s", path, line, old, d.Message)
			}
		}
	}
	if seen != 5 {
		t.Errorf("MATCH_REQ7 / RES_REQ5 が %d 件（期待は 5 件）", seen)
		for _, d := range res.Diags {
			t.Logf("%s:%d %s %s", fs.Path(d.Span.File), fs.Position(d.Span.File, d.Span.Start).Line, d.Code, d.Message)
		}
	}
}
