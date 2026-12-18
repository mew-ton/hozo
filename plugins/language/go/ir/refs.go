package ir

func (r NamedRead) String() string { return r.Read }

func (r DirectRead) String() string { return r.State }

func (e NamedEffect) String() string { return e.Effect }

func (e DirectEffect) String() string { return e.State + "." + Text(e.Operation) }

func NamedReads(fqns ...string) []ReadRef {
	out := make([]ReadRef, len(fqns))
	for i, f := range fqns {
		out[i] = NamedRead{Read: f}
	}
	return out
}

func StateReads(states ...string) []ReadRef {
	out := make([]ReadRef, len(states))
	for i, s := range states {
		out[i] = DirectRead{State: s}
	}
	return out
}

func NamedEffects(fqns ...string) []EffectRef {
	out := make([]EffectRef, len(fqns))
	for i, f := range fqns {
		out[i] = NamedEffect{Effect: f}
	}
	return out
}

// ReadState は reads 要素 r が読む基底状態の FQN を返す（未解決なら ""）。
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

// ReadStates は reads 列の宛先状態 FQN を重複なしで返す。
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

// EffectWrites は効果 e が書き込む基底状態の FQN 列を返す。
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
