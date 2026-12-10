/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Algebra.Order.Archimedean.Real.Basic
import Mathlib.RingTheory.Coprime.Lemmas
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.LinearCombination
import Mathlib.Tactic.Positivity

/-!
# Beat grids

A grid has a first beat `t` and a period `T`: beat `k` (any integer) is at `t + k·T`. With
`n` beats in a bar and beat `b` starting a bar, the bar starts are the beats `b + n·m`. The
Rust type `Grid` keeps one form of every grid, `0 ≤ t < T` and `0 ≤ b < n`, and makes every
correction from a beat that starts a bar.

* `canonical`: carrying the first beat back by `k` beats, and counting the bar start `k`
  beats further (modulo the bar), leaves the beats and the bar starts as they were;
  `canonical_range`: carried back by `⌊t / T⌋` beats, the first beat lies in `[0, T)`
  (`analysis:GRID-CANONICAL`).
* `scale_keeps`: the grid through the same bar start at `p / q` times the tempo (period
  `T·q/p`, `p / q` in lowest terms) contains beat `j` of the old grid exactly when `q`
  divides `j`; `halve_keeps`, `double_keeps` and `scale_inverse` (`analysis:GRID-SCALE`).
-/

namespace TrackAnalysis

/-- Beat `k` of the grid with first beat `t` and period `T`. -/
def beatTime (t T : ℝ) (k : ℤ) : ℝ := t + k * T

/-- The beats of a grid. -/
def beats (t T : ℝ) : Set ℝ := Set.range (beatTime t T)

/-- The bar starts of a grid with `n` beats in a bar on which beat `b` starts a bar. -/
def barStarts (t T : ℝ) (n b : ℤ) : Set ℝ := {x | ∃ m : ℤ, x = beatTime t T (b + n * m)}

/-- Carrying the first beat back by `k` beats keeps every beat. -/
theorem beats_shift (t T : ℝ) (k : ℤ) : beats (t - k * T) T = beats t T := by
  ext x
  simp only [beats, Set.mem_range, beatTime]
  constructor
  · rintro ⟨j, rfl⟩
    exact ⟨j - k, by push_cast; ring⟩
  · rintro ⟨j, rfl⟩
    exact ⟨j + k, by push_cast; ring⟩

/-- Carrying the first beat back by `k` beats and counting the bar start `k` beats further
keeps every bar start. -/
theorem barStarts_shift (t T : ℝ) (n b k : ℤ) :
    barStarts (t - k * T) T n (b + k) = barStarts t T n b := by
  ext x
  simp only [barStarts, Set.mem_ofPred_eq, beatTime]
  constructor <;> rintro ⟨m, rfl⟩ <;> exact ⟨m, by push_cast; ring⟩

/-- A bar start counted a whole number of bars further is the same bar grid. -/
theorem barStarts_add (t T : ℝ) (n b j : ℤ) :
    barStarts t T n (b + n * j) = barStarts t T n b := by
  ext x
  simp only [barStarts, Set.mem_ofPred_eq]
  constructor
  · rintro ⟨m, rfl⟩
    exact ⟨j + m, by congr 1; ring⟩
  · rintro ⟨m, rfl⟩
    exact ⟨m - j, by congr 1; ring⟩

/-- Only the bar start modulo the bar matters. -/
theorem barStarts_emod (t T : ℝ) (n b : ℤ) :
    barStarts t T n (b % n) = barStarts t T n b := by
  conv_rhs => rw [← Int.emod_add_mul_ediv b n]
  exact (barStarts_add t T n (b % n) (b / n)).symm

/-- **One form, same grid** (`analysis:GRID-CANONICAL`): first beat `t − k·T` and bar start
`(b + k) mod n` describe the same beats and bar starts as `t` and `b`. -/
theorem canonical (t T : ℝ) (n b k : ℤ) :
    beats (t - k * T) T = beats t T ∧
      barStarts (t - k * T) T n ((b + k) % n) = barStarts t T n b :=
  ⟨beats_shift t T k, by rw [barStarts_emod, barStarts_shift]⟩

/-- Carried back by `⌊t / T⌋` beats, the first beat lies in `[0, T)`. -/
theorem canonical_range (t T : ℝ) (hT : 0 < T) :
    0 ≤ t - ⌊t / T⌋ * T ∧ t - ⌊t / T⌋ * T < T :=
  ⟨Int.sub_floor_div_mul_nonneg t hT, Int.sub_floor_div_mul_lt t hT⟩

/-- **Scaling the tempo** (`analysis:GRID-SCALE`): the grid through the same bar start `a` at
`p / q` times the tempo (`p / q` in lowest terms) contains beat `j` of the old grid, counted
from `a`, exactly when `q` divides `j`. -/
theorem scale_keeps (a T : ℝ) (hT : 0 < T) (p q : ℕ) (hp : 0 < p) (hpq : Nat.Coprime p q)
    (j : ℤ) : (∃ i : ℤ, beatTime a (T * q / p) i = beatTime a T j) ↔ (q : ℤ) ∣ j := by
  have hp' : (p : ℝ) ≠ 0 := by positivity
  simp only [beatTime]
  constructor
  · rintro ⟨i, hi⟩
    have e : ((i : ℝ) * q / p) * T = (j : ℝ) * T := by linear_combination hi
    have e3 : (i : ℝ) * q / p = j := mul_right_cancel₀ hT.ne' e
    rw [div_eq_iff hp'] at e3
    have e5 : i * (q : ℤ) = j * p := by exact_mod_cast e3
    have hc : IsCoprime (q : ℤ) (p : ℤ) := Nat.isCoprime_iff_coprime.mpr hpq.symm
    exact hc.dvd_of_dvd_mul_right (Dvd.intro_left i e5)
  · rintro ⟨m, rfl⟩
    refine ⟨p * m, ?_⟩
    push_cast
    field_simp

/-- Halving the tempo keeps every second beat from the bar start, and no other. -/
theorem halve_keeps (a T : ℝ) (hT : 0 < T) (j : ℤ) :
    (∃ i : ℤ, beatTime a (T * 2) i = beatTime a T j) ↔ 2 ∣ j := by
  have h := scale_keeps a T hT 1 2 one_pos (Nat.coprime_one_left 2) j
  simpa using h

/-- Doubling the tempo keeps every beat. -/
theorem double_keeps (a T : ℝ) (hT : 0 < T) (j : ℤ) :
    ∃ i : ℤ, beatTime a (T / 2) i = beatTime a T j := by
  have h := (scale_keeps a T hT 2 1 two_pos (Nat.coprime_one_right 2) j).mpr (one_dvd j)
  simpa using h

/-- Scaling by `p / q` and then by `q / p` gives back the period. -/
theorem scale_inverse (T : ℝ) (p q : ℕ) (hp : 0 < p) (hq : 0 < q) :
    T * q / p * p / q = T := by
  have hp' : (p : ℝ) ≠ 0 := by positivity
  have hq' : (q : ℝ) ≠ 0 := by positivity
  field_simp

end TrackAnalysis
