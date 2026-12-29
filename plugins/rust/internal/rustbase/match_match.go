package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// match は match 分岐の行を生成する（全アーム非復帰時は文として出力。対象状態は呼び出し側で既読前提）。
func (w *wiringBody) match(m *ir.Match, valued bool, to ir.Type, head, tail string) (lines []string, never bool) {
	e := w.e
	if s, caught := m.Subject.(ir.CaughtSubject); caught {
		return w.caughtMatch(m, s.Name, valued, to, head, tail)
	}
	var c *ir.Classify
	if !m.Builtin() {
		found, ok := ir.As[ir.Classify](e.lookup(m.Classify))
		if !ok {
			w.internal("match の分類 %s の宣言がない", m.Classify)
			return nil, false
		}
		c = found
	}
	predicate := c != nil && c.DecidedBy == ir.DecidedPredicate
	atom, hasSubject := e.matchSubject(m)
	_, owned := m.Subject.(ir.ClassifyOwnedSubject)
	if !hasSubject && !(predicate && owned) {
		w.internal("match（分類 %s）の対象がない", m.Classify)
		return nil, false
	}
	if x, isCaught := atom.(ir.CaughtAtom); isCaught {
		// 受けた例外の値（e.code）を対象にした match は前段（WIRE_REQ16 / MATCH_REQ7）で拒否済み
		w.internal("match（分類 %s）の対象が、受けた例外 %s の値", m.Classify, x.Name)
		return nil, false
	}
	if owned {
		lines = append(lines, "// match (by "+m.Classify+")")
	} else {
		lines = append(lines, "// match ("+subjectText(atom)+" by "+m.Classify+")")
	}

	w.where = "match の対象"
	var key *narrowing // 絞り込みが掛かる相手（名前でもパスでもない対象は、なし）
	var outside value  // 仕様に書いた対象の、アームの外での式と型
	var subject value  // Rust の match の対象
	var want ir.Type   // 分類の対象の型（標準の分類と、状態の分類は、なし）
	if c != nil {
		want = c.SubjectType()
	}
	switch a := atom.(type) {
	case ir.NameAtom:
		key = &narrowing{name: a.Path[0], path: a.Path[1:]}
	case ir.StateAtom:
		key = &narrowing{state: a.State, path: a.Path}
	}
	switch {
	case !hasSubject:
	case key != nil:
		mark := w.nextTemp
		outside = w.atom(atom, nil)
		if outside.typ == nil {
			return nil, false
		}
		if outside.through {
			// optional 経由パスは式中の番号より前の番号で先に一時変数へ受ける
			w.nextTemp = mark
			name, _ := w.temp()
			again := w.atom(atom, nil)
			lines = append(lines, "let "+name+": "+w.position(again.typ, again.boxed)+" = "+again.code+";")
			outside = value{code: name, typ: again.typ, place: true, boxed: again.boxed}
		}
		subject = outside
		// 型ベース分類は Box のみの差を無視するが、述語分類は対象型への参照を取るため Box 差も変換対象とする
		differs := want != nil && w.rtype(outside.typ) != w.rtype(want)
		if predicate {
			differs = w.position(outside.typ, outside.boxed) != w.rtype(want)
		}
		if differs {
			name, _ := w.temp()
			lines = append(lines, "let "+name+": "+w.rtype(want)+" = "+w.align(outside, want, false)+";")
			subject = value{code: name, typ: want, place: true}
		}
	default:
		t := want
		if t == nil {
			switch a := atom.(type) {
			case ir.ListAtom:
				t = a.Type
			case ir.CoalesceAtom:
				t = a.Type
			}
		}
		if t == nil {
			w.internal("match（分類 %s）の、名前でもパスでもない対象の型が、決まらない", m.Classify)
			return nil, false
		}
		name, _ := w.temp()
		lines = append(lines, "let "+name+": "+w.rtype(t)+" = "+w.value(atom, t, false, nil)+";")
		subject = value{code: name, typ: t, place: true}
	}
	var subjectHead string
	var pats []pattern
	if predicate {
		var ok bool
		if subjectHead, ok = w.classifyCall(c, subject, hasSubject); !ok {
			return nil, false
		}
		enum := e.typePath(c.Name, w.o.Name)
		for _, cs := range c.Cases {
			pats = append(pats, pattern{text: fixed(enum + "::" + rustlang.TypeForm(cs.Name)), caseName: cs.Name})
		}
	} else {
		var ok bool
		if subjectHead, pats, ok = w.patterns(m, c, subject); !ok {
			return nil, false
		}
	}

	type planned struct {
		arm  *ir.MatchArm
		pats []pattern
	}
	var arms []planned
	var unmatched []pattern
	for i := range m.Arms {
		arms = append(arms, planned{arm: &m.Arms[i]})
	}
	first := map[*ir.MatchArm]int{}
	for i, p := range pats {
		placed := false
		for j := range arms {
			for _, name := range arms[j].arm.Cases {
				if p.caseName != "" && name == p.caseName {
					if len(arms[j].pats) == 0 {
						first[arms[j].arm] = i
					}
					arms[j].pats = append(arms[j].pats, p)
					placed = true
				}
			}
		}
		if p.caseName == "" {
			unmatched = append(unmatched, p)
		} else if !placed {
			w.internal("match（分類 %s）のケース %s を受けるアームがない", m.Classify, p.caseName)
			return nil, false
		}
	}
	for _, a := range arms {
		if len(a.pats) == 0 {
			w.internal("match（分類 %s）のアーム %s が受けるパターンがない", m.Classify, strings.Join(a.arm.Cases, ", "))
			return nil, false
		}
	}
	sort.SliceStable(arms, func(i, j int) bool { return first[arms[i].arm] < first[arms[j].arm] })

	never = true
	for _, a := range arms {
		never = never && e.armNever(a.arm)
	}
	if never {
		valued, head, tail = false, "", ""
	}

	pinned := w.pinned
	if key != nil && key.state != "" {
		w.pinned = map[string]string{}
		for state, name := range pinned {
			w.pinned[state] = name
		}
		if name, read := w.states[key.state]; read {
			w.pinned[key.state] = name
		}
	}
	body := []string{head + "match " + subjectHead + " {"}
	for _, a := range arms {
		id := w.nextID
		w.nextID++
		comment := "// " + strings.Join(a.arm.Cases, ", ")
		var texts []string
		bind := "_"
		kept := len(w.narrowings)
		armPinned := w.pinned
		var prefix []string
		if predicate {
			var ok bool
			if texts, prefix, ok = w.predicateArm(m, a.arm, key, atom, outside, hasSubject); !ok {
				return nil, false
			}
		}
		for _, n := range a.arm.Narrowed {
			if predicate || key == nil || (n.State != nil && *n.State != key.state) {
				continue
			}
			if typeDisplay(n.Type) != typeDisplay(outside.typ) {
				texts = append(texts, subjectText(atom)+" は "+typeDisplay(n.Type))
			}
			if w.rtype(n.Type) == w.rtype(outside.typ) {
				continue // アームの中の対象の型が、外と、Rust で同じ型（Box の有無は、見ない）: 置き換えない
			}
			nw := *key
			if lt, isLiteral := stripCase(n.Type).(ir.LiteralType); isLiteral {
				nw.v, nw.id = value{code: literal(lt.Literal, false), typ: literalType(lt.Literal)}, -1
				w.narrowings = append(w.narrowings, nw)
				continue
			}
			for _, p := range a.pats {
				if p.payload == nil || w.rtype(p.payload) != w.rtype(n.Type) || p.boxref != a.pats[0].boxref {
					w.internal("match（分類 %s）のアーム %s の対象の型 %s を、パターンが束ねない", m.Classify, strings.Join(a.arm.Cases, ", "), typeDisplay(n.Type))
					return nil, false
				}
			}
			// アーム本体が参照する場合のみパターンで変数を束縛する
			if w.known == nil || w.known[id] > 0 {
				bind, _ = w.temp()
			}
			nw.v, nw.id = value{code: bind, typ: n.Type, place: true, boxref: a.pats[0].boxref}, id
			w.narrowings = append(w.narrowings, nw)
		}
		if len(texts) > 0 {
			comment += ": " + strings.Join(texts, "、")
		}
		texts = texts[:0]
		for _, p := range a.pats {
			texts = append(texts, p.text(bind))
		}
		expr, block, isBlock := w.armBody(a.arm, valued, to, prefix)
		w.narrowings = w.narrowings[:kept]
		w.pinned = armPinned
		body = append(body, "    "+comment)
		switch {
		case !isBlock:
			body = append(body, indent([]string{strings.Join(texts, " | ") + " => " + expr + ","}, "    ")...)
		case len(block) == 0:
			body = append(body, "    "+strings.Join(texts, " | ")+" => {}")
		default:
			body = append(body, "    "+strings.Join(texts, " | ")+" => {")
			body = append(body, indent(block, "        ")...)
			body = append(body, "    }")
		}
	}
	w.pinned = pinned
	if len(unmatched) > 0 {
		var texts []string
		for _, p := range unmatched {
			texts = append(texts, p.text("_"))
		}
		body = append(body, "    "+strings.Join(texts, " | ")+" => return Err(hozo_runtime::ClassificationError { classify: "+rustlang.RustString(m.Classify)+", hits: Vec::new() }.into()),")
	}
	body = append(body, "}"+tail)
	return append(lines, body...), never
}
