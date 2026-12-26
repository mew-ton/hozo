import Hozo.Claims.Decorators
import Hozo.Proofs.Wiring

namespace Hozo.Wiring

theorem decoratedThrowsSound : DecoratedThrowsSound := by
  intro D hD s ds hd
  have : ∀ (ds : List (Deco D)), (∀ d ∈ ds, d.Honest) → ∀ (a : Act D) (E : D.Exc → Prop),
      (∀ ρ σ e v, (a ρ σ).1 = .error (e, v) → E e) →
      ∀ ρ σ e v, (wrap ds a ρ σ).1 = .error (e, v) → wrapThrows ds E e := by
    intro ds
    induction ds with
    | nil => intro _ a E h; exact h
    | cons d ds ih =>
      intro hd a E h
      refine ih (fun d' m => hd d' (List.mem_cons_of_mem _ m)) (d.run a) _ fun ρ σ e v q => ?_
      exact (hd d (List.mem_cons_self ..) a ρ σ e v q).imp id fun ⟨c, _, _, _, q⟩ => ⟨c, h _ _ _ _ q⟩
  exact this ds hd (eval s) (Throws s) (throwsSound D hD s)

theorem mergedOrderFree : MergedOrderFree := by
  refine ⟨fun D ds ds' h E e => ?_, fun cs cs' h own r => ?_⟩
  · simp only [merged, h.mem_iff]
  · simp only [MergedState, h.mem_iff]

theorem wrapThrows_or {D : Decls} {e : D.Exc} : ∀ (ds : List (Deco D)) (E : D.Exc → Prop), wrapThrows ds E e →
    (∃ d ∈ ds, d.adds e) ∨ (E e ∧ ∀ d ∈ ds, ¬ d.catches e)
  | [], _, h => .inr ⟨h, by simp⟩
  | d :: ds, E, h => by
    rcases wrapThrows_or ds _ h with ⟨d', m, a⟩ | ⟨a | ⟨c, a⟩, n⟩
    · exact .inl ⟨d', List.mem_cons_of_mem _ m, a⟩
    · exact .inl ⟨d, List.mem_cons_self .., a⟩
    · exact .inr ⟨a, fun d' m => (List.mem_cons.1 m).elim (fun q => q ▸ c) (n d')⟩

theorem mergedSoundIff : MergedSoundIff := by
  intro D ds E
  constructor
  · intro h e he ⟨d, md, rd⟩ d' md' ad'
    obtain ⟨l₁, l₂, q⟩ := List.append_of_mem md'
    have p : ds.Perm ((l₁ ++ l₂) ++ [d']) := by
      rw [q, List.append_assoc]
      exact List.Perm.append_left l₁ (List.perm_append_singleton d' l₂).symm
    have w : wrapThrows ((l₁ ++ l₂) ++ [d']) E e := by
      simp only [wrapThrows, List.foldl_append, List.foldl_cons, List.foldl_nil]
      exact .inl ad'
    rcases h _ p e w with ⟨_, n⟩ | ⟨n, _⟩
    · exact n d md rd
    · exact n he
  · intro h ds' p e w
    rcases wrapThrows_or ds' E w with ⟨d, m, a⟩ | ⟨he, n⟩
    · by_cases he : E e
      · exact .inl ⟨he, fun d' m' r => h e he ⟨d', m', r⟩ d (p.mem_iff.2 m) a⟩
      · exact .inr ⟨he, d, p.mem_iff.2 m, a⟩
    · exact .inl ⟨he, fun d m r => n d (p.mem_iff.1 m) r.1⟩

theorem readdBreaks : ReaddBreaks := by
  let D : Decls := {
    Ns := Unit, State := Unit, Row := Unit, Val := Unit, Leaf := Unit, Read := Unit, Eff := Unit
    Cls := Unit, Case := Unit, Exc := Unit
    owner := id, reads := id, writes := id, leafThrows := fun _ _ => False, effThrows := fun _ _ => False
    unit := (), leaf := fun _ _ => .ok (), read := fun _ _ => (), eff := fun _ _ rows => .ok rows
    classify := fun _ _ => (), elems := fun _ => [], ofList := fun _ => () }
  let inner : Deco D := ⟨fun _ => True, fun _ => False, fun _ ρ σ => (.ok ρ, σ)⟩
  let outer : Deco D := ⟨fun _ => False, fun _ => True, fun _ _ σ => (.error ((), ()), σ)⟩
  refine ⟨D, .throw () 0, inner, outer, (), fun _ => (), fun _ _ => (),
    ⟨fun _ _ _ _ h => (nomatch h), fun _ _ _ _ _ h => (nomatch h)⟩,
    fun _ _ _ _ _ h => (nomatch h), fun _ _ _ _ _ _ => .inl trivial, trivial, trivial, rfl, ?_⟩
  rintro (⟨_, n⟩ | ⟨n, _⟩)
  · exact n inner (by simp) ⟨trivial, id⟩
  · exact n rfl

end Hozo.Wiring
