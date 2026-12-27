import Hozo.Claims.Match
import Hozo.Proofs.Types

namespace Hozo.Match
open Hozo.Types

theorem assign_drop {base} : ∀ T, Assign base true T (drop T)
  | .narrowed _ _ _ => .r4
  | .arr T => .r6 (assign_drop T)
  | .core _ | .lit _ | .scalar _ | .model _ | .opt _ | .unknown => .r1

theorem into_withNone {base} {b : Body} (hw : b.Widens) {T} (h : b.Into base T) : b.Into base (withNone T) := by
  have opt : ∀ T, b.Into base T → b.Into base (.opt T) := by
    intro T h
    cases b with
    | never => trivial
    | none => exact ⟨T, rfl⟩
    | typed S => exact .r2 h
    | lit l => exact .r2 h
    | loose f => exact hw.1 T h
  unfold withNone
  split
  · exact h
  · cases b with
    | never => trivial
    | none => exact ⟨_, rfl⟩
    | typed S => exact assignTrans _ h .r4
    | lit l => exact assignTrans _ h .r4
    | loose f => exact hw.2 _ _ _ h
  · exact opt _ h

theorem withNone_opt (T) : ∃ U, withNone T = .opt U := by
  unfold withNone; split <;> exact ⟨_, rfl⟩

theorem settled_into {base recv bs T} (h : Settled base recv bs T) : ∀ b ∈ bs, b ≠ .none → b.Into base T := by
  intro b hb hn
  cases h with
  | keep hp hu =>
    by_cases ht : b.Typed
    · exact hp.1 b hb hn ht
    · exact hu b hb hn ht
  | widen hp hu =>
    by_cases ht : b.Typed
    · cases b with
      | typed S => exact assignTrans _ (hp.1 _ hb hn ht) (assign_drop _)
      | _ => exact ht.elim
    · exact hu b hb hn ht
  | core hno hu => exact hu b hb hn (hno b hb)
  | recv _ hno hu => exact hu b hb hn (hno b hb)

theorem matchSound : MatchSound := by
  intro base recv bs T hw h b hb
  cases h with
  | plain hno hs => exact settled_into hs b hb (fun e => hno (e ▸ hb))
  | @none T _ hs =>
    by_cases hn : b = .none
    · subst hn; exact withNone_opt T
    · exact into_withNone (hw b hb) (settled_into hs b hb hn)

theorem coalesceSound : CoalesceSound := by
  intro base T b R h
  cases h with
  | value h => exact ⟨.r1, h⟩
  | optional _ h => exact ⟨.r2 .r1, h⟩

end Hozo.Match
