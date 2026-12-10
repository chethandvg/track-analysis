/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Basic.Real.Basic
import Mathlib.Algebra.BigOperators.Fin
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring

/-!
# The tap fit

`Grid::from_taps` numbers the taps by beats (`x i`, a gap of about two beats counts as two)
and fits the line `time = a + T · beat` through the points by least squares: the slope
`Σ (x − x̄)(y − ȳ) / Σ (x − x̄)²` is the period and `ȳ − slope · x̄` the time of beat 0.

`tap_fit_exact`: when the taps lie exactly on a grid (`y i = a + T · x i`) and the beat
numbers are not all equal, the fit returns that period and that beat 0 (`analysis:TAP-FIT`).
-/

namespace TrackAnalysis

open Finset

/-- The mean of `n` numbers. -/
noncomputable def mean {n : ℕ} (x : Fin n → ℝ) : ℝ := (∑ i, x i) / n

/-- The least-squares slope through the points `(x i, y i)`. -/
noncomputable def slope {n : ℕ} (x y : Fin n → ℝ) : ℝ :=
  (∑ i, (x i - mean x) * (y i - mean y)) / ∑ i, (x i - mean x) ^ 2

/-- The least-squares value at `x = 0`. -/
noncomputable def intercept {n : ℕ} (x y : Fin n → ℝ) : ℝ := mean y - slope x y * mean x

/-- **Exact taps give the grid back** (`analysis:TAP-FIT`). -/
theorem tap_fit_exact {n : ℕ} (x : Fin n → ℝ) (a T : ℝ)
    (h : ∑ i, (x i - mean x) ^ 2 ≠ 0) :
    slope x (fun i => a + T * x i) = T ∧ intercept x (fun i => a + T * x i) = a := by
  have hn : (n : ℝ) ≠ 0 := by
    rcases Nat.eq_zero_or_pos n with rfl | hpos
    · simp at h
    · exact Nat.cast_ne_zero.mpr hpos.ne'
  have hm : mean (fun i => a + T * x i) = a + T * mean x := by
    unfold mean
    rw [Finset.sum_add_distrib, Finset.sum_const, Finset.card_univ, Fintype.card_fin,
      ← Finset.mul_sum, nsmul_eq_mul]
    field_simp
  have hs : slope x (fun i => a + T * x i) = T := by
    unfold slope
    rw [hm]
    have : ∑ i, (x i - mean x) * (a + T * x i - (a + T * mean x)) =
        T * ∑ i, (x i - mean x) ^ 2 := by
      rw [Finset.mul_sum]
      exact Finset.sum_congr rfl fun i _ => by ring
    rw [this]
    field_simp
  refine ⟨hs, ?_⟩
  unfold intercept
  rw [hs, hm]
  ring

end TrackAnalysis
