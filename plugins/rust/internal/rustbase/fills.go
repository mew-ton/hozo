package rustbase

import (
	"fmt"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// fillValidate は、マニフェストの language_options の fills に書く、確かめる口の名前（Requirement.RUST_REQ4 の「確かめる口」）。
const fillValidate = "validate"

// validateFillers は、単位の、確かめる口を埋める相乗りのモジュールの名前（単位の transpilers の順。Requirement.RUST_REQ4 の
// 「確かめる口」）。View.config.languageOptions の表が、鍵 fills（文字列の配列で、要素は "validate" だけ）のほかを持てば、マニフェストの
// 誤りで、誤りを返す（診断にせず、異常終了する: plugins/language/spec/plugin-protocol.hozo「起動」の Crashed）。基底 self の表も、同じく確かめる。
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

// validateImpl は、型 name の、トレイト hozo_runtime::Validate の impl（Requirement.RUST_REQ4 の「確かめる口」の表）。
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
