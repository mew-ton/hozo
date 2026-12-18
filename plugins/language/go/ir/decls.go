package ir

// 標準の分類（および状態の組み込み分類）のケース名。
const (
	CaseEmpty    = "Empty"
	CaseHasItems = "HasItems"
	CaseNone     = "None"
	CaseSome     = "Some"
)

// 標準の分類の名前（Match.Classify に FQN の代わりに置く）。
const (
	ClassifyList     = "list"
	ClassifyNullable = "nullable"
)

func IsStandardClassify(name string) bool { return name == ClassifyList || name == ClassifyNullable }

// StandardCases は標準の分類 name のケース名（ない側、ある側の順）の新しいスライスを返す。
func StandardCases(name string) []string {
	switch name {
	case ClassifyList:
		return []string{CaseEmpty, CaseHasItems}
	case ClassifyNullable:
		return []string{CaseNone, CaseSome}
	}
	return nil
}

// ShapeOf は状態の型から StateShape と要素型を返す。
func ShapeOf(t Type) (StateShape, Type) {
	switch x := t.(type) {
	case ArrayType:
		return StateList, x.Of
	case OptionalType:
		return StateNullable, x.Of
	}
	return StateSingle, t
}

// HasBuiltinClassify は組み込み分類を持つ状態の形（list / nullable）か。
func HasBuiltinClassify(s StateShape) bool { return s == StateList || s == StateNullable }

func BuiltinCases(s StateShape) []string { return StandardCases(Text(s)) }

func AnyCase() CaseSet { return AnyCases{} }

func Cases(names ...string) CaseSet { return ListedCases{Cases: names} }

func CaseNames(s CaseSet) (names []string, any bool) {
	switch x := s.(type) {
	case AnyCases:
		return nil, true
	case ListedCases:
		return x.Cases, false
	}
	return nil, false
}

func (c *Classify) IsSubjectless() bool { return c.DecidedBy == DecidedNone }

func (c *Classify) IsExceptionClass() bool {
	_, ok := c.Subject.(ExceptionSubject)
	return ok
}

// CaseOfException は例外の分類 c で例外 x が当たるケース名（なければ else ケース）を返す。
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

// SubjectType は値の分類・op の分類の対象の型を返す（状態の分類や未定なら nil）。
func (c *Classify) SubjectType() Type {
	switch s := c.Subject.(type) {
	case TypeSubject:
		return s.Type
	case OpSubject:
		return s.Type
	}
	return nil
}

func (c *Classify) SubjectOp() (op string, ok bool) {
	s, ok := c.Subject.(OpSubject)
	return s.Op, ok
}

func (c *Classify) Case(name string) *ClassifyCase {
	for i := range c.Cases {
		if c.Cases[i].Name == name {
			return &c.Cases[i]
		}
	}
	return nil
}

func (c *Classify) ElseCase() *ClassifyCase {
	for i := range c.Cases {
		if c.Cases[i].IsElse() {
			return &c.Cases[i]
		}
	}
	return nil
}

func (c *Classify) SubjectStates() (states []string, ok bool) {
	s, ok := c.Subject.(StatesSubject)
	return s.States, ok
}

func (c ClassifyCase) IsElse() bool {
	for _, as := range c.As {
		if as.By == NarrowElse {
			return true
		}
	}
	return false
}

// Matches は分類 c のケースがこの絞り（CaseKind）に適合するか返す。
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

// DirectReads は Reads に Carried.Reads を続けた重複なしの列を返す（配線全体は Signature.Reads）。
func (o *Op) DirectReads() []ReadRef { return mergeUnique(o.Reads, o.Carried.Reads) }

// DirectEffects は Effects に Carried.Effects を続けた重複なしの列を返す（halts は含まない）。
func (o *Op) DirectEffects() []EffectRef { return mergeUnique(o.Effects, o.Carried.Effects) }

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
