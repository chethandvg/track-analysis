/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Basic.Real.Basic
import Mathlib.Data.Rat.Cast.CharZero
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.NormNum

/-!
# Tempo corrections

A tempo tracker can lock onto a tempo related to the true one. The Rust constant
`TEMPO_RATIOS` offers the tempo times each of `1/2, 2, 2/3, 3/2, 3/4, 4/3`.

`ratios_inverse_closed`: with each ratio its inverse is offered too; so
`misread_corrected`: a tempo read as `r` times the true tempo, for any `r` in the list, is
corrected by an alternative in the list (`analysis:TEMPO-RATIOS`).
-/

namespace TrackAnalysis

/-- The ratios of `TEMPO_RATIOS`, in its order. -/
def ratios : List ℚ := [1 / 2, 2, 2 / 3, 3 / 2, 3 / 4, 4 / 3]

/-- Every ratio's inverse is in the list. -/
theorem ratios_inverse_closed : ∀ r ∈ ratios, r⁻¹ ∈ ratios := by
  intro r hr
  simp only [ratios, List.mem_cons, List.not_mem_nil, or_false] at hr ⊢
  rcases hr with rfl | rfl | rfl | rfl | rfl | rfl <;> norm_num

/-- No ratio is 0. -/
theorem ratios_ne_zero : ∀ r ∈ ratios, r ≠ 0 := by
  intro r hr
  simp only [ratios, List.mem_cons, List.not_mem_nil, or_false] at hr
  rcases hr with rfl | rfl | rfl | rfl | rfl | rfl <;> norm_num

/-- **A misread by a listed ratio is corrected by a listed ratio** (`analysis:TEMPO-RATIOS`). -/
theorem misread_corrected (bpm : ℝ) (r : ℚ) (hr : r ∈ ratios) :
    ∃ s ∈ ratios, bpm * r * s = bpm := by
  refine ⟨r⁻¹, ratios_inverse_closed r hr, ?_⟩
  have h0 : (r : ℝ) ≠ 0 := Rat.cast_ne_zero.mpr (ratios_ne_zero r hr)
  push_cast
  field_simp

end TrackAnalysis
