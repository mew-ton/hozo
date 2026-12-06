package rustvalid

import (
	"fmt"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/rust/rustlang"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// dialectPatterns は、書き直しを確かめる正規表現（RE2）: Requirement.RUSTVALID_REQ5 の「pattern」の表の各行と、RE2 とクレート regex で
// 意味の違う書き方（\d、\w、\s、\b、文字クラスの中の &&、--、~~、[、\Q…\E、八進、(?i) の畳み込み、$）。
var dialectPatterns = []string{
	`^[a-z]+$`, `^#[0-9a-f]{6}$`, `^[A-Z]{2}-[0-9]+$`,
	`a.c`, `(?s)a.c`, `.`, `^.$`,
	`(?i)k`, `(?i)straße`, `(?i)σ`, `(?i)[a-c]+$`, `(?i:A)b`,
	`\d+`, `^\d+$`, `\w+`, `^\w+$`, `\s`, `\S`, `\D`, `\W`,
	`\bfoo\b`, `\Bfoo`, `x\b`,
	`(?m)^b$`, `^a|b$`, `\Aa`, `c\z`, `^$`, `(?m)$`,
	`(ab)*c`, `^(ab)+$`, `a{2,}?`, `^a{2,3}$`, `^x{0}$`, `^(?:a|b|)$`, `(?U)a+`, `a*?b`, `^(a|bc)?d`, `^(?:ab|cd){2}$`,
	`[^a]`, `^[^\n]+$`, `[\x{0}-\x{10FFFF}]`, `[^\x00-\x{10FFFF}]`, `^[\x{D7FF}-\x{E000}]$`,
	`\pL+`, `^\p{Greek}+$`, `^[[:alpha:]]+$`, `^[[:^digit:]]+$`, `\PN`,
	`\Qa.b\E`, `^\101$`, `[a&&b]`, `^[a-c--b]$`, `[~~]`, `a#b`, `^ $`, `\.`, `a\-b`, `[\[\]]`, `\{`, `^[$^&|]+$`,
	`日本+`, `^[ぁ-ん]+$`, `\x{1F600}`, `^\t`, "^\u00e9$",
}

// dialectInputs は、どの正規表現にも当てる文字列。
var dialectInputs = []string{
	"", "a", "b", "c", "d", "abc", "ABC", "aXc", "a\nc", "ac", "k", "K", "\u212a", "foo", "afoo", "foo bar", "éx", "a\nb\nc", "b\n",
	"#00ff00", "#00FF00", "AB-12", "ab-12", "aa", "aaa", "aaaa", "ab", "abab", "abcd", "bcd", "abd", "cdab", "日本本", "ぁ", "😀",
	"straße", "STRASSE", "STRAẞE", "Σ", "σ", "ς", "a&b", "a-b", "~", "a#b", " ", ".", "a.b", "A", "123", "١٢٣", "\t", "\u00a0",
	"x", "\u00e9", "αβγ", "[", "]", "{", "$^&|", "\ud7ff", "\ue000",
}

// patternDialect は Requirement.RUSTVALID_REQ5 の「pattern」: 書き直した正規表現を、hozo-runtime の Pattern で当てた結果が、どの
// 正規表現と文字列でも、Go の regexp（RE2）で当てた結果と同じであること。生成した Rust のテストを、クレートに組んで走らせる。
func patternDialect(t *testing.T) {
	var b strings.Builder
	b.WriteString("//! rust-valid の統合テストが作る（regex_test.go の patternDialect）。\n\nuse hozo_runtime::valid::Pattern;\n\n#[test]\nfn dialect() {\n    let mut failed = Vec::new();\n")
	for _, re := range dialectPatterns {
		goRe := regexp.MustCompile(re)
		fmt.Fprintf(&b, "    let p = Pattern::new(%s);\n", rustlang.RustString(rustRegex(re)))
		for _, in := range dialectInputs {
			fmt.Fprintf(&b, "    if p.is_match(%s) != %t {\n        failed.push(format!(\"{:?} ({:?}) on {:?}: want %t\", %s, %s, %s));\n    }\n",
				rustlang.RustString(in), goRe.MatchString(in), goRe.MatchString(in), rustlang.RustString(re), rustlang.RustString(rustRegex(re)), rustlang.RustString(in))
		}
	}
	b.WriteString("    assert!(failed.is_empty(), \"{}\", failed.join(\"\\n\"));\n}\n")
	out, err := rusttest.Build(t, rusttest.Project{Extra: map[string]string{"src/lib.rs": "//! 書き直した正規表現を確かめるだけのクレート（中身はない）。\n", "tests/dialect.rs": b.String()}}, "test", "--locked", "--test", "dialect")
	if err != nil {
		t.Fatalf("書き直した正規表現の結果が、RE2 と違う: %v\n%s", err, out)
	}
	if !strings.Contains(out, "test result: ok. 1 passed") {
		t.Fatalf("テスト dialect が走らなかった:\n%s", out)
	}
}

// rustRegexForms は、書き直しの形（Requirement.RUSTVALID_REQ5 の「pattern」の表の各行）。
func rustRegexForms(t *testing.T) {
	for re, want := range map[string]string{
		`^#[0-9a-f]{6}$`:      `^\#[0-9a-f]{6}$`,
		`a-b&c~d e`:           `a\-b\&c\~d\x{20}e`,
		`(?i)k`:               `[Kk\x{212A}]`,
		`(?i)1`:               `1`,
		`[^a]`:                `[^a]`,
		`[^\n]`:               `[^\n]`,
		`.`:                   `[^\n]`,
		`(?s).`:               `(?s:.)`,
		`[\x{0}-\x{10FFFF}]`:  `(?s:.)`,
		`[^\x00-\x{10FFFF}]`:  `[^\x{0}-\x{10FFFF}]`,
		`(?m)^a$`:             `(?m:^)a(?m:$)`,
		`\Aa\z`:               `^a$`,
		`\bx\B`:               `(?-u:\b)x(?-u:\B)`,
		`(ab)*c`:              `(?:ab)*c`,
		`ab+`:                 `ab+`,
		`(?:ab){2,}?`:         `(?:ab){2,}?`,
		`a{2,3}`:              `a{2,3}`,
		`(a|b)c`:              `(?:[a-b])c`,
		`(ab|cd)e`:            `(?:ab|cd)e`,
		`ab|cd`:               `ab|cd`,
		`(ab|cd)+`:            `(?:ab|cd)+`,
		`a(?:ab|cd)*`:         `a(?:ab|cd)*`,
		`\d`:                  `[0-9]`,
		`\Qa.b\E`:             `a\.b`,
		`^$`:                  `^$`,
		`a|`:                  `a|(?:)`,
		`\x{1F600}`:           `\x{1F600}`,
		`[\x{CFFF}-\x{E000}]`: `[\x{CFFF}-\x{D7FF}\x{E000}]`,
	} {
		if got := rustRegex(re); got != want {
			t.Errorf("rustRegex(%q) = %q, want %q", re, got, want)
		}
	}
}
