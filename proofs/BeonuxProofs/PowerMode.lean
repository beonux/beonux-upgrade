/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Formal verification of the AMD P-State EPP PowerMode state machine in
  `cli/beonux-ctl/src/lib.rs`.
-/

namespace BeonuxProofs

/-- The three supported AMD P-State EPP power modes. -/
inductive PowerMode where
  | saver
  | balanced
  | performance
  deriving DecidableEq, Repr

/-- Cycle to the next power profile: Saver -> Balanced -> Performance -> Saver. -/
def PowerMode.next : PowerMode → PowerMode
  | .saver => .balanced
  | .balanced => .performance
  | .performance => .saver

/-- Map each power mode to its Linux kernel AMD P-State EPP hint. -/
def PowerMode.eppHint : PowerMode → String
  | .saver => "power"
  | .balanced => "balance_performance"
  | .performance => "performance"

/-- Cycling three times returns to the exact starting power mode. -/
theorem powerMode_next_cycle_three (m : PowerMode) : m.next.next.next = m := by
  cases m <;> rfl

/-- Cycling always advances to a distinct mode (no fixed point). -/
theorem powerMode_next_no_fixed_point (m : PowerMode) : m.next ≠ m := by
  cases m <;> decide

/-- `PowerMode.next` is injective (and therefore bijective on the 3-element set). -/
theorem powerMode_next_injective (a b : PowerMode) (h : a.next = b.next) : a = b := by
  cases a <;> cases b <;> simp [PowerMode.next] at h ⊢

/-- Every power mode produces a non-empty kernel EPP hint. -/
theorem powerMode_eppHint_nonempty (m : PowerMode) : m.eppHint ≠ "" := by
  cases m <;> decide

/-- Distinct power modes map to distinct AMD P-State EPP kernel hints. -/
theorem powerMode_eppHint_injective (a b : PowerMode) (h : a.eppHint = b.eppHint) : a = b := by
  cases a <;> cases b <;> simp [PowerMode.eppHint] at h ⊢

end BeonuxProofs
