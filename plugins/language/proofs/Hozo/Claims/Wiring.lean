import Hozo.Model.Wiring

/-!
配線についての命題: 人が書く中身が宣言を守る限り、配線は、宣言の外のことをしない。

見出しの番号は、issue #878 の命題の ID。
-/
namespace Hozo.Wiring

/-! ## C-2 例外 -/

/-- 計算した例外のほかは、投げない -/
def ThrowsSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) ρ σ e v,
    (eval s ρ σ).1 = .error (e, v) → Throws s e

/-- 必ず投げる葉（`never` を返す op）の後ろは、動かない -/
def NeverStops : Prop :=
  ∀ (D : Decls) (l : D.Leaf), (∀ args, ∃ p, D.leaf l args = .error p) →
    ∀ x args (next : Stmt D) ρ σ, ∃ p, eval (.seq (.leaf x l args) next) ρ σ = (.error p, σ)

/-! ## C-1 状態の持ち主と、`reads` / `effects` / `pure` -/

/-- 起きた効果は、計算した効果のどれか -/
def EffectsSound : Prop :=
  ∀ (D : Decls) (s : Stmt D) ρ σ f, f ∈ effects s ρ σ → Uses s f

/-- 効果で書くと計算した状態のほかは、変わらない -/
def WritesSound : Prop :=
  ∀ (D : Decls) (s : Stmt D) ρ σ t, (∀ f, Uses s f → D.writes f ≠ t) → (eval s ρ σ).2 t = σ t

/-- 結果は、読むと計算した状態と、効果で書く状態だけで決まる。`P` は、それらを含む状態の集まり -/
def ReadsSound : Prop :=
  ∀ (D : Decls) (s : Stmt D) (P : D.State → Prop), (∀ t, Reads s t → P t) → (∀ f, Uses s f → P (D.writes f)) →
    ∀ ρ σ τ, (∀ t, P t → σ t = τ t) →
      (eval s ρ σ).1 = (eval s ρ τ).1 ∧ ∀ t, P t → (eval s ρ σ).2 t = (eval s ρ τ).2 t

/-- 読む状態も効果もない（`pure`）なら、状態を変えず、結果は、状態によらない -/
def PureSound : Prop :=
  ∀ (D : Decls) (s : Stmt D), (∀ t, ¬ Reads s t) → (∀ f, ¬ Uses s f) →
    ∀ ρ σ τ, (eval s ρ σ).2 = σ ∧ (eval s ρ σ).1 = (eval s ρ τ).1

/-- 名前空間 `N` の op を呼ばなければ、`N` の状態は変わらない -/
def OnlyOwnerWrites : Prop :=
  ∀ (D : Decls) (N n : D.Ns) (s : Stmt D), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ ρ σ t, D.owner t = N → (eval s ρ σ).2 t = σ t

/-- 名前空間 `N` の op を呼ばなければ、`N` の状態がどう違っても、結果と、ほかの状態は同じ -/
def OnlyOwnerReads : Prop :=
  ∀ (D : Decls) (N n : D.Ns) (s : Stmt D), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ ρ σ τ, (∀ t, D.owner t ≠ N → σ t = τ t) →
      (eval s ρ σ).1 = (eval s ρ τ).1 ∧ ∀ t, D.owner t ≠ N → (eval s ρ σ).2 t = (eval s ρ τ).2 t

/-! ## C-3 例外と効果の前後 -/

/-- `prevents` と計算した効果は、その例外で終わったとき、起きていない -/
def PreventsSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) ρ σ e v f,
    (eval s ρ σ).1 = .error (e, v) → ¬ MayBefore s e f → f ∉ effects s ρ σ

/-- `keeps` と計算した効果は、その例外で終わったとき、起きている -/
def KeepsSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) ρ σ e v f,
    (eval s ρ σ).1 = .error (e, v) → MustBefore s e f → f ∈ effects s ρ σ

/-- 必ず起きると計算した効果は、正常に終わったとき、起きている -/
def DoneSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) ρ σ ρ' f,
    (eval s ρ σ).1 = .ok ρ' → Done s f → f ∈ effects s ρ σ

/--
先の `match` の**どれか一つのアーム**が効果を起こすことを `kept` と数えると、誤り。
その効果が起きないまま、後ろの例外で終わる実行がある
-/
def ArmCountedAsKeptBreaks : Prop :=
  ∃ (D : Decls) (c : D.Cls) (arms : D.Case → Stmt D) (e : D.Exc) (f : D.Eff) (ρ : Env D) (σ : Store D),
    ThrowsHonest D ∧ (∃ k, Done (arms k) f)
    ∧ (eval (.seq (.branch c 0 arms) (.throw e 0)) ρ σ).1 = .error (e, ρ 0)
    ∧ f ∉ effects (.seq (.branch c 0 arms) (.throw e 0)) ρ σ

/-! ## C-5 行の遷移 -/

/-- 行のケースは、本体が起こしうる効果の、宣言した遷移のほかに、進まない -/
def OnlyDeclaredMoves : Prop :=
  ∀ (D : Decls) (K : Type) (kind : D.Val → K) (moves : D.Eff → K → K → Prop), MovesHonest D kind moves →
    ∀ (s : Stmt D) ρ σ t r,
      Path (fun a b => ∃ f, Uses s f ∧ D.writes f = t ∧ moves f a b) (kind (σ t r)) (kind ((eval s ρ σ).2 t r))

/-- 注文のケース -/
inductive Life | draft | placed | cancelled

/-- `place(order: Order on Life.Draft): effects orders.put as Life.Placed` が、**渡した値だけ**を見て書くもの -/
def placeByValue (order : Life) (stored : Life) : Life :=
  match order with
  | .draft => .placed
  | _ => stored

/-- `place` が宣言した遷移 -/
def declaredPlace (before after : Life) : Prop := before = .draft ∧ after = .placed

/-- 渡した値だけを見る効果は、宣言した遷移（下書き → 確定）を守らない: 取り消した行を、確定にする -/
def StaleValueBreaks : Prop :=
  ∃ order stored, order = Life.draft ∧ placeByValue order stored ≠ stored
    ∧ ¬ declaredPlace stored (placeByValue order stored)

end Hozo.Wiring
