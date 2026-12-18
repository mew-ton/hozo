package ir

// このファイルは、reads と effects の要素（union ReadRef、EffectRef）の、表示と、作る関数、読む状態と書き込む状態。

// String は read の宣言の FQN。
func (r NamedRead) String() string { return r.Read }

// String は状態の FQN。
func (r DirectRead) String() string { return r.State }

// String は effect の宣言の FQN。
func (e NamedEffect) String() string { return e.Effect }

// String は "<状態の FQN>.<操作>"。
func (e DirectEffect) String() string { return e.State + "." + Text(e.Operation) }

// NamedReads は read の宣言の FQN の列から、名前で書いた要素の列を作る。
func NamedReads(fqns ...string) []ReadRef {
	out := make([]ReadRef, len(fqns))
	for i, f := range fqns {
		out[i] = NamedRead{Read: f}
	}
	return out
}

// StateReads は基底の状態の FQN の列から、直に書いた要素の列を作る。
func StateReads(states ...string) []ReadRef {
	out := make([]ReadRef, len(states))
	for i, s := range states {
		out[i] = DirectRead{State: s}
	}
	return out
}

// NamedEffects は effect の宣言の FQN の列から、名前で書いた要素の列を作る。
func NamedEffects(fqns ...string) []EffectRef {
	out := make([]EffectRef, len(fqns))
	for i, f := range fqns {
		out[i] = NamedEffect{Effect: f}
	}
	return out
}

// ReadState は reads の要素 r が読む基底の状態の FQN: 名前で書いた要素なら read の宣言の State、直に書いた要素なら
// その State（main/spec/check.hozo「節に書く要素」）。宣言がなければ ""。
func (p *Program) ReadState(r ReadRef) string {
	switch x := r.(type) {
	case DirectRead:
		return x.State
	case NamedRead:
		if d, ok := p.Lookup(x.Read).(Read); ok {
			return Val(d.State)
		}
	}
	return ""
}

// ReadStates は要素ごとの [Program.ReadState] を同じ順に並べ、重複を最初の出現に寄せたもの（宣言のない要素は飛ばす）。
// op が直に読む状態（main/spec/check.hozo「デコレータが運ぶ reads と effects」）は p.ReadStates(o.DirectReads())。
func (p *Program) ReadStates(rs []ReadRef) []string {
	var out []string
	seen := map[string]bool{}
	for _, r := range rs {
		if s := p.ReadState(r); s != "" && !seen[s] {
			seen[s] = true
			out = append(out, s)
		}
	}
	return out
}

// EffectWrites は効果 e が書き込む基底の状態の FQN: 名前で書いた要素なら effect の宣言の Writes、直に書いた要素なら
// その State（main/spec/check.hozo「節に書く要素」）。宣言がなければ nil。
func (p *Program) EffectWrites(e EffectRef) []string {
	switch x := e.(type) {
	case DirectEffect:
		return []string{x.State}
	case NamedEffect:
		if d, ok := p.Lookup(x.Effect).(Effect); ok {
			return d.Writes
		}
	}
	return nil
}
