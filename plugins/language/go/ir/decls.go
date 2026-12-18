package ir

// このファイルは、宣言（状態、効果、分類、デコレータ、op）の、決まった名前と、読む補助。

// 標準の分類のケース名（main/spec/check.hozo「標準の分類」）。基底の状態の組み込みの分類は、これを状態に当てたもの。
// 名前は、形ごとに違う: list は Empty / HasItems、nullable は None / Some。
const (
	CaseEmpty    = "Empty"
	CaseHasItems = "HasItems"
	CaseNone     = "None"
	CaseSome     = "Some"
)

// 標準の分類の名前（main/spec/check.hozo「標準の分類」）。Match.Classify に、FQN の代わりに置く。
const (
	ClassifyList     = "list"
	ClassifyNullable = "nullable"
)

// IsStandardClassify は name が標準の分類の名前（"list" か "nullable"）か。
func IsStandardClassify(name string) bool { return name == ClassifyList || name == ClassifyNullable }

// StandardCases は、標準の分類 name（"list" か "nullable"）のケース名の列: 値や要素がない側、ある側の順
// （list は Empty、HasItems。nullable は None、Some）。標準の分類の名前でなければ nil。毎回新しい列を返す。
func StandardCases(name string) []string {
	switch name {
	case ClassifyList:
		return []string{CaseEmpty, CaseHasItems}
	case ClassifyNullable:
		return []string{CaseNone, CaseSome}
	}
	return nil
}

// ShapeOf は状態の型から形と要素を決める（main/spec/check.hozo「状態の形」の表）: 最も外側が array なら list、
// optional なら nullable、それ以外は single。list と nullable の要素は of、single は型そのもの。
func ShapeOf(t Type) (StateShape, Type) {
	switch x := t.(type) {
	case ArrayType:
		return StateList, x.Of
	case OptionalType:
		return StateNullable, x.Of
	}
	return StateSingle, t
}

// HasBuiltinClassify は、この形の状態が組み込みの分類を持つか（list と nullable）。
// single は常に一列なので持たない（main/spec/check.hozo「状態の形」）。
func HasBuiltinClassify(s StateShape) bool { return s == StateList || s == StateNullable }

// BuiltinCases は、この形の状態の、組み込みの分類のケース名の列（[StandardCases] と同じ順）。組み込みの分類を
// 持たない形（single）なら nil。
func BuiltinCases(s StateShape) []string { return StandardCases(Text(s)) }

// AnyCase は `any`（どのケースでも）を表す CaseSet。
func AnyCase() CaseSet { return AnyCases{} }

// Cases はケース名の列の CaseSet。
func Cases(names ...string) CaseSet { return ListedCases{Cases: names} }

// CaseNames は、ケースの集まり s の、ケース名の列と、どのケースでも（any）か。any なら、列は nil。
func CaseNames(s CaseSet) (names []string, any bool) {
	switch x := s.(type) {
	case AnyCases:
		return nil, true
	case ListedCases:
		return x.Cases, false
	}
	return nil, false
}

// IsSubjectless は、対象のない分類（`classify C of never`）か。
func (c *Classify) IsSubjectless() bool { return c.DecidedBy == DecidedNone }

// IsExceptionClass は、例外の分類（`classify C of any exception`）か。
func (c *Classify) IsExceptionClass() bool {
	_, ok := c.Subject.(ExceptionSubject)
	return ok
}

// CaseOfException は、例外の分類 c で、例外 x（FQN）が当たるケースの名前: x を並べたケース。なければ、残りのケース
// （`any exception as else`）。それもなければ ok が false。
func (c *Classify) CaseOfException(x string) (name string, ok bool) {
	rest := ""
	for _, cs := range c.Cases {
		for _, e := range cs.Exceptions {
			if e == x {
				return cs.Name, true
			}
		}
		if cs.Rest != nil && *cs.Rest {
			rest = cs.Name
		}
	}
	return rest, rest != ""
}

// SubjectType は値の分類と op の分類の対象の型（op の分類ならその op の returns）。
// 状態の分類か、対象が決まっていなければ nil。
func (c *Classify) SubjectType() Type {
	switch s := c.Subject.(type) {
	case TypeSubject:
		return s.Type
	case OpSubject:
		return s.Type
	}
	return nil
}

// SubjectOp は op の分類の対象の op の FQN。op の分類でなければ ok が false。
func (c *Classify) SubjectOp() (op string, ok bool) {
	s, ok := c.Subject.(OpSubject)
	return s.Op, ok
}

// Case はケースを名前で引く。なければ nil。
func (c *Classify) Case(name string) *ClassifyCase {
	for i := range c.Cases {
		if c.Cases[i].Name == name {
			return &c.Cases[i]
		}
	}
	return nil
}

// ElseCase は残りのケース（`対象 as else`。main/spec/check.hozo「残りのケース」）。なければ nil。
func (c *Classify) ElseCase() *ClassifyCase {
	for i := range c.Cases {
		if c.Cases[i].IsElse() {
			return &c.Cases[i]
		}
	}
	return nil
}

// SubjectStates は状態の分類の対象の基底の状態の FQN。値の分類か op の分類なら ok が false。
func (c *Classify) SubjectStates() (states []string, ok bool) {
	s, ok := c.Subject.(StatesSubject)
	return s.States, ok
}

// IsElse は、残りのケース（`対象 as else`。main/spec/check.hozo「残りのケース」）か。
func (c ClassifyCase) IsElse() bool {
	for _, as := range c.As {
		if as.By == NarrowElse {
			return true
		}
	}
	return false
}

// Matches は、分類 c のケースが、この絞りに合うか（main/spec/types.hozo「デコレータの引数」）。分類の名前なら、その分類。
// 対象の型なら、値の分類で、対象の型が、その型と等しいもの。絞りがなければ、どの分類でも。
func (k CaseKind) Matches(c *Classify) bool {
	if c == nil {
		return false
	}
	if k.Classify != nil {
		return *k.Classify == c.Name
	}
	if k.Subject != nil {
		s, ok := c.Subject.(TypeSubject)
		return ok && TypeEqual(s.Type, k.Subject)
	}
	return true
}

// DirectReads は葉の op が直に読むもの: Reads の後ろに Carried.Reads を並べ、重複を最初の出現に寄せたもの
// （main/spec/check.hozo「デコレータが運ぶ reads と effects」）。配線の op が読むものは、本体が行き着くものを含む
// Signature.Reads にあり、これでは求まらない。直に読む状態は [Program.ReadStates] で求める。
func (o *Op) DirectReads() []ReadRef { return mergeUnique(o.Reads, o.Carried.Reads) }

// DirectEffects は葉の op が直に持つ効果: Effects の後ろに Carried.Effects を並べ、重複を最初の出現に寄せたもの
// （同上）。配線の op の効果は Signature.Effects にある。デコレータの halts の効果は含まない。
func (o *Op) DirectEffects() []EffectRef { return mergeUnique(o.Effects, o.Carried.Effects) }

// mergeUnique は二つの列を順に並べ、重複を最初の出現に寄せる。
func mergeUnique[T comparable](a, b []T) []T {
	var out []T
	seen := map[T]bool{}
	for _, list := range [][]T{a, b} {
		for _, s := range list {
			if !seen[s] {
				seen[s] = true
				out = append(out, s)
			}
		}
	}
	return out
}
