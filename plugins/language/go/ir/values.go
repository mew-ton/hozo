package ir

// このファイルは、決まった値の集まり（plugins/language/spec/ir.hozo の、リテラルの型をアームに持つ union）の、値の名前と、文字列。
// 型と、JSON での値の持ち主は、仕様（生成した types.go）。ここは、使う側が、値を名前で書くための変数（ir.CoreString など）と、
// 値の文字列（String。JSON での値と同じ: values_test.go が確かめる）だけを持つ。仕様に値を足したら、ここにも足す。

// CoreName の値。
var (
	CoreString   CoreName = CoreNameString{}
	CoreBoolean  CoreName = CoreNameBoolean{}
	CoreInt      CoreName = CoreNameInt{}
	CoreFloat    CoreName = CoreNameFloat{}
	CoreDatetime CoreName = CoreNameDatetime{}
	CoreDate     CoreName = CoreNameDate{}
	CoreTime     CoreName = CoreNameTime{}
	CoreDuration CoreName = CoreNameDuration{}
	// CoreUnknown は、形を、仕様が知らない値（main/spec/types.hozo「型の種類」の「unknown」）。
	CoreUnknown CoreName = CoreNameUnknown{}
)

// String は "string"。
func (CoreNameString) String() string { return "string" }

// String は "boolean"。
func (CoreNameBoolean) String() string { return "boolean" }

// String は "int"。
func (CoreNameInt) String() string { return "int" }

// String は "float"。
func (CoreNameFloat) String() string { return "float" }

// String は "datetime"。
func (CoreNameDatetime) String() string { return "datetime" }

// String は "date"。
func (CoreNameDate) String() string { return "date" }

// String は "time"。
func (CoreNameTime) String() string { return "time" }

// String は "duration"。
func (CoreNameDuration) String() string { return "duration" }

// String は "unknown"。
func (CoreNameUnknown) String() string { return "unknown" }

// UnionVariant の値。
var (
	UnionArms UnionVariant = UnionVariantArms{}
	UnionSet  UnionVariant = UnionVariantSet{}
)

// String は "arms"。
func (UnionVariantArms) String() string { return "arms" }

// String は "set"。
func (UnionVariantSet) String() string { return "set" }

// StateShape の値。
var (
	StateList     StateShape = StateShapeList{}
	StateNullable StateShape = StateShapeNullable{}
	StateSingle   StateShape = StateShapeSingle{}
)

// String は "list"。
func (StateShapeList) String() string { return "list" }

// String は "nullable"。
func (StateShapeNullable) String() string { return "nullable" }

// String は "single"。
func (StateShapeSingle) String() string { return "single" }

// Operation の値。
var (
	OpPost   Operation = OperationPost{}
	OpPut    Operation = OperationPut{}
	OpDelete Operation = OperationDelete{}
)

// String は "post"。
func (OperationPost) String() string { return "post" }

// String は "put"。
func (OperationPut) String() string { return "put" }

// String は "delete"。
func (OperationDelete) String() string { return "delete" }

// DecidedBy の値。
var (
	DecidedType      DecidedBy = DecidedByType{}
	DecidedPredicate DecidedBy = DecidedByPredicate{}
	// DecidedNone は、対象のない分類（`classify C of never`）: 判定するものがなく、述語も持たない（main/spec/check.hozo「分類」の「対象のない分類」）。
	DecidedNone DecidedBy = DecidedByNone{}
)

// String は "type"。
func (DecidedByType) String() string { return "type" }

// String は "predicate"。
func (DecidedByPredicate) String() string { return "predicate" }

// String は "none"。
func (DecidedByNone) String() string { return "none" }

// NarrowBy の値。
var (
	NarrowPresence  NarrowBy = NarrowByPresence{}
	NarrowVariant   NarrowBy = NarrowByVariant{}
	NarrowLiteral   NarrowBy = NarrowByLiteral{}
	NarrowPredicate NarrowBy = NarrowByPredicate{}
	NarrowElse      NarrowBy = NarrowByElse{}
	NarrowNone      NarrowBy = NarrowByNone{}
)

// String は "presence"。
func (NarrowByPresence) String() string { return "presence" }

// String は "variant"。
func (NarrowByVariant) String() string { return "variant" }

// String は "literal"。
func (NarrowByLiteral) String() string { return "literal" }

// String は "predicate"。
func (NarrowByPredicate) String() string { return "predicate" }

// String は "else"。
func (NarrowByElse) String() string { return "else" }

// String は "none"。
func (NarrowByNone) String() string { return "none" }

// DecoratorTarget の値。
var (
	TargetOp        DecoratorTarget = DecoratorTargetOp{}
	TargetField     DecoratorTarget = DecoratorTargetField{}
	TargetState     DecoratorTarget = DecoratorTargetState{}
	TargetException DecoratorTarget = DecoratorTargetException{}
	TargetScalar    DecoratorTarget = DecoratorTargetScalar{}
	TargetModel     DecoratorTarget = DecoratorTargetModel{}
	// TargetUnion は、 union の宣言。
	TargetUnion  DecoratorTarget = DecoratorTargetUnion{}
	TargetEffect DecoratorTarget = DecoratorTargetEffect{}
	TargetRead   DecoratorTarget = DecoratorTargetRead{}
	// TargetParam は、 op、exception、effect、read の引数（OpParam.decorators。決定 LANG_ADR281）。
	TargetParam DecoratorTarget = DecoratorTargetParam{}
	// TargetClassify は、 classify の宣言（分類そのもの。ケースは TargetCase）。
	TargetClassify DecoratorTarget = DecoratorTargetClassify{}
	// TargetDecorator は、 decorator の宣言。
	TargetDecorator DecoratorTarget = DecoratorTargetDecorator{}
	// TargetCase は、分類のケース（`case`、`case of never`、`case of Actor`）。絞りは Decorator.CaseTargets。
	TargetCase DecoratorTarget = DecoratorTargetCase{}
)

// String は "op"。
func (DecoratorTargetOp) String() string { return "op" }

// String は "field"。
func (DecoratorTargetField) String() string { return "field" }

// String は "state"。
func (DecoratorTargetState) String() string { return "state" }

// String は "exception"。
func (DecoratorTargetException) String() string { return "exception" }

// String は "scalar"。
func (DecoratorTargetScalar) String() string { return "scalar" }

// String は "model"。
func (DecoratorTargetModel) String() string { return "model" }

// String は "union"。
func (DecoratorTargetUnion) String() string { return "union" }

// String は "effect"。
func (DecoratorTargetEffect) String() string { return "effect" }

// String は "read"。
func (DecoratorTargetRead) String() string { return "read" }

// String は "param"。
func (DecoratorTargetParam) String() string { return "param" }

// String は "classify"。
func (DecoratorTargetClassify) String() string { return "classify" }

// String は "decorator"。
func (DecoratorTargetDecorator) String() string { return "decorator" }

// String は "case"。
func (DecoratorTargetCase) String() string { return "case" }

// AnyOf の値。
var (
	AnyException AnyOf = AnyOfException{}
	AnyEffect    AnyOf = AnyOfEffect{}
	AnyState     AnyOf = AnyOfState{}
	AnyOp        AnyOf = AnyOfOp{}
	AnyModel     AnyOf = AnyOfModel{}
	AnyVariant   AnyOf = AnyOfVariant{}
	// AnyClassifyCase は、分類のケース（`any case`、`any case of never`、`any case of Actor`）。絞りは AnyParam.Case。
	AnyClassifyCase AnyOf = AnyOfCase{}
)

// String は "exception"。
func (AnyOfException) String() string { return "exception" }

// String は "effect"。
func (AnyOfEffect) String() string { return "effect" }

// String は "state"。
func (AnyOfState) String() string { return "state" }

// String は "op"。
func (AnyOfOp) String() string { return "op" }

// String は "model"。
func (AnyOfModel) String() string { return "model" }

// String は "variant"。
func (AnyOfVariant) String() string { return "variant" }

// String は "case"。
func (AnyOfCase) String() string { return "case" }

// RelationKind の値。
var (
	Prevents RelationKind = RelationKindPrevents{}
	Keeps    RelationKind = RelationKindKeeps{}
)

// String は "prevents"。
func (RelationKindPrevents) String() string { return "prevents" }

// String は "keeps"。
func (RelationKindKeeps) String() string { return "keeps" }

// CatchMode の値。
var (
	Recovers CatchMode = CatchModeRecovers{}
	Halts    CatchMode = CatchModeHalts{}
	Ignores  CatchMode = CatchModeIgnores{}
)

// String は "recovers"。
func (CatchModeRecovers) String() string { return "recovers" }

// String は "halts"。
func (CatchModeHalts) String() string { return "halts" }

// String は "ignores"。
func (CatchModeIgnores) String() string { return "ignores" }

// EffectState の値。
var (
	Prevented EffectState = EffectStatePrevented{}
	Kept      EffectState = EffectStateKept{}
	Unknown   EffectState = EffectStateUnknown{}
)

// String は "prevented"。
func (EffectStatePrevented) String() string { return "prevented" }

// String は "kept"。
func (EffectStateKept) String() string { return "kept" }

// String は "unknown"。
func (EffectStateUnknown) String() string { return "unknown" }

// EntrySourceKind の値。
var (
	// SourceLeaf は、流れの中の、葉の op。
	SourceLeaf EntrySourceKind = EntrySourceKindLeaf{}
	// SourceEffect は、流れの端の、効果。
	SourceEffect EntrySourceKind = EntrySourceKindEffect{}
	// SourceExternal は、流れの端の op（通さない名前空間の op）が、自分で投げる例外。
	SourceExternal EntrySourceKind = EntrySourceKindExternal{}
	// SourceBoundary は、呼ぶ先の op の境界（その op に付いたデコレータの outer throws）。
	SourceBoundary EntrySourceKind = EntrySourceKindBoundary{}
	// SourceDecorator は、本体のないデコレータの適用（そのデコレータの throws）。
	SourceDecorator EntrySourceKind = EntrySourceKindDecorator{}
	// SourceArm は、配線の match の、throw のアームと、catch の中の throw。
	SourceArm EntrySourceKind = EntrySourceKindArm{}
	// SourceNever は、never を返す op。
	SourceNever EntrySourceKind = EntrySourceKindNever{}
	// SourceUnknown は、辿っても、出どころが見つからなかった例外。
	SourceUnknown EntrySourceKind = EntrySourceKindUnknown{}
)

// String は "leaf"。
func (EntrySourceKindLeaf) String() string { return "leaf" }

// String は "effect"。
func (EntrySourceKindEffect) String() string { return "effect" }

// String は "external"。
func (EntrySourceKindExternal) String() string { return "external" }

// String は "boundary"。
func (EntrySourceKindBoundary) String() string { return "boundary" }

// String は "decorator"。
func (EntrySourceKindDecorator) String() string { return "decorator" }

// String は "arm"。
func (EntrySourceKindArm) String() string { return "arm" }

// String は "never"。
func (EntrySourceKindNever) String() string { return "never" }

// String は "unknown"。
func (EntrySourceKindUnknown) String() string { return "unknown" }

// EntryStepVerb の値。
var (
	// StepThrows は、例外 Exception を、投げさせる。
	StepThrows EntryStepVerb = EntryStepVerbThrows{}
	// StepNone は、「ない」（か、空の並び）を、返させる。
	StepNone EntryStepVerb = EntryStepVerbNone{}
	// StepIs は、分類 Target.Name の判定に、ケース Case だと、言わせる。
	StepIs EntryStepVerb = EntryStepVerbIs{}
)

// String は "throws"。
func (EntryStepVerbThrows) String() string { return "throws" }

// String は "none"。
func (EntryStepVerbNone) String() string { return "none" }

// String は "is"。
func (EntryStepVerbIs) String() string { return "is" }

// EntryTargetKind の値。
var (
	// StepLeaf は、葉の op
	StepLeaf EntryTargetKind = EntryTargetKindLeaf{}
	// StepEffect は、効果
	StepEffect EntryTargetKind = EntryTargetKindEffect{}
	// StepRead は、read
	StepRead EntryTargetKind = EntryTargetKindRead{}
	// StepState は、状態の値
	StepState EntryTargetKind = EntryTargetKindState{}
	// StepOp は、流れの端の op（通さない名前空間の op）
	StepOp EntryTargetKind = EntryTargetKindOp{}
	// StepDecorator は、本体のないデコレータの適用（Name は、付いた op。Decorator は、デコレータ）
	StepDecorator EntryTargetKind = EntryTargetKindDecorator{}
	// StepClassify は、分類の判定
	StepClassify EntryTargetKind = EntryTargetKindClassify{}
)

// String は "leaf"。
func (EntryTargetKindLeaf) String() string { return "leaf" }

// String は "effect"。
func (EntryTargetKindEffect) String() string { return "effect" }

// String は "read"。
func (EntryTargetKindRead) String() string { return "read" }

// String は "state"。
func (EntryTargetKindState) String() string { return "state" }

// String は "op"。
func (EntryTargetKindOp) String() string { return "op" }

// String は "decorator"。
func (EntryTargetKindDecorator) String() string { return "decorator" }

// String は "classify"。
func (EntryTargetKindClassify) String() string { return "classify" }

// values は、このファイルの、すべての値（values_test.go が、仕様のアームと、漏れなく合うことを確かめる）。
var values = []any{CoreString, CoreBoolean, CoreInt, CoreFloat, CoreDatetime, CoreDate, CoreTime, CoreDuration, CoreUnknown, UnionArms, UnionSet, StateList, StateNullable, StateSingle, OpPost, OpPut, OpDelete, DecidedType, DecidedPredicate, DecidedNone, NarrowPresence, NarrowVariant, NarrowLiteral, NarrowPredicate, NarrowElse, NarrowNone, TargetOp, TargetField, TargetState, TargetException, TargetScalar, TargetModel, TargetUnion, TargetEffect, TargetRead, TargetParam, TargetClassify, TargetDecorator, TargetCase, AnyException, AnyEffect, AnyState, AnyOp, AnyModel, AnyVariant, AnyClassifyCase, Prevents, Keeps, Recovers, Halts, Ignores, Prevented, Kept, Unknown, SourceLeaf, SourceEffect, SourceExternal, SourceBoundary, SourceDecorator, SourceArm, SourceNever, SourceUnknown, StepThrows, StepNone, StepIs, StepLeaf, StepEffect, StepRead, StepState, StepOp, StepDecorator, StepClassify}
