package leanbase

import (
	"fmt"
	"strings"
)

// checkProved は、Check.lean が、印の定理ごとに呼ぶコマンド。
const checkProved = "open Lean Elab Command in\n" +
	"/-- 定理があり、`sorry` を使っていない -/\n" +
	"def checkProved (n : Name) : CommandElabM Unit := do\n" +
	"  unless (← getEnv).contains n do\n" +
	"    throwError \"{n}: 定理がない\"\n" +
	"  if (← liftCoreM (collectAxioms n)).contains ``sorryAx then\n" +
	"    throwError \"{n}: 証明が終わっていない\"\n"

// check は、Check.lean の中身（LEAN_REQ1）。
func check(imports []string, proofs []proof) string {
	var b strings.Builder
	b.WriteString("import Lean\n")
	for _, m := range imports {
		fmt.Fprintf(&b, "import %s\n", m)
	}
	b.WriteString("\n" + checkProved)
	for _, p := range proofs {
		fmt.Fprintf(&b, "\n-- %s\n", p.at)
		for _, t := range p.theorems {
			if p.classify != nil {
				fmt.Fprintf(&b, "example := (%s : %s.ExactlyOne _)\n", t, p.at)
			}
			fmt.Fprintf(&b, "run_cmd checkProved `%s\n", t)
		}
	}
	return b.String()
}
