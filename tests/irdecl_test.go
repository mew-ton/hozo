package tests

import (
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// declPointer は、IR の宣言を、ポインタの型で取り出す書き方: 型の断言 d.(*ir.Op) と、型の分岐の case *ir.Op。
var declPointer = regexp.MustCompile(`\.\(\*ir\.(Model|Scalar|Union|State|Exception|Effect|Read|Classify|Decorator|Op)\)|case \*ir\.(Model|Scalar|Union|State|Exception|Effect|Read|Classify|Decorator|Op)\b`)

// TestNoDeclPointerAssertions は、IR の宣言（union ir.Decl のアーム）を、ポインタの型で取り出す書き方が、ないこと。Program の宣言は、
// 値（決定 LANG_ADR105）で、ポインタも ir.Decl を満たすので、d.(*ir.Op) は、コンパイルは通るが、決して当たらない。取り出すのは、
// ir.As[ir.Op](d) か、d.(ir.Op)（plugins/language/docs/packages.md「`plugins/language/go/ir`（外へ出す）」）。
//
// main/internal/sema は、除く: 解析の途中の宣言（building）を、ポインタで持ち、Program に入れるときに値にする（main/internal/sema/table.go の
// frozen）。そこでの断言は、ir.Decl ではなく、building からのもの。
func TestNoDeclPointerAssertions(t *testing.T) {
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	checked := 0
	err = filepath.WalkDir(repo, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, _ := filepath.Rel(repo, path)
		rel = filepath.ToSlash(rel)
		if d.IsDir() {
			switch {
			case d.Name() == "node_modules", d.Name() == ".git", rel == "main/internal/sema":
				return filepath.SkipDir
			}
			return nil
		}
		if filepath.Ext(path) != ".go" || rel == "tests/irdecl_test.go" {
			return nil
		}
		src, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		checked++
		for i, line := range strings.Split(string(src), "\n") {
			if declPointer.MatchString(line) {
				t.Errorf("%s:%d: 宣言を、ポインタの型で取り出している（決して当たらない）。ir.As か、値の型で取り出す: %s", rel, i+1, strings.TrimSpace(line))
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	if checked < 100 {
		t.Errorf("見た Go のファイルが %d 個しかない", checked)
	}
}
