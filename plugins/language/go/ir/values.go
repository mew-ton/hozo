package ir

// リテラル union 型の名前付き値と文字列表現（JSON 値との一致は values_test.go で検証する）。

var (
	CoreString   CoreName = CoreNameString{}
	CoreBoolean  CoreName = CoreNameBoolean{}
	CoreInt      CoreName = CoreNameInt{}
	CoreFloat    CoreName = CoreNameFloat{}
	CoreDatetime CoreName = CoreNameDatetime{}
	CoreDate     CoreName = CoreNameDate{}
	CoreTime     CoreName = CoreNameTime{}
	CoreDuration CoreName = CoreNameDuration{}
	// CoreUnknown は、形を、仕様が知らない値。
	CoreUnknown CoreName = CoreNameUnknown{}
)

func (CoreNameString) String() string { return "string" }

func (CoreNameBoolean) String() string { return "boolean" }

func (CoreNameInt) String() string { return "int" }

func (CoreNameFloat) String() string { return "float" }

func (CoreNameDatetime) String() string { return "datetime" }

func (CoreNameDate) String() string { return "date" }

func (CoreNameTime) String() string { return "time" }

func (CoreNameDuration) String() string { return "duration" }

func (CoreNameUnknown) String() string { return "unknown" }

var (
	UnionArms UnionVariant = UnionVariantArms{}
	UnionSet  UnionVariant = UnionVariantSet{}
)

func (UnionVariantArms) String() string { return "arms" }

func (UnionVariantSet) String() string { return "set" }

var (
	StateList     StateShape = StateShapeList{}
	StateNullable StateShape = StateShapeNullable{}
	StateSingle   StateShape = StateShapeSingle{}
)

func (StateShapeList) String() string { return "list" }

func (StateShapeNullable) String() string { return "nullable" }

func (StateShapeSingle) String() string { return "single" }

var (
	OpPost   Operation = OperationPost{}
	OpPut    Operation = OperationPut{}
	OpDelete Operation = OperationDelete{}
)

func (OperationPost) String() string { return "post" }

func (OperationPut) String() string { return "put" }

func (OperationDelete) String() string { return "delete" }

var (
	DecidedType      DecidedBy = DecidedByType{}
	DecidedPredicate DecidedBy = DecidedByPredicate{}
	// DecidedNone は、対象のない分類（`classify C of never`）: 判定するものがなく、述語も持たない。
	DecidedNone DecidedBy = DecidedByNone{}
)

func (DecidedByType) String() string { return "type" }

func (DecidedByPredicate) String() string { return "predicate" }

func (DecidedByNone) String() string { return "none" }

var (
	NarrowPresence  NarrowBy = NarrowByPresence{}
	NarrowVariant   NarrowBy = NarrowByVariant{}
	NarrowLiteral   NarrowBy = NarrowByLiteral{}
	NarrowPredicate NarrowBy = NarrowByPredicate{}
	NarrowElse      NarrowBy = NarrowByElse{}
	NarrowNone      NarrowBy = NarrowByNone{}
)

func (NarrowByPresence) String() string { return "presence" }

func (NarrowByVariant) String() string { return "variant" }

func (NarrowByLiteral) String() string { return "literal" }

func (NarrowByPredicate) String() string { return "predicate" }

func (NarrowByElse) String() string { return "else" }

func (NarrowByNone) String() string { return "none" }

var (
	TargetOp        DecoratorTarget = DecoratorTargetOp{}
	TargetField     DecoratorTarget = DecoratorTargetField{}
	TargetState     DecoratorTarget = DecoratorTargetState{}
	TargetException DecoratorTarget = DecoratorTargetException{}
	TargetScalar    DecoratorTarget = DecoratorTargetScalar{}
	TargetModel     DecoratorTarget = DecoratorTargetModel{}
	TargetUnion     DecoratorTarget = DecoratorTargetUnion{}
	TargetEffect    DecoratorTarget = DecoratorTargetEffect{}
	TargetRead      DecoratorTarget = DecoratorTargetRead{}
	TargetParam     DecoratorTarget = DecoratorTargetParam{}
	TargetClassify  DecoratorTarget = DecoratorTargetClassify{}
	TargetDecorator DecoratorTarget = DecoratorTargetDecorator{}
	// TargetCase は、分類のケース（`case`、`case of never`、`case of Actor`）。絞りは Decorator.CaseTargets。
	TargetCase    DecoratorTarget = DecoratorTargetCase{}
	TargetAmbient DecoratorTarget = DecoratorTargetAmbient{}
	TargetCall    DecoratorTarget = DecoratorTargetCall{}
)

func (DecoratorTargetOp) String() string { return "op" }

func (DecoratorTargetField) String() string { return "field" }

func (DecoratorTargetState) String() string { return "state" }

func (DecoratorTargetException) String() string { return "exception" }

func (DecoratorTargetScalar) String() string { return "scalar" }

func (DecoratorTargetModel) String() string { return "model" }

func (DecoratorTargetUnion) String() string { return "union" }

func (DecoratorTargetEffect) String() string { return "effect" }

func (DecoratorTargetRead) String() string { return "read" }

func (DecoratorTargetParam) String() string { return "param" }

func (DecoratorTargetClassify) String() string { return "classify" }

func (DecoratorTargetDecorator) String() string { return "decorator" }

func (DecoratorTargetCase) String() string { return "case" }

func (DecoratorTargetAmbient) String() string { return "ambient" }

func (DecoratorTargetCall) String() string { return "call" }

var (
	AnyException AnyOf = AnyOfException{}
	AnyEffect    AnyOf = AnyOfEffect{}
	AnyState     AnyOf = AnyOfState{}
	AnyOp        AnyOf = AnyOfOp{}
	AnyModel     AnyOf = AnyOfModel{}
	AnyVariant   AnyOf = AnyOfVariant{}
	// AnyClassifyCase は、分類のケース（`any case`、`any case of never`、`any case of Actor`）。絞りは AnyParam.Case。
	AnyClassifyCase AnyOf = AnyOfCase{}
	AnyAmbient      AnyOf = AnyOfAmbient{}
)

func (AnyOfException) String() string { return "exception" }

func (AnyOfEffect) String() string { return "effect" }

func (AnyOfState) String() string { return "state" }

func (AnyOfOp) String() string { return "op" }

func (AnyOfModel) String() string { return "model" }

func (AnyOfVariant) String() string { return "variant" }

func (AnyOfCase) String() string { return "case" }

func (AnyOfAmbient) String() string { return "ambient" }

var (
	Prevents RelationKind = RelationKindPrevents{}
	Keeps    RelationKind = RelationKindKeeps{}
)

func (RelationKindPrevents) String() string { return "prevents" }

func (RelationKindKeeps) String() string { return "keeps" }

var (
	Recovers CatchMode = CatchModeRecovers{}
	Halts    CatchMode = CatchModeHalts{}
	Ignores  CatchMode = CatchModeIgnores{}
)

func (CatchModeRecovers) String() string { return "recovers" }

func (CatchModeHalts) String() string { return "halts" }

func (CatchModeIgnores) String() string { return "ignores" }

var (
	Prevented EffectState = EffectStatePrevented{}
	Kept      EffectState = EffectStateKept{}
	Unknown   EffectState = EffectStateUnknown{}
)

func (EffectStatePrevented) String() string { return "prevented" }

func (EffectStateKept) String() string { return "kept" }

func (EffectStateUnknown) String() string { return "unknown" }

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

func (EntrySourceKindLeaf) String() string { return "leaf" }

func (EntrySourceKindEffect) String() string { return "effect" }

func (EntrySourceKindExternal) String() string { return "external" }

func (EntrySourceKindBoundary) String() string { return "boundary" }

func (EntrySourceKindDecorator) String() string { return "decorator" }

func (EntrySourceKindArm) String() string { return "arm" }

func (EntrySourceKindNever) String() string { return "never" }

func (EntrySourceKindUnknown) String() string { return "unknown" }

var (
	// StepThrows は、例外 Exception を、投げさせる。
	StepThrows EntryStepVerb = EntryStepVerbThrows{}
	// StepNone は、「ない」（か、空の並び）を、返させる。
	StepNone EntryStepVerb = EntryStepVerbNone{}
	// StepIs は、分類 Target.Name の判定に、ケース Case だと、言わせる。
	StepIs EntryStepVerb = EntryStepVerbIs{}
)

func (EntryStepVerbThrows) String() string { return "throws" }

func (EntryStepVerbNone) String() string { return "none" }

func (EntryStepVerbIs) String() string { return "is" }

var (
	StepLeaf   EntryTargetKind = EntryTargetKindLeaf{}
	StepEffect EntryTargetKind = EntryTargetKindEffect{}
	StepRead   EntryTargetKind = EntryTargetKindRead{}
	StepState  EntryTargetKind = EntryTargetKindState{}
	// StepOp は、流れの端の op（通さない名前空間の op）
	StepOp EntryTargetKind = EntryTargetKindOp{}
	// StepDecorator は、本体のないデコレータの適用（Name は、付いた op。Decorator は、デコレータ）
	StepDecorator EntryTargetKind = EntryTargetKindDecorator{}
	StepClassify  EntryTargetKind = EntryTargetKindClassify{}
)

func (EntryTargetKindLeaf) String() string { return "leaf" }

func (EntryTargetKindEffect) String() string { return "effect" }

func (EntryTargetKindRead) String() string { return "read" }

func (EntryTargetKindState) String() string { return "state" }

func (EntryTargetKindOp) String() string { return "op" }

func (EntryTargetKindDecorator) String() string { return "decorator" }

func (EntryTargetKindClassify) String() string { return "classify" }

// values は網羅性テスト用の全値一覧。
var values = []any{CoreString, CoreBoolean, CoreInt, CoreFloat, CoreDatetime, CoreDate, CoreTime, CoreDuration, CoreUnknown, UnionArms, UnionSet, StateList, StateNullable, StateSingle, OpPost, OpPut, OpDelete, DecidedType, DecidedPredicate, DecidedNone, NarrowPresence, NarrowVariant, NarrowLiteral, NarrowPredicate, NarrowElse, NarrowNone, TargetOp, TargetField, TargetState, TargetException, TargetScalar, TargetModel, TargetUnion, TargetEffect, TargetRead, TargetParam, TargetClassify, TargetDecorator, TargetCase, TargetAmbient, TargetCall, AnyException, AnyEffect, AnyState, AnyOp, AnyModel, AnyVariant, AnyClassifyCase, AnyAmbient, Prevents, Keeps, Recovers, Halts, Ignores, Prevented, Kept, Unknown, SourceLeaf, SourceEffect, SourceExternal, SourceBoundary, SourceDecorator, SourceArm, SourceNever, SourceUnknown, StepThrows, StepNone, StepIs, StepLeaf, StepEffect, StepRead, StepState, StepOp, StepDecorator, StepClassify}
