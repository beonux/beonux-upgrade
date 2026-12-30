/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Formal completeness proofs for beonux's six-locale i18n catalog
  (`en-GB`, `en-US`, `fr-FR`, `de-DE`, `es-ES`, `ja-JP`).
-/

namespace BeonuxProofs

/-- The six supported beonux locales. -/
inductive Locale where
  | enGB
  | enUS
  | frFR
  | deDE
  | esES
  | jaJP
  deriving DecidableEq, Repr

/-- BCP-47 code for each supported locale. -/
def Locale.code : Locale → String
  | .enGB => "en-GB"
  | .enUS => "en-US"
  | .frFR => "fr-FR"
  | .deDE => "de-DE"
  | .esES => "es-ES"
  | .jaJP => "ja-JP"

/-- POSIX UTF-8 locale identifier for each supported locale. -/
def Locale.posix : Locale → String
  | .enGB => "en_GB.UTF-8"
  | .enUS => "en_US.UTF-8"
  | .frFR => "fr_FR.UTF-8"
  | .deDE => "de_DE.UTF-8"
  | .esES => "es_ES.UTF-8"
  | .jaJP => "ja_JP.UTF-8"

/-- Every locale has a non-empty BCP-47 code. -/
theorem locale_code_nonempty (l : Locale) : l.code ≠ "" := by
  cases l <;> decide

/-- Every locale has a non-empty POSIX identifier. -/
theorem locale_posix_nonempty (l : Locale) : l.posix ≠ "" := by
  cases l <;> decide

/-- Distinct locales have distinct BCP-47 codes. -/
theorem locale_code_injective (a b : Locale) (h : a.code = b.code) : a = b := by
  cases a <;> cases b <;> simp [Locale.code] at h ⊢

/-- Distinct locales have distinct POSIX UTF-8 identifiers. -/
theorem locale_posix_injective (a b : Locale) (h : a.posix = b.posix) : a = b := by
  cases a <;> cases b <;> simp [Locale.posix] at h ⊢

end BeonuxProofs
