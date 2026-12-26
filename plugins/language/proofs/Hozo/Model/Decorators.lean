import Hozo.Model.Wiring

/-!
op に付けたデコレータ。例外の計算を、二通り持つ。

- `wrapThrows`: 内側から順に当てる。動くときの重なり（`wrap`）と同じ順
- `merged`: デコレータごとの差を、元の型に合わせる。順を持たない
-/
namespace Hozo.Wiring

variable {D : Decls}

/-- op の動き -/
abbrev Act (D : Decls) := Env D → Store D → Except (D.Exc × D.Val) (Env D) × Store D

/-- 本体のないデコレータ。`run` は、プラグインが包む処理 -/
structure Deco (D : Decls) where
  /-- 吸収する例外（`catches`） -/
  catches : D.Exc → Prop
  /-- 足す例外（`throws`、`halts` の相手） -/
  adds : D.Exc → Prop
  run : Act D → Act D

/-- 包む処理が投げるのは、足すと言った例外か、包まれた op が投げた、吸収すると言っていない例外だけ -/
def Deco.Honest (d : Deco D) : Prop :=
  ∀ a ρ σ e v, (d.run a ρ σ).1 = .error (e, v) →
    d.adds e ∨ (¬ d.catches e ∧ ∃ ρ' σ' v', (a ρ' σ').1 = .error (e, v'))

/-- 内側から順に包む -/
def wrap (ds : List (Deco D)) (a : Act D) : Act D := ds.foldl (fun a d => d.run a) a

/-- 検査器が、内側から順に計算する例外 -/
def wrapThrows (ds : List (Deco D)) (E : D.Exc → Prop) : D.Exc → Prop :=
  ds.foldl (fun E d e => d.adds e ∨ (¬ d.catches e ∧ E e)) E

/-- 差のうち、除いた例外。受けて、足し直さないもの -/
def Deco.Removes (d : Deco D) (e : D.Exc) : Prop := d.catches e ∧ ¬ d.adds e

/-- 元の型の例外 `E` から、どれかが除いたものを除き、どれかが足したものを足す -/
def merged (ds : List (Deco D)) (E : D.Exc → Prop) (e : D.Exc) : Prop :=
  (E e ∧ ∀ d ∈ ds, ¬ d.Removes e) ∨ (¬ E e ∧ ∃ d ∈ ds, d.adds e)

/-- 効果の状態 -/
inductive St where | prevented | kept | unknown

/-- 効果の状態の差を合わせた結果が `r`。`none` は、変えないデコレータ -/
def MergedState (own : St) (changes : List (Option St)) (r : St) : Prop :=
  ((∀ v, some v ∉ changes) ∧ r = own)
  ∨ (some r ∈ changes ∧ ∀ w, some w ∈ changes → w = r)
  ∨ (r = .unknown ∧ ∃ v w, v ≠ w ∧ some v ∈ changes ∧ some w ∈ changes)

end Hozo.Wiring
