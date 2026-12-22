package check

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// before は、デコレータを当てる前の op の型のうち、例外と効果の部分。
type before struct {
	inferred []ir.EffectRef // 本体か calls の節から算出した効果
	own      ir.Signature   // 節に書いたものまで合わせた型（reads と pure は、まだ入らない）
}

// keepBefore は、運ぶものとデコレータを当てる前の s を、o の型として覚える。
func (c *computer) keepBefore(o *ir.Op, inferred []ir.EffectRef, s *sigState) {
	if _, ok := c.before[o]; ok {
		return
	}
	if inferred == nil {
		inferred = []ir.EffectRef{}
	}
	c.before[o] = before{inferred: inferred, own: s.signature()}
}

// fillBefore は、Op.inferred と Op.own を埋める。別のプロジェクトから読んだ op は、読んだままにする。
func (c *computer) fillBefore(o *ir.Op) {
	if o.Project != nil {
		return
	}
	kept, ok := c.before[o]
	if !ok {
		kept = before{inferred: []ir.EffectRef{}, own: newSigState().signature()}
	}
	reads := c.inferredReads(o)
	o.Inferred = ir.Inferred{Effects: kept.inferred, Reads: reads}
	own := kept.own
	own.Reads = append([]string{}, reads...)
	written := o.Reads
	if c.cyclic[o.Name] || o.Body == nil && len(o.Calls) == 0 {
		written = o.DirectReads()
	}
	for _, state := range c.ix.readStates(written) {
		if state != "" {
			own.Reads = appendUnique(own.Reads, state)
		}
	}
	own.Pure = len(own.Reads) == 0 && len(own.Effects) == 0 && c.calleesPure(o)
	o.Own = own
}

// inferredReads は、本体か calls の節から算出した、読む状態を返す（循環の op と葉は、空）。
func (c *computer) inferredReads(o *ir.Op) []string {
	out := []string{}
	if c.cyclic[o.Name] {
		return out
	}
	var found []string
	if o.Body != nil {
		found = c.stmtReads(o.Body.Statements)
	} else {
		for _, callee := range o.Calls {
			found = append(found, c.calleeReads(callee, nil)...)
		}
	}
	for _, state := range found {
		if state != "" {
			out = appendUnique(out, state)
		}
	}
	return out
}
