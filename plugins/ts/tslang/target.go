package tslang

import (
	"fmt"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Target は、出力が動く環境（TS_REQ8）。
type Target string

const (
	// Both は、どのアドオンも target を書かない単位の対象: Node.js とブラウザの、どちらにもある機能だけを使う。
	Both    Target = ""
	Node    Target = "node"
	Browser Target = "browser"
)

// OptionTarget は、対象を宣言する、language_options の鍵。
const OptionTarget = "target"

// Declared は、単位のトランスパイラ一つが宣言した target。
type Declared struct {
	Transpiler string
	Target     Target
}

// TargetOf は、単位 cfg の対象と、target を宣言したトランスパイラ（名前の順）を返す。違う target が二つ以上あれば、対象は Both で、
// 宣言の並びに、その全部が入る（TS_REQ9）。鍵か値が誤ったマニフェストは、error（TS_REQ8: 異常終了）。
func TargetOf(cfg ir.NamespaceConfig) (Target, []Declared, error) {
	names := make([]string, 0, len(cfg.LanguageOptions))
	for t := range cfg.LanguageOptions {
		names = append(names, t)
	}
	sort.Strings(names)
	var declared []Declared
	for _, t := range names {
		for key, v := range cfg.LanguageOptions[t] {
			if key == OptionAsync {
				continue
			}
			if key != OptionTarget {
				return Both, nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options に、ベース ts の知らない鍵 %s がある（読むのは target と async だけ）", t, key)
			}
			s, _ := v.(string)
			if Target(s) != Node && Target(s) != Browser {
				return Both, nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options の target が、\"node\" でも \"browser\" でもない: %#v", t, v)
			}
			declared = append(declared, Declared{Transpiler: t, Target: Target(s)})
		}
	}
	if len(declared) == 0 {
		return Both, nil, nil
	}
	for _, d := range declared[1:] {
		if d.Target != declared[0].Target {
			return Both, declared, nil
		}
	}
	return declared[0].Target, declared, nil
}

// Uses は、対象 user の単位が、対象 home の単位の型を使えるか（TS_REQ8）。
func Uses(user, home Target) bool { return home == Both || home == user }

// Describe は、メッセージでの対象の呼び名。
func (t Target) Describe() string {
	switch t {
	case Node:
		return "node"
	case Browser:
		return "browser"
	}
	return "両方"
}
