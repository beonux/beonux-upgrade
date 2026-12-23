/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Formal verification of dotted numeric version ordering (`compare_versions`)
  used by `beonux-ctl` and `systemd-sysupdate` (0.0.1 -> 0.0.999 -> 0.1.0).
-/

namespace BeonuxProofs

/-- Compare two natural numbers into Lean's `Ordering`. -/
def cmpNat (a b : Nat) : Ordering :=
  if a < b then Ordering.lt
  else if b < a then Ordering.gt
  else Ordering.eq

/-- Lexicographic dotted version comparison with zero-padding on shorter lists. -/
def cmpVersion : List Nat → List Nat → Ordering
  | [], [] => Ordering.eq
  | a :: as, [] =>
    match cmpNat a 0 with
    | Ordering.eq => cmpVersion as []
    | o => o
  | [], b :: bs =>
    match cmpNat 0 b with
    | Ordering.eq => cmpVersion [] bs
    | o => o
  | a :: as, b :: bs =>
    match cmpNat a b with
    | Ordering.eq => cmpVersion as bs
    | o => o

/-- `cmpNat` is reflexive. -/
theorem cmpNat_refl (a : Nat) : cmpNat a a = Ordering.eq := by
  simp [cmpNat]

/-- `cmpNat` is antisymmetric under `Ordering.swap`. -/
theorem cmpNat_swap (a b : Nat) : cmpNat a b = (cmpNat b a).swap := by
  by_cases h1 : a < b <;> by_cases h2 : b < a <;> simp [cmpNat, Ordering.swap, h1, h2] <;> omega

/-- `cmpVersion` is reflexive for all version vectors. -/
theorem cmpVersion_refl : ∀ v : List Nat, cmpVersion v v = Ordering.eq
  | [] => by simp [cmpVersion]
  | a :: as => by
    simp [cmpVersion, cmpNat_refl, cmpVersion_refl as]

/-- Patch increment strictly increases version order (`0.0.1 < 0.0.2`). -/
theorem version_patch_increment : cmpVersion [0, 0, 1] [0, 0, 2] = Ordering.lt := by
  simp [cmpVersion, cmpNat]

/-- Minor rollover preserves monotonic order (`0.0.999 < 0.1.0`). -/
theorem version_minor_rollover : cmpVersion [0, 0, 999] [0, 1, 0] = Ordering.lt := by
  simp [cmpVersion, cmpNat]

/-- Major rollover preserves monotonic order (`0.999.999 < 1.0.0`). -/
theorem version_major_rollover : cmpVersion [0, 999, 999] [1, 0, 0] = Ordering.lt := by
  simp [cmpVersion, cmpNat]

/-- Trailing zero segments are equivalent (`1.0 == 1.0.0`). -/
theorem version_trailing_zero_equiv : cmpVersion [1, 0] [1, 0, 0] = Ordering.eq := by
  simp [cmpVersion, cmpNat]

end BeonuxProofs
