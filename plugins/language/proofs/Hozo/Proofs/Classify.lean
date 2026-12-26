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

end Hozo.Classify
