/-!
union の JSON（`language.contracts.Base.UnionJSON`）。

言語との違い: リテラルは、JSON の値そのもの（`L`。`1` と `1.0` は、同じ要素）。model のフィールドの値は、リテラルかどうかだけを見る。
印は、条件を満たすものなら、どれを選んでもよい（言語は、最初のもの）。
-/
namespace Hozo.Union

inductive FieldTy (L : Type) where
  | lit (l : L)
  | optional
  | other

inductive Arm (L : Type) where
  | lit (l : L)
  | model (fields : List (String × FieldTy L))

inductive Value (L : Type) where
  | lit (l : L)
  | other

inductive Json (L : Type) where
  | lit (l : L)
  | object (keys : String → Option (Value L))

variable {L : Type}

/-- アームの値を書いた JSON -/
def Writes : Arm L → Json L → Prop
  | .lit l, j => j = .lit l
  | .model fs, .object o =>
    (∀ k l, (k, .lit l) ∈ fs → o k = some (.lit l)) ∧ (∀ k t, (k, t) ∈ fs → t ≠ .optional → o k ≠ none) ∧
    ∀ k, o k ≠ none → ∃ t, (k, t) ∈ fs
  | .model _, .lit _ => False

/-- `k` は、印 -/
def Tag (arms : List (Arm L)) (k : String) : Prop :=
  (∀ (i : Nat) fs, arms[i]? = some (Arm.model fs) → ∃ l, (k, .lit l) ∈ fs) ∧
  ∀ (i j : Nat) fs gs l, arms[i]? = some (Arm.model fs) → arms[j]? = some (Arm.model gs) → (k, .lit l) ∈ fs → (k, .lit l) ∈ gs → i = j

/-- `k` は、アーム `i` の固有フィールド -/
def Own (arms : List (Arm L)) (i : Nat) (k : String) : Prop :=
  (∃ fs t, arms[i]? = some (Arm.model fs) ∧ (k, t) ∈ fs ∧ t ≠ .optional) ∧
  ∀ (j : Nat) fs t, arms[j]? = some (Arm.model fs) → (k, t) ∈ fs → j = i

/-- JSON から読める union。`tag` は、選んだ印 -/
def Readable (arms : List (Arm L)) (tag : Option String) : Prop :=
  (∀ (i j : Nat) l, arms[i]? = some (Arm.lit l) → arms[j]? = some (Arm.lit l) → i = j) ∧
  match tag with
  | some k => Tag arms k
  | none => ∀ (i : Nat) fs, arms[i]? = some (Arm.model fs) → ∃ k, Own arms i k

/-- 読む側が、アーム `i` を候補にする。候補が、ちょうど一つなら、そのアームに決まる -/
def Matches (arms : List (Arm L)) (tag : Option String) (i : Nat) : Json L → Prop
  | .lit l => arms[i]? = some (Arm.lit l)
  | .object o =>
    match tag with
    | some k => ∃ fs l, arms[i]? = some (Arm.model fs) ∧ (k, .lit l) ∈ fs ∧ o k = some (.lit l)
    | none => ∃ k, Own arms i k ∧ o k ≠ none

end Hozo.Union
