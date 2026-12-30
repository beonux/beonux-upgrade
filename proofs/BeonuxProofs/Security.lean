/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Formal security proofs for beonux:
  1. Fail-safe A/B boot slot blessing & automatic rollback (`beonux-health.service`)
  2. SHA256SUMS manifest digest & path-traversal safety (`parse_sha256sums`)
  3. First-boot POSIX account validation preventing `/etc/passwd` injection
-/

namespace BeonuxProofs

/-! ### 1. Fail-Safe A/B Boot Slot & Rollback State Machine -/

/-- The two immutable `/usr` EROFS + dm-verity slots. -/
inductive BootSlot where
  | slotA
  | slotB
  deriving DecidableEq, Repr

/-- Return the alternate idle slot. -/
def BootSlot.other : BootSlot → BootSlot
  | .slotA => .slotB
  | .slotB => .slotA

/-- What `beonux-upgrade health` sees before `systemd-bless-boot.service` runs:
the facts of `has_passed_trial` in beonux-decisions, which decides. -/
structure BootHealth where
  /-- Whether systemd said which services failed. -/
  failuresKnown : Bool
  failedServices : Nat
  /-- Whether greetd, the sign-in screen, is running. -/
  loginRunning : Bool
  /-- Whole seconds since the sign-in screen last started. -/
  loginSeconds : Nat
  deriving DecidableEq, Repr

/-- A boot is healthy iff the list of failed services was read and is empty, and
the sign-in screen has run for ten seconds. Nobody has signed in yet, so the
desktop is not part of it. -/
def BootHealth.isHealthy (h : BootHealth) : Bool :=
  (h.failuresKnown && (h.failedServices == 0)) &&
    (h.loginRunning && decide (10 ≤ h.loginSeconds))

/-- The answer is yes for these four facts together, and for nothing less. -/
theorem healthy_iff (h : BootHealth) :
    h.isHealthy = true ↔
      h.failuresKnown = true ∧ h.failedServices = 0 ∧
        h.loginRunning = true ∧ 10 ≤ h.loginSeconds := by
  simp [BootHealth.isHealthy, and_assoc]

/-- Runtime state of the A/B boot counter. -/
structure BootState where
  active : BootSlot
  blessed : BootSlot
  triesLeft : Nat
  deriving DecidableEq, Repr

/-- Stage an atomic update into the idle slot with `tries` boot attempts. -/
def BootState.stageUpdate (s : BootState) (tries : Nat) : BootState :=
  { active := s.blessed.other, blessed := s.blessed, triesLeft := tries }

/-- Advance one boot attempt according to `beonux-health.service`. -/
def BootState.stepBoot (s : BootState) (h : BootHealth) : BootState :=
  if h.isHealthy then
    { active := s.active, blessed := s.active, triesLeft := 0 }
  else if s.triesLeft > 1 then
    { active := s.active, blessed := s.blessed, triesLeft := s.triesLeft - 1 }
  else
    { active := s.blessed, blessed := s.blessed, triesLeft := 0 }

/-- Switching slots twice returns to the original slot. -/
theorem bootSlot_other_involution (s : BootSlot) : s.other.other = s := by
  cases s <;> rfl

/-- The idle slot is always distinct from the active slot. -/
theorem bootSlot_other_distinct (s : BootSlot) : s.other ≠ s := by
  cases s <;> decide

/-- Staging an update never alters the last known-good blessed slot. -/
theorem stageUpdate_preserves_blessed (s : BootState) (n : Nat) :
    (s.stageUpdate n).blessed = s.blessed := rfl

/-- An unhealthy boot can NEVER overwrite the blessed slot. -/
theorem unhealthy_never_changes_blessed (s : BootState) (h : BootHealth)
    (hu : h.isHealthy = false) :
    (s.stepBoot h).blessed = s.blessed := by
  unfold BootState.stepBoot
  simp [hu]
  split <;> rfl

/-- Exhausting boot attempts deterministically rolls back to the blessed slot. -/
theorem exhausted_tries_rolls_back (s : BootState) (h : BootHealth)
    (hu : h.isHealthy = false) (ht : s.triesLeft ≤ 1) :
    (s.stepBoot h).active = s.blessed := by
  unfold BootState.stepBoot
  have hnot : ¬ (s.triesLeft > 1) := by omega
  simp [hu, hnot]

/-- Any failed systemd unit prevents blessing. -/
theorem failed_unit_blocks_blessing (s : BootState) (h : BootHealth)
    (hf : h.failedServices ≠ 0) : (s.stepBoot h).blessed = s.blessed := by
  apply unhealthy_never_changes_blessed
  simp [BootHealth.isHealthy, hf]

/-- When systemd does not answer, nothing is blessed. -/
theorem silent_systemd_blocks_blessing (s : BootState) (h : BootHealth)
    (hk : h.failuresKnown = false) : (s.stepBoot h).blessed = s.blessed := by
  apply unhealthy_never_changes_blessed
  simp [BootHealth.isHealthy, hk]

/-- A sign-in screen that is not running prevents blessing. -/
theorem missing_login_blocks_blessing (s : BootState) (h : BootHealth)
    (hl : h.loginRunning = false) : (s.stepBoot h).blessed = s.blessed := by
  apply unhealthy_never_changes_blessed
  simp [BootHealth.isHealthy, hl]

/-- A sign-in screen that restarts before its tenth second prevents blessing. -/
theorem restarting_login_blocks_blessing (s : BootState) (h : BootHealth)
    (hl : ¬ 10 ≤ h.loginSeconds) : (s.stepBoot h).blessed = s.blessed := by
  apply unhealthy_never_changes_blessed
  simp [BootHealth.isHealthy, hl]

/-- A completely healthy boot promotes the active slot to blessed. -/
theorem healthy_boot_blesses_active (s : BootState) (h : BootHealth)
    (hok : h.isHealthy = true) :
    (s.stepBoot h).blessed = s.active := by
  unfold BootState.stepBoot
  simp [hok]

/-! ### 2. SHA256SUMS Manifest Digest & Path-Traversal Safety -/

/-- ASCII hexadecimal digit predicate. -/
def isAsciiHex (c : Char) : Bool :=
  ('0' ≤ c && c ≤ '9') || ('a' ≤ c && c ≤ 'f') || ('A' ≤ c && c ≤ 'F')

/-- Recursive check that all characters satisfy `isAsciiHex`. -/
def allHex : List Char → Bool
  | [] => true
  | c :: rest => isAsciiHex c && allHex rest

/-- Valid SHA-256 digest: exact length 64 over ASCII hexadecimal characters. -/
def isValidSha256 (cs : List Char) : Bool :=
  (cs.length == 64) && allHex cs

/-- Forbidden filename characters: directory separators and ASCII control bytes. -/
def isForbiddenPathChar (c : Char) : Bool :=
  c == '/' || c == '\\' || c.toNat < 32 || c.toNat == 127

/-- Recursive check that no character in a filename is forbidden. -/
def noForbiddenChars : List Char → Bool
  | [] => true
  | c :: rest => !isForbiddenPathChar c && noForbiddenChars rest

/-- Detect any parent-directory traversal sequence (`..`). -/
def hasDotDot : List Char → Bool
  | '.' :: '.' :: _ => true
  | _ :: rest => hasDotDot rest
  | [] => false

/-- Safe single-component manifest filename predicate. -/
def isSafeFilename (cs : List Char) : Bool :=
  !cs.isEmpty && noForbiddenChars cs && !hasDotDot cs

/-- Every accepted SHA-256 digest has exact length 64. -/
theorem valid_sha256_exact_length (cs : List Char) (h : isValidSha256 cs = true) :
    cs.length = 64 := by
  unfold isValidSha256 at h
  simp only [Bool.and_eq_true, beq_iff_eq] at h
  exact h.1

/-- Structural soundness of `noForbiddenChars`. -/
theorem noForbiddenChars_sound : ∀ (cs : List Char) (c : Char),
    noForbiddenChars cs = true → c ∈ cs → isForbiddenPathChar c = false
  | [], _, _, hmem => nomatch hmem
  | _ :: rest, c, h, hmem => by
    simp only [noForbiddenChars, Bool.and_eq_true, Bool.not_eq_true'] at h
    cases hmem with
    | head => exact h.1
    | tail _ htail => exact noForbiddenChars_sound rest c h.2 htail

/-- No accepted manifest filename can contain a forward slash (`/`). -/
theorem safe_filename_no_slash (cs : List Char) (h : isSafeFilename cs = true) :
    '/' ∉ cs := by
  intro hmem
  unfold isSafeFilename at h
  simp only [Bool.and_eq_true] at h
  have hchar := noForbiddenChars_sound cs '/' h.1.2 hmem
  simp [isForbiddenPathChar] at hchar

/-- No accepted manifest filename can contain a backslash (`\`). -/
theorem safe_filename_no_backslash (cs : List Char) (h : isSafeFilename cs = true) :
    '\\' ∉ cs := by
  intro hmem
  unfold isSafeFilename at h
  simp only [Bool.and_eq_true] at h
  have hchar := noForbiddenChars_sound cs '\\' h.1.2 hmem
  simp [isForbiddenPathChar] at hchar

/-- No accepted manifest filename can contain parent traversal (`..`). -/
theorem safe_filename_no_dotdot (cs : List Char) (h : isSafeFilename cs = true) :
    hasDotDot cs = false := by
  unfold isSafeFilename at h
  simp only [Bool.and_eq_true, Bool.not_eq_true'] at h
  exact h.2

/-! ### 3. POSIX Account Name Validation Safety -/

/-- Lower-case ASCII letter predicate (`a`..`z`). -/
def isAsciiLower (c : Char) : Bool :=
  'a' ≤ c && c ≤ 'z'

/-- Allowed subsequent account-name character (`[a-z0-9_-]`). -/
def isAccountTailChar (c : Char) : Bool :=
  isAsciiLower c || ('0' ≤ c && c ≤ '9') || c == '_' || c == '-'

/-- Recursive check over tail characters of an account name. -/
def allAccountTail : List Char → Bool
  | [] => true
  | c :: rest => isAccountTailChar c && allAccountTail rest

/-- Valid POSIX account name (`^[a-z][a-z0-9_-]{0,31}$`). -/
def isValidAccountName : List Char → Bool
  | [] => false
  | first :: rest => isAsciiLower first && (rest.length ≤ 31) && allAccountTail rest

/-- Structural soundness of `allAccountTail`. -/
theorem allAccountTail_sound : ∀ (cs : List Char) (c : Char),
    allAccountTail cs = true → c ∈ cs → isAccountTailChar c = true
  | [], _, _, hmem => nomatch hmem
  | _ :: rest, c, h, hmem => by
    simp only [allAccountTail, Bool.and_eq_true] at h
    cases hmem with
    | head => exact h.1
    | tail _ htail => exact allAccountTail_sound rest c h.2 htail

/-- No valid account name can contain `:` (preventing `/etc/passwd` field injection). -/
theorem valid_account_no_colon (cs : List Char) (h : isValidAccountName cs = true) :
    ':' ∉ cs := by
  intro hmem
  cases cs with
  | nil => simp [isValidAccountName] at h
  | cons first rest =>
    simp only [isValidAccountName, Bool.and_eq_true] at h
    cases hmem with
    | head =>
      have hbad : isAsciiLower ':' = false := by decide
      rw [hbad] at h
      exact Bool.false_ne_true h.1.1
    | tail _ htail =>
      have ht := allAccountTail_sound rest ':' h.2 htail
      have hbad : isAccountTailChar ':' = false := by decide
      rw [hbad] at ht
      exact Bool.false_ne_true ht

end BeonuxProofs
