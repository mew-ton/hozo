/-!
配線の核（呼び出し、`match`、`throw`、`try` / `catch`、`for`、効果、別の op の呼び出し）の意味。

言語との違い:

- 値の型を分けない。型の誤りは、ここでは扱わない。
- 名前は番号で、同じ名前に二度入れられる（言語では `WIRE_REQ4` と `WIRE_REQ11` が拒否する）。
- `throw` を、どの文の位置にも書ける（言語では `match` のアームと `catch` の末尾だけ）。
- 別の op は、呼び出しの場所に本体を展開した形で持つ。循環する呼び出しを `WIRE_REQ7` が拒否するので、展開は必ず終わる。
- デコレータは、`Hozo/Model/Decorators.lean` で別に扱う。
- `disjoint` は、`Hozo/Model/Disjoint.lean` で別に扱う。
-/
namespace Hozo.Wiring

/-- 仕様の宣言と、人が書く中身 -/
structure Decls where
  Ns : Type
  State : Type
  [decState : DecidableEq State]
  Row : Type
  Val : Type
  Leaf : Type
  Read : Type
  Eff : Type
  Cls : Type
  Case : Type
  Exc : Type
  owner : State → Ns
  reads : Read → State
  writes : Eff → State
  leafThrows : Leaf → Exc → Prop
  effThrows : Eff → Exc → Prop
  /-- 引数がない所の値 -/
  unit : Val
  /-- 葉は、状態を受け取らない（`STATE_REQ5`） -/
  leaf : Leaf → List Val → Except (Exc × Val) Val
  /-- `read` は、宣言した状態だけを受け取る -/
  read : Read → (Row → Val) → Val
  /-- 効果は、宣言した状態だけを書く。失敗したら、何も書かない -/
  eff : Eff → List Val → (Row → Val) → Except (Exc × Val) (Row → Val)
  classify : Cls → Val → Case
  elems : Val → List Val
  ofList : List Val → Val

attribute [instance] Decls.decState

variable (D : Decls)

abbrev Env := Nat → D.Val
abbrev Store := D.State → D.Row → D.Val

inductive Stmt where
  | skip
  | seq (a b : Stmt)
  /-- `val x = 葉(args)` -/
  | leaf (x : Nat) (l : D.Leaf) (args : List Nat)
  | read (x : Nat) (r : D.Read)
  | eff (f : D.Eff) (args : List Nat)
  | throw (e : D.Exc) (x : Nat)
  /-- `match (x by c)`。どのケースにも、アームが一つある（`MATCH_REQ2`） -/
  | branch (c : D.Cls) (x : Nat) (arms : D.Case → Stmt)
  /-- `for (val x of xs) { body; ys collect y; }` -/
  | each (x xs y ys : Nat) (body : Stmt)
  /-- `try { body } catch (e by …) { … }`。`x` は、例外の値 -/
  | tryc (body : Stmt) (x : Nat) (handler : D.Exc → Stmt)
  /-- `val x = 名前空間 n の op(args)`。結果は、本体の `ret` -/
  | invoke (x : Nat) (n : D.Ns) (args : List Nat) (body : Stmt) (ret : Nat)

variable {D}

def Env.set (ρ : Env D) (x : Nat) (v : D.Val) : Env D := fun i => if i = x then v else ρ i
def Store.set (σ : Store D) (s : D.State) (rows : D.Row → D.Val) : Store D := fun t => if t = s then rows else σ t

/-- 回を、並びの順に行う。失敗したら、残りの回は動かない -/
def loop {α β ε σ : Type} (step : α → σ → Except ε β × σ) : List α → σ → Except ε (List β) × σ
  | [], s => (.ok [], s)
  | a :: l, s =>
    match step a s with
    | (.error e, s') => (.error e, s')
    | (.ok b, s') =>
      match loop step l s' with
      | (.error e, s'') => (.error e, s'')
      | (.ok bs, s'') => (.ok (b :: bs), s'')

/-- 回が終わったときの、`y` の値を取り出す -/
def pick {ε σ : Type} (y : Nat) (r : Except ε (Env D) × σ) : Except ε D.Val × σ := (r.1.map (· y), r.2)

/-- 文を動かす。例外は、包まずに伝わり、起きた効果は取り消さない -/
def eval : Stmt D → Env D → Store D → Except (D.Exc × D.Val) (Env D) × Store D
  | .skip, ρ, σ => (.ok ρ, σ)
  | .seq a b, ρ, σ =>
    match eval a ρ σ with
    | (.error e, σ') => (.error e, σ')
    | (.ok ρ', σ') => eval b ρ' σ'
  | .leaf x l args, ρ, σ =>
    match D.leaf l (args.map ρ) with
    | .error e => (.error e, σ)
    | .ok v => (.ok (ρ.set x v), σ)
  | .read x r, ρ, σ => (.ok (ρ.set x (D.read r (σ (D.reads r)))), σ)
  | .eff f args, ρ, σ =>
    match D.eff f (args.map ρ) (σ (D.writes f)) with
    | .error e => (.error e, σ)
    | .ok rows => (.ok ρ, σ.set (D.writes f) rows)
  | .throw e x, ρ, σ => (.error (e, ρ x), σ)
  | .branch c x arms, ρ, σ => eval (arms (D.classify c (ρ x))) ρ σ
  | .each x xs y ys body, ρ, σ =>
    match loop (fun v σ => pick y (eval body (ρ.set x v) σ)) (D.elems (ρ xs)) σ with
    | (.error e, σ') => (.error e, σ')
    | (.ok vs, σ') => (.ok (ρ.set ys (D.ofList vs)), σ')
  | .tryc body x handler, ρ, σ =>
    match eval body ρ σ with
    | (.ok ρ', σ') => (.ok ρ', σ')
    | (.error (e, v), σ') => eval (handler e) (ρ.set x v) σ'
  | .invoke x _ args body ret, ρ, σ =>
    match eval body (fun i => (args.map ρ).getD i D.unit) σ with
    | (.error e, σ') => (.error e, σ')
    | (.ok ρ', σ') => (.ok (ρ.set x (ρ' ret)), σ')

/-- `for` の回が起こした効果 -/
def loopEffects {β ε σ α ω : Type} (step : α → σ → Except ε β × σ) (one : α → σ → List ω) : List α → σ → List ω
  | [], _ => []
  | a :: l, s => one a s ++
    match step a s with
    | (.error _, _) => []
    | (.ok _, s') => loopEffects step one l s'

/-- 文を動かしたときに起きた効果。起きた順 -/
def effects : Stmt D → Env D → Store D → List D.Eff
  | .skip, _, _ | .leaf .., _, _ | .read .., _, _ | .throw .., _, _ => []
  | .seq a b, ρ, σ => effects a ρ σ ++
    match eval a ρ σ with
    | (.error _, _) => []
    | (.ok ρ', σ') => effects b ρ' σ'
  | .eff f args, ρ, σ =>
    match D.eff f (args.map ρ) (σ (D.writes f)) with
    | .error _ => []
    | .ok _ => [f]
  | .branch c x arms, ρ, σ => effects (arms (D.classify c (ρ x))) ρ σ
  | .each x xs y _ body, ρ, σ =>
    loopEffects (fun v σ => pick y (eval body (ρ.set x v) σ)) (fun v σ => effects body (ρ.set x v) σ) (D.elems (ρ xs)) σ
  | .tryc body x handler, ρ, σ => effects body ρ σ ++
    match eval body ρ σ with
    | (.ok _, _) => []
    | (.error (e, v), σ') => effects (handler e) (ρ.set x v) σ'
  | .invoke _ _ args body _, ρ, σ => effects body (fun i => (args.map ρ).getD i D.unit) σ

/-! ## 検査器が、本体から計算するもの -/

/-- 投げうる例外 -/
def Throws : Stmt D → D.Exc → Prop
  | .skip, _ | .read .., _ => False
  | .seq a b, e => Throws a e ∨ Throws b e
  | .leaf _ l _, e => D.leafThrows l e
  | .eff f _, e => D.effThrows f e
  | .throw e' _, e => e' = e
  | .branch _ _ arms, e => ∃ k, Throws (arms k) e
  | .each _ _ _ _ body, e => Throws body e
  | .tryc body _ handler, e => ∃ e', Throws body e' ∧ Throws (handler e') e
  | .invoke _ _ _ body _, e => Throws body e

/-- 起こしうる効果 -/
def Uses : Stmt D → D.Eff → Prop
  | .skip, _ | .read .., _ | .leaf .., _ | .throw .., _ => False
  | .seq a b, f => Uses a f ∨ Uses b f
  | .eff f' _, f => f' = f
  | .branch _ _ arms, f => ∃ k, Uses (arms k) f
  | .each _ _ _ _ body, f => Uses body f
  | .tryc body _ handler, f => Uses body f ∨ ∃ e, Uses (handler e) f
  | .invoke _ _ _ body _, f => Uses body f

/-- 読みうる状態 -/
def Reads : Stmt D → D.State → Prop
  | .skip, _ | .leaf .., _ | .throw .., _ | .eff .., _ => False
  | .seq a b, t => Reads a t ∨ Reads b t
  | .read _ r, t => D.reads r = t
  | .branch _ _ arms, t => ∃ k, Reads (arms k) t
  | .each _ _ _ _ body, t => Reads body t
  | .tryc body _ handler, t => Reads body t ∨ ∃ e, Reads (handler e) t
  | .invoke _ _ _ body _, t => Reads body t

/-- 例外 `e` で終わるとき、効果 `f` が起きていることがある。`prevents` は、この否定 -/
def MayBefore : Stmt D → D.Exc → D.Eff → Prop
  | .skip, _, _ | .leaf .., _, _ | .read .., _, _ | .throw .., _, _ | .eff .., _, _ => False
  | .seq a b, e, f => MayBefore a e f ∨ (Uses a f ∧ Throws b e) ∨ MayBefore b e f
  | .branch _ _ arms, e, f => ∃ k, MayBefore (arms k) e f
  | .each _ _ _ _ body, e, f => Uses body f ∧ Throws body e
  | .tryc body _ handler, e, f =>
    ∃ e', Throws body e' ∧ ((MayBefore body e' f ∧ Throws (handler e') e) ∨ MayBefore (handler e') e f)
  | .invoke _ _ _ body _, e, f => MayBefore body e f

mutual
/-- 正常に終わるとき、効果 `f` が必ず起きている（`succ` の `kept`）。`match` は、**どのアームでも**起きるときだけ数える -/
def Done : Stmt D → D.Eff → Prop
  | .skip, _ | .leaf .., _ | .read .., _ | .throw .., _ | .each .., _ => False
  | .seq a b, f => Done a f ∨ Done b f
  | .eff f' _, f => f' = f
  | .branch _ _ arms, f => ∀ k, Done (arms k) f
  | .tryc body _ handler, f => Done body f ∧ ∀ e, Throws body e → Done (handler e) f ∨ MustBefore body e f
  | .invoke _ _ _ body _, f => Done body f

/-- 例外 `e` で終わるとき、効果 `f` が必ず起きている（`keeps`）。`e` で終わらない文では、真 -/
def MustBefore : Stmt D → D.Exc → D.Eff → Prop
  | .skip, _, _ | .read .., _, _ => True
  | .leaf _ l _, e, _ => ¬ D.leafThrows l e
  | .eff f' _, e, _ => ¬ D.effThrows f' e
  | .throw e' _, e, _ => e' ≠ e
  | .seq a b, e, f => MustBefore a e f ∧ (Done a f ∨ MustBefore b e f)
  | .branch _ _ arms, e, f => ∀ k, MustBefore (arms k) e f
  | .each _ _ _ _ body, e, f => MustBefore body e f
  | .tryc body _ handler, e, f => ∀ e', Throws body e' → MustBefore body e' f ∨ MustBefore (handler e') e f
  | .invoke _ _ _ body _, e, f => MustBefore body e f
end

/-- 名前空間 `n` の本体が、自分の状態の `read` と効果だけを呼ぶ（`NS_REQ5`） -/
def OwnOnly : D.Ns → Stmt D → Prop
  | _, .skip | _, .leaf .. | _, .throw .. => True
  | n, .seq a b => OwnOnly n a ∧ OwnOnly n b
  | n, .read _ r => D.owner (D.reads r) = n
  | n, .eff f _ => D.owner (D.writes f) = n
  | n, .branch _ _ arms => ∀ k, OwnOnly n (arms k)
  | n, .each _ _ _ _ body => OwnOnly n body
  | n, .tryc body _ handler => OwnOnly n body ∧ ∀ e, OwnOnly n (handler e)
  | _, .invoke _ m _ body _ => OwnOnly m body

/-- 名前空間 `N` の op を、じかに、または先で呼ぶ -/
def Enters (N : D.Ns) : Stmt D → Prop
  | .skip | .leaf .. | .throw .. | .read .. | .eff .. => False
  | .seq a b => Enters N a ∨ Enters N b
  | .branch _ _ arms => ∃ k, Enters N (arms k)
  | .each _ _ _ _ body => Enters N body
  | .tryc body _ handler => Enters N body ∨ ∃ e, Enters N (handler e)
  | .invoke _ m _ body _ => m = N ∨ Enters N body

/-! ## 人が書く中身への前提 -/

/-- 葉と効果は、宣言した例外だけを投げる -/
structure ThrowsHonest (D : Decls) : Prop where
  leaf : ∀ l args e v, D.leaf l args = .error (e, v) → D.leafThrows l e
  eff : ∀ f args rows e v, D.eff f args rows = .error (e, v) → D.effThrows f e

/-- 効果は、行のケースを、変えないか、宣言した遷移 `moves` のとおりに変える。比べるのは、**保存されている行** -/
def MovesHonest (D : Decls) {K : Type} (kind : D.Val → K) (moves : D.Eff → K → K → Prop) : Prop :=
  ∀ f args rows rows', D.eff f args rows = .ok rows' →
    ∀ r, kind (rows' r) = kind (rows r) ∨ moves f (kind (rows r)) (kind (rows' r))

/-- `R` を、0 回以上たどる -/
inductive Path {K : Type} (R : K → K → Prop) : K → K → Prop
  | refl (a) : Path R a a
  | step {a b c} : Path R a b → R b c → Path R a c

end Hozo.Wiring
