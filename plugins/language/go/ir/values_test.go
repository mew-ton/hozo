package ir

import (
	"os"
	"reflect"
	"regexp"
	"strconv"
	"testing"
)

// TestValuesCoverTheSpec は、values.go の値が、仕様（plugins/language/spec/ir.hozo）の、決まった値の集まりの、すべてのアームと、
// 漏れなく合うこと: 生成した types.go が登録する、リテラルの型のアームのそれぞれに、values の値が、ちょうど一つあり、その文字列
// （String）と JSON が、仕様の値と同じ。仕様に値を足して、values.go に足し忘れると、ここで落ちる。
func TestValuesCoverTheSpec(t *testing.T) {
	src, err := os.ReadFile("types.go")
	if err != nil {
		t.Fatal(err)
	}
	// リテラルの型のアームの登録: {Type: reflect.TypeFor[CoreNameString](), Value: `"string"`},
	want := map[string]string{}
	for _, m := range regexp.MustCompile("\\{Type: reflect\\.TypeFor\\[(\\w+)\\]\\(\\), Value: `\"(\\w+)\"`\\}").FindAllStringSubmatch(string(src), -1) {
		want[m[1]] = m[2]
	}
	if len(want) == 0 {
		t.Fatal("types.go に、リテラルの型のアームの登録が、見つからない（登録の書き方が変わった）")
	}
	seen := map[string]bool{}
	for _, v := range values {
		name := reflect.TypeOf(v).Name()
		text, ok := want[name]
		if !ok {
			t.Errorf("values の %s は、仕様のアームでない", name)
			continue
		}
		if seen[name] {
			t.Errorf("values に %s が、二つある", name)
		}
		seen[name] = true
		if got := Text(v); got != text {
			t.Errorf("%s の String = %q、仕様の値は %q", name, got, text)
		}
		if b, err := Marshal(v); err != nil || string(b) != strconv.Quote(text) {
			t.Errorf("%s の JSON = %s（%v）、仕様の値は %q", name, b, err, text)
		}
	}
	for name := range want {
		if !seen[name] {
			t.Errorf("仕様のアーム %s の値が、values.go にない", name)
		}
	}
}

// TestKindOfMatchesJSON は、KindOf が返す印が、JSON の印 kind と同じこと（宣言、呼び出し先、リテラルの、すべてのアーム）。
func TestKindOfMatchesJSON(t *testing.T) {
	for _, v := range []any{Model{}, Scalar{}, Union{}, State{}, Exception{}, Effect{}, Read{}, Classify{}, Decorator{}, Op{},
		OpCallee{}, ReadCallee{}, EffectCallee{}, ProceedCallee{},
		StringLiteral{}, IntLiteral{}, FloatLiteral{}, BooleanLiteral{}, DurationLiteral{}} {
		if got, want := KindOf(v), kindJSON(t, v); got != want {
			t.Errorf("KindOf(%T) = %q、JSON の kind は %q", v, got, want)
		}
	}
}

// TestParse は、文字列から、決まった値を引くこと。
func TestParse(t *testing.T) {
	if v, ok := Parse[CoreName]("datetime"); !ok || v != CoreDatetime {
		t.Errorf("Parse[CoreName](datetime) = %v, %v", v, ok)
	}
	if _, ok := Parse[CoreName]("text"); ok {
		t.Error("ない値を、引けた")
	}
	if MustParse[Operation]("put") != OpPut {
		t.Error("MustParse[Operation](put)")
	}
}
