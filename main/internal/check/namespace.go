package check

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkNamespaces は計算結果が必要な DOC_REQ1（@throws）を検査する。
func checkNamespaces(c *computer, r *reporter) {
	for _, o := range c.ix.ops {
		checkDoc1Throws(c, o, r)
	}
}

// checkDoc1Throws は DOC_REQ1（@throws の例外が Signature.exceptions にも outer throws にもない）。
func checkDoc1Throws(c *computer, o *ir.Op, r *reporter) {
	if o.Description == nil {
		return
	}
	_, _, external := c.decoratorSets(o)
	for _, t := range o.Description.Throws {
		if !contains(o.Signature.Exceptions, t.Exception) && !contains(external, t.Exception) {
			r.errorAt("DOC_REQ1", o.Span, sprintf("%s の @throws %s は、%s が投げうる例外にない", o.Name, t.Exception, o.Name))
		}
	}
}
