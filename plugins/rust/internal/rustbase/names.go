package rustbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

func bodyMethod(o *ir.Op) string { return rustlang.BodyMethod(o.Name) }
