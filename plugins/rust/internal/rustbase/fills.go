package rustbase

import (
	"fmt"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

const fillValidate = "validate"

// validateFillers は単位の language_options.fills から validate 実装を提供する相乗りモジュール一覧を返す（不正キーは異常終了: RUST_REQ4）。
func validateFillers(conf *ir.NamespaceConfig, self string) ([]string, error) {
	names := make([]string, 0, len(conf.LanguageOptions))
	for t := range conf.LanguageOptions {
		names = append(names, t)
	}
	sort.Strings(names)
	fills := map[string]bool{}
	for _, t := range names {
		for key, v := range conf.LanguageOptions[t] {
			if key != "fills" {
				return nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options に、基底 rust の知らない鍵 %s がある（読むのは fills だけ）", t, key)
			}
			list, ok := v.([]any)
			if !ok {
				return nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options の fills が、文字列の配列でない", t)
			}
			for _, x := range list {
				if s, ok := x.(string); !ok || s != fillValidate {
					return nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options の fills に、%q でない要素 %#v がある", t, fillValidate, x)
				}
				fills[t] = true
			}
		}
	}
	var out []string
	for _, t := range conf.Transpilers {
		if t != self && fills[t] {
			out = append(out, rustlang.PiggybackModule(t))
		}
	}
	return out, nil
}

// validateImpl は型 name の `hozo_runtime::Validate` impl を生成する（RUST_REQ4）。
func validateImpl(name string, fillers []string) string {
	head := "impl hozo_runtime::Validate for " + name
	switch len(fillers) {
	case 0:
		return head + " {}\n"
	case 1:
		return head + " {\n" +
			"    fn validate(&self) -> Result<(), hozo_runtime::ValidationError> {\n" +
			"        self." + fillers[0] + "_validate()\n" +
			"    }\n}\n"
	}
	body := "        let mut violations = Vec::new();\n"
	for _, m := range fillers {
		body += "        hozo_runtime::valid::append(&mut violations, \"\", self." + m + "_validate());\n"
	}
	return head + " {\n" +
		"    fn validate(&self) -> Result<(), hozo_runtime::ValidationError> {\n" +
		body +
		"        hozo_runtime::valid::finish(violations)\n" +
		"    }\n}\n"
}
