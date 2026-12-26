import Hozo.Claims.Types

namespace Hozo.Types

theorem assignTrans : AssignTrans := by
  intro base S T U h
  induction h generalizing U with
  | r1 => exact id
  | r4 => exact .r4' rfl
  | r4' _ _ ih => exact fun g => .r4' rfl (ih g)
  | r11 q _ ih => exact fun g => .r11 q (ih g)
  | @r2 S T' _ ih =>
    intro g
    generalize e : Ty.opt T' = X at g
    induction g with
    | r1 => subst e; exact .r2 (ih .r1)
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r12 g => cases e; exact .r2 (ih g)
    | r15 n => exact (n _ e.symm).elim
    | _ => cases e
  | @r5 C Ks Ls T' sub =>
    intro g
    generalize e : Ty.narrowed C Ls T' = X at g
    induction g with
    | r1 => subst e; exact .r5 sub
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r4 => cases e; exact .r4
    | r4' _ g => cases e; exact .r4' rfl g
    | r5 sub' => cases e; exact .r5 (fun _ m => sub' (sub m))
    | r15 => exact .r15 (by intro _ h; cases h)
    | _ => cases e
  | @r6 S' T' _ ih =>
    intro g
    generalize e : Ty.arr T' = X at g
    induction g with
    | r1 => subst e; exact .r6 (ih .r1)
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r6 g => cases e; exact .r6 (ih g)
    | r15 => exact .r15 (by intro _ h; cases h)
    | _ => cases e
  | @r10 l c f =>
    intro g
    generalize e : Ty.core c = X at g
    induction g with
    | r1 => subst e; exact .r10 f
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r15 => exact .r15 (by intro _ h; cases h)
    | _ => cases e
  | @r12 S' T' _ ih =>
    intro g
    generalize e : Ty.opt T' = X at g
    induction g with
    | r1 => subst e; exact .r12 (ih .r1)
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r12 g => cases e; exact .r12 (ih g)
    | r15 n => exact (n _ e.symm).elim
    | _ => cases e
  | @r13 n =>
    intro g
    generalize e : Ty.lit (.float n) = X at g
    induction g with
    | r1 => subst e; exact .r13
    | r2 _ ih2 => exact .r2 (ih2 e)
    | @r10 l c f =>
      cases e
      cases c <;> simp only [Lit.Fits] at f
      exact .r10 trivial
    | r15 => exact .r15 (by intro _ h; cases h)
    | _ => cases e
  | r15 n =>
    intro g
    generalize e : Ty.unknown = X at g
    induction g with
    | r1 => subst e; exact .r15 n
    | r2 _ ih2 => exact .r2 (ih2 e)
    | r15 => exact .r15 n
    | _ => cases e

theorem rule4Breaks : Rule4Breaks := by
  refine ⟨.r4, .r11 rfl .r1, fun h => ?_⟩
  cases h with
  | r4' h => cases h

theorem armUnique : ArmUnique := by
  intro V K f arms L ⟨h, d⟩ r j k hj hk
  obtain ⟨v, e, a⟩ := h j r hj
  obtain ⟨w, e', b⟩ := h k r hk
  cases e.symm.trans e'
  exact d j k v a b

theorem inheritSubset : InheritSubset := by
  intro V D B h r hr f T hf
  obtain ⟨N, hN, sub⟩ := h f T hf
  obtain ⟨v, e, n⟩ := hr f N hN
  exact ⟨v, e, sub v n⟩

theorem unionSubset : UnionSubset := fun T arms h r ⟨k, hk⟩ => inheritSubset (arms k) T (h k) r hk

theorem intFloatLiteralsOverlap : IntFloatLiteralsOverlap :=
  fun _ _ => ⟨(by intro h; cases h), .r1, .r13⟩

theorem inheritTrans : InheritTrans := by
  intro V E D B h1 h2 f T hf
  obtain ⟨N, hN, s⟩ := h2 f T hf
  obtain ⟨M, hM, s'⟩ := h1 f N hN
  exact ⟨M, hM, fun v m => s v (s' v m)⟩

theorem widenBreaks : WidenBreaks := by
  refine ⟨fun _ => some fun _ => True, fun _ => some fun v => v = true, fun _ => some false, ?_, ?_, ?_⟩
  · intro f T h; exact ⟨_, rfl, fun _ _ => trivial⟩
  · intro f T h; cases h; exact ⟨false, rfl, trivial⟩
  · intro h
    obtain ⟨v, e, t⟩ := h "" _ rfl
    cases e; cases t

theorem finite_has {Γ : Env} (hf : ∀ n i, (Γ.field n i).Plain) (ha : ∀ n, ∀ T ∈ Γ.arms n, T.Plain) {T : FTy}
    (h : Finite Γ T) : T.Plain → ∃ v, Has Γ v T := by
  induction h with
  | atom => exact fun _ => ⟨_, .atom⟩
  | opt => exact fun _ => ⟨_, .none⟩
  | arr => exact fun _ => ⟨_, .nil⟩
  | @model n _ ih => exact fun _ => ⟨_, .record fun i => (ih i (hf n i)).choose_spec⟩
  | @union n T m _ ih =>
    intro _
    obtain ⟨v, h⟩ := ih (ha n T m)
    exact ⟨v, .arm m h⟩
  | narrowed => exact fun p => p.elim

theorem has_finite {Γ : Env} {v : Tree} {T : FTy} (h : Has Γ v T) : Finite Γ T := by
  induction h with
  | atom => exact .atom
  | none | some => exact .opt
  | nil | cons => exact .arr
  | record _ ih => exact .model ih
  | arm m _ ih => exact .union m ih
  | narrowed _ _ ih _ => exact .narrowed ih

theorem finiteExact : FiniteExact := fun _ hf ha _ hT => ⟨fun h => finite_has hf ha h hT, fun ⟨_, h⟩ => has_finite h⟩

theorem Below.mono {Γ : Env} {rm ru : Nat → Nat} {j k : Nat} {T : FTy} (h : Below Γ rm ru j T) (le : j ≤ k) :
    Below Γ rm ru k T := by
  induction h with
  | atom => exact .atom
  | model h => exact .model (Nat.le_trans h le)
  | union h => exact .union (Nat.le_trans h le)
  | opt _ ih => exact .opt (ih le)
  | arr _ ih => exact .arr (ih le)
  | narrowed lt a b => exact .narrowed (Nat.lt_of_lt_of_le lt le) a b

theorem below_finite {Γ : Env} {rm ru : Nat → Nat} (hm : ∀ n, Finite Γ (.model n)) (hu : ∀ n, Finite Γ (.union n))
    {k : Nat} {T : FTy} (h : Below Γ rm ru k T) : Finite Γ T := by
  induction h with
  | atom => exact .atom
  | model => exact hm _
  | union => exact hu _
  | opt => exact .opt
  | arr => exact .arr
  | narrowed _ _ _ ih _ => exact .narrowed ih

theorem layeredFiniteSound : LayeredFiniteSound := by
  intro Γ rm ru hs ⟨hf, ha⟩ hm hu k
  induction k using Nat.strongRecOn with
  | ind k ih =>
    intro T b
    have h := below_finite hm hu b
    induction h with
    | atom => exact ⟨_, .atom⟩
    | opt => exact ⟨_, .none⟩
    | arr => exact ⟨_, .nil⟩
    | @model n _ ih2 =>
      cases b with
      | model le => exact ⟨_, .record fun i => (ih2 i ((hf n i).mono le)).choose_spec⟩
    | @union n T m _ ih2 =>
      cases b with
      | union le =>
        obtain ⟨v, h⟩ := ih2 ((ha n T m).mono le)
        exact ⟨v, .arm m h⟩
    | narrowed _ _ =>
      cases b with
      | narrowed lt _ b =>
        obtain ⟨v, h⟩ := ih _ lt _ b
        exact ⟨v, .narrowed (hs _ _ v h) h⟩

/-- 値の木が小さくなり続けるので、値はない -/
theorem noModel {Γ : Env} (ha : ∀ n, 0 < Γ.arity n) (hf : ∀ n i, ∃ C K, Γ.field n i = .narrowed C K)
    (hs : ∀ C K, ∃ m, Γ.asType C K = .model m) (v : Tree) : ∀ n, ¬ Has Γ v (.model n) := by
  induction v with
  | record k fs ih =>
    intro n h
    cases h with
    | @record _ fs h =>
      have h := h ⟨0, ha n⟩
      obtain ⟨C, K, e⟩ := hf n ⟨0, ha n⟩
      rw [e] at h
      have ih := ih ⟨0, ha n⟩
      generalize fs ⟨0, ha n⟩ = w at h ih
      generalize eT : FTy.narrowed C K = T at h
      cases h with
      | narrowed _ g =>
        obtain ⟨m, e⟩ := hs _ _
        rw [e] at g
        exact ih m g
      | _ => cases eT
  | _ => intro n h; cases h

theorem narrowedFiniteBreaks : NarrowedFiniteBreaks := by
  refine ⟨.model fun _ => .narrowed .opt, ?_⟩
  refine ⟨fun ⟨v, h⟩ => noModel (fun _ => Nat.one_pos) (fun _ _ => ⟨0, 0, rfl⟩) (fun _ _ => ⟨0, rfl⟩) v 0 h, ?_⟩
  intro ⟨rm, ru, hf, _⟩
  cases hf 0 ⟨0, Nat.one_pos⟩ with
  | narrowed lt _ b =>
    cases b with
    | model le => exact absurd lt (Nat.not_lt.mpr le)

end Hozo.Types
