/-!
配線と決定表（`hozo.ide.authoring.dmn`）。

言語との違い: 配線は、条件の分岐と、効果と、最後の結果（戻り値か例外）だけ。`match` は、二択を重ねて表す。
条件、効果、結果は、番号で指す。
-/
namespace Hozo.Table

/-- 効果と、最後の結果 -/
abbrev Result := List Nat × Nat

inductive Flow where
  | done (out : Nat)
  | act (effect : Nat) (next : Flow)
  | branch (condition : Nat) (yes no : Flow)

/-- 条件が読む値と、効果が書く値 -/
structure World (State : Type) where
  holds : State → Nat → Bool
  step : Nat → State → State

variable {State : Type}

def Flow.run (w : World State) : Flow → State → Result
  | .done out, _ => ([], out)
  | .act e next, s => let (effects, out) := next.run w (w.step e s); (e :: effects, out)
  | .branch c yes no, s => if w.holds s c then yes.run w s else no.run w s

def Flow.Tests : Flow → Nat → Prop
  | .done _, _ => False
  | .act _ next, c => next.Tests c
  | .branch d yes no, c => c = d ∨ yes.Tests c ∨ no.Tests c

/-- 効果が、その後で見る条件を変えない -/
def Flow.Steady (w : World State) : Flow → Prop
  | .done _ => True
  | .act e next => (∀ c, next.Tests c → ∀ s, w.holds (w.step e s) c = w.holds s c) ∧ next.Steady w
  | .branch _ yes no => yes.Steady w ∧ no.Steady w

/-- 決定表の行。`tests` にない条件は、`-`（どちらでもよい） -/
structure Row (Out : Type) where
  tests : List (Nat × Bool)
  out : Out

variable {Out : Type}

def meets (facts : Nat → Bool) (tests : List (Nat × Bool)) : Bool :=
  tests.all fun (c, value) => facts c == value

/-- 条件が `facts` のとき、決定表 `rows` の答えは `out` だけ -/
def Answers (rows : List (Row Out)) (facts : Nat → Bool) (out : Out) : Prop :=
  (∃ row ∈ rows, meets facts row.tests) ∧ ∀ row ∈ rows, meets facts row.tests → row.out = out

/-- 分類逆算表 -/
def Flow.table : Flow → List (Row Result)
  | .done out => [⟨[], ([], out)⟩]
  | .act e next => next.table.map fun row => { row with out := (e :: row.out.1, row.out.2) }
  | .branch c yes no =>
    (yes.table.map fun row => { row with tests := (c, true) :: row.tests }) ++
      no.table.map fun row => { row with tests := (c, false) :: row.tests }

def Flow.acts (effects : List Nat) (out : Nat) : Flow :=
  effects.foldr .act (.done out)

/-- 条件をすべて満たせば `yes`、一つでも外れれば `no` -/
def Flow.when (yes no : Flow) : List (Nat × Bool) → Flow
  | [] => yes
  | (c, true) :: rest => .branch c (.when yes no rest) no
  | (c, false) :: rest => .branch c no (.when yes no rest)

/-- 決定表の行を、上から順に試す配線 -/
def wiring (rows : List (Row Result)) (last : Nat) : Flow :=
  rows.foldr (fun row rest => .when (.acts row.out.1 row.out.2) rest row.tests) (.done last)

/-- 1NF: 結論を一つだけ残す -/
def only {Part : Type} (part : Out → Part) (rows : List (Row Out)) : List (Row Part) :=
  rows.map fun row => ⟨row.tests, part row.out⟩

/-- 2NF: 条件 `c` の列を除く -/
def without (c : Nat) (rows : List (Row Out)) : List (Row Out) :=
  rows.map fun row => { row with tests := row.tests.filter (·.1 != c) }

/-- 事実の、条件 `c` だけを変える -/
def change (facts : Nat → Bool) (c : Nat) (value : Bool) : Nat → Bool :=
  fun d => if d = c then value else facts d

end Hozo.Table
