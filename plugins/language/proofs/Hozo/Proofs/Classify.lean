import Hozo.Claims.Classify

namespace Hozo.Classify

theorem atMostOne : AtMostOne := by
  intro A cs um v c c' ⟨m, h⟩ ⟨m', h'⟩
  rcases h with h | ⟨e, n⟩ <;> rcases h' with h' | ⟨e', n'⟩
  · by_cases p : By.presence ∈ cs
    · rcases um p c m with rfl | rfl | rfl <;> rcases um p c' m' with rfl | rfl | rfl <;>
        simp_all [By.Holds]
    · cases c <;> cases c' <;> simp_all [By.Holds]
  · exact (n' c m h).elim
  · exact (n c' m' h').elim
  · rw [e, e']

theorem someCase : SomeCase := by
  intro A cs v h
  rcases h with h | ⟨p, n⟩ | ⟨⟨b, e⟩, h⟩ | ⟨⟨a, e⟩, h⟩
  · by_cases q : ∃ c ∈ cs, c.Holds v
    · obtain ⟨c, m, q⟩ := q; exact ⟨c, m, .inl q⟩
    · exact ⟨_, h, .inr ⟨rfl, fun c m k => q ⟨c, m, k⟩⟩⟩
  · by_cases q : v = .none
    · exact ⟨_, n, .inl q⟩
    · exact ⟨_, p, .inl q⟩
  · exact ⟨_, h b, .inl e⟩
  · exact ⟨_, h a, .inl e⟩

theorem mixedBreaks : MixedBreaks :=
  ⟨by simp, ⟨by simp, .inl rfl⟩, ⟨by simp, .inl (by intro h; cases h)⟩⟩

theorem oneArm : OneArm := fun c _ h v => h (c.judge v)

theorem narrowedSound : NarrowedSound := by
  intro V K c h X ks R n v hx hs hk
  cases n with
  | same t => exact h v hs _ (t _ hk)
  | keep => exact hx

theorem dishonestBreaks : DishonestBreaks :=
  ⟨⟨fun _ => True, fun _ => some (· = true), fun _ => ()⟩, fun _ => True, _, false, .same fun _ _ => rfl, trivial, trivial, nofun⟩

theorem remainderSound : RemainderSound := by
  intro A cs a ⟨_, h⟩ b others _
  rcases h with h | ⟨_, h⟩
  · exact h.elim
  · by_cases e : a = b
    · rw [e]
    · exact absurd rfl (h _ (others a e))

theorem optionalRemainderBreaks : OptionalRemainderBreaks := by
  refine ⟨⟨by simp, .inr ⟨rfl, ?_⟩⟩, fun h => ?_⟩
  · intro c m; simp at m; rcases m with rfl | rfl <;> simp [By.Holds]
  · have := h true (by intro a n; cases a <;> simp_all) (by simp)
    cases this

end Hozo.Classify
