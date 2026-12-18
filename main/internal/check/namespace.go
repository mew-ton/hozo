package check

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkNamespaces は「名前空間」の表（main/spec/check.hozo「診断」）のうち、計算結果が要る DOC_REQ1 の @throws。
// DOC_REQ1 の @param / @see、DOC_REQ2、NAME_REQ1、NS_REQ*、UNION_REQ1 は解決と正規化の側で出る。
func checkNamespaces(c *computer, r *reporter) {
	for _, o := range c.ix.ops {
		checkDoc1Throws(c, o, r)
	}
}

// checkDoc1Throws は DOC_REQ1: op の @throws の例外が Signature.exceptions（Sig(O, ns(O))）にも、
// O に付いたデコレータの outer throws にもない（main/spec/check.hozo「名前空間」）。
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
