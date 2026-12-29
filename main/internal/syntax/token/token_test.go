package token

import (
	"bufio"
	"os"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// TestKeywordsMatchGrammar は token.Keywords と plugins/language/spec/grammar.hozo「Keywords」の予約語・文脈キーワードが同じ集合であることを確かめる
// （CONTRIBUTING.md「文書とコードの一致」）。
func TestKeywordsMatchGrammar(t *testing.T) {
	reserved, contextual := readKeywordTables(t, "../../../../plugins/language/spec/grammar.hozo")
	got := make([]string, 0, len(Keywords))
	for k := range Keywords {
		got = append(got, k)
	}
	sort.Strings(got)
	sort.Strings(reserved)
	if strings.Join(got, " ") != strings.Join(reserved, " ") {
		t.Errorf("Keywords と plugins/language/spec/grammar.hozo「Keywords」が違う\n Keywords: %v\n grammar:  %v", got, reserved)
	}
	c := append([]string(nil), Contextual...)
	sort.Strings(c)
	sort.Strings(contextual)
	if strings.Join(c, " ") != strings.Join(contextual, " ") {
		t.Errorf("Contextual と plugins/language/spec/grammar.hozo「Keywords」の文脈キーワードが違う\n Contextual: %v\n grammar:    %v", c, contextual)
	}
}

// readKeywordTables は plugins/language/spec/grammar.hozo の @spec.rule 行から、予約語と文脈キーワードのバッククォートの語を拾う。
func readKeywordTables(t *testing.T, path string) (reserved, contextual []string) {
	t.Helper()
	f, err := os.Open(path)
	if err != nil {
		t.Fatalf("plugins/language/spec/grammar.hozo を開けない: %v", err)
	}
	defer f.Close()
	code := regexp.MustCompile("`([^`]+)`")
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		line := sc.Text()
		switch {
		case strings.Contains(line, "@spec.rule 予約語（"):
			_, rest, ok := strings.Cut(line, ":")
			if !ok {
				continue
			}
			for _, m := range code.FindAllStringSubmatch(rest, -1) {
				reserved = append(reserved, m[1])
			}
		case strings.Contains(line, "@spec.rule 文脈キーワード:"):
			_, rest, ok := strings.Cut(line, ":")
			if !ok {
				continue
			}
			// 括弧内の説明（例: `outer throws`、`for`/`any`）を除き、項目として列挙された語だけを拾う。
			cleaned := regexp.MustCompile(`（[^）]*）`).ReplaceAllString(rest, "")
			for _, m := range code.FindAllStringSubmatch(cleaned, -1) {
				contextual = append(contextual, m[1])
			}
		}
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	if len(reserved) == 0 || len(contextual) == 0 {
		t.Fatalf("plugins/language/spec/grammar.hozo「Keywords」の行が読めない: reserved=%d contextual=%d", len(reserved), len(contextual))
	}
	return reserved, contextual
}

func TestKindString(t *testing.T) {
	tests := []struct {
		k    Kind
		want string
	}{
		{Namespace, "namespace"},
		{True, "true"},
		{Semicolon, ";"},
		{StarStar, "**"},
		{Arrow, "=>"},
		{ThinArrow, "->"},
		{Catch, "catch"},
		{Ident, "識別子"},
		{EOF, "ファイルの終わり"},
		{Kind(9999), "不明な字句"},
	}
	for _, tt := range tests {
		if got := tt.k.String(); got != tt.want {
			t.Errorf("Kind(%d).String() = %q, want %q", tt.k, got, tt.want)
		}
	}
}

func TestKindPredicates(t *testing.T) {
	if !Model.IsKeyword() || Ident.IsKeyword() || Semicolon.IsKeyword() {
		t.Error("IsKeyword")
	}
	for _, k := range []Kind{String, Int, Float, Duration, True, False} {
		if !k.IsLiteral() {
			t.Errorf("%s.IsLiteral() = false", k)
		}
	}
	if Ident.IsLiteral() || None.IsLiteral() {
		t.Error("IsLiteral")
	}
	if !IsContextual("post") || IsContextual("op") {
		t.Error("IsContextual")
	}
}

// TestTypeNames は、核の型と形の名前（plugins/language/spec/grammar.hozo「Keywords」の 14 語）が、予約語でも、文脈キーワードでもなく、
// 仕様の行に並ぶ語と、同じ集合であることを確かめる。
func TestTypeNames(t *testing.T) {
	names := TypeNames()
	if len(names) != 14 {
		t.Fatalf("TypeNames は 14 語のはずが %d: %v", len(names), names)
	}
	for _, w := range names {
		if _, reserved := Keywords[w]; reserved || IsContextual(w) {
			t.Errorf("%q は、予約語でも文脈キーワードでもないはず", w)
		}
		if !IsTypeName(w) {
			t.Errorf("IsTypeName(%q) = false", w)
		}
	}
	if IsTypeName("fn") || IsTypeName("Time") || !IsCoreTypeName("time") || IsCoreTypeName("list") || !IsShapeName("single") || IsShapeName("never") {
		t.Error("IsTypeName / IsCoreTypeName / IsShapeName")
	}
	data, err := os.ReadFile("../../../../plugins/language/spec/grammar.hozo")
	if err != nil {
		t.Fatal(err)
	}
	want := "`" + strings.Join(names, "` `") + "` の 14 語は"
	if !strings.Contains(string(data), want) {
		t.Errorf("plugins/language/spec/grammar.hozo「Keywords」に、TypeNames の並びがない: %s", want)
	}
}
