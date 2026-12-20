//! Zero-dependency internationalization (i18n) catalogs for `beonux-upgrade`.
//!
//! Supports six locales with `en-GB` as default:
//! `en-GB`, `en-US`, `fr-FR`, `de-DE`, `es-ES`, and `ja-JP`.

/// Supported display locales for `beonux-upgrade`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    /// English (United Kingdom) — default.
    EnGb,
    /// English (United States).
    EnUs,
    /// French (France).
    FrFr,
    /// German (Germany).
    DeDe,
    /// Spanish (Spain).
    EsEs,
    /// Japanese (Japan).
    JaJp,
}

impl Locale {
    /// All six supported locales in canonical order.
    pub const ALL: [Locale; 6] = [
        Self::EnGb,
        Self::EnUs,
        Self::FrFr,
        Self::DeDe,
        Self::EsEs,
        Self::JaJp,
    ];

    /// BCP-47 language tag.
    pub const fn code(self) -> &'static str {
        match self {
            Self::EnGb => "en-GB",
            Self::EnUs => "en-US",
            Self::FrFr => "fr-FR",
            Self::DeDe => "de-DE",
            Self::EsEs => "es-ES",
            Self::JaJp => "ja-JP",
        }
    }

    /// POSIX UTF-8 locale name.
    pub const fn posix(self) -> &'static str {
        match self {
            Self::EnGb => "en_GB.UTF-8",
            Self::EnUs => "en_US.UTF-8",
            Self::FrFr => "fr_FR.UTF-8",
            Self::DeDe => "de_DE.UTF-8",
            Self::EsEs => "es_ES.UTF-8",
            Self::JaJp => "ja_JP.UTF-8",
        }
    }

    /// Parse a BCP-47 tag, POSIX locale, or short language code.
    pub fn parse(input: &str) -> Option<Self> {
        let base = input
            .trim()
            .split(['.', '@'])
            .next()
            .unwrap_or("")
            .replace('_', "-")
            .to_ascii_lowercase();
        match base.as_str() {
            "en" | "en-gb" => Some(Self::EnGb),
            "en-us" => Some(Self::EnUs),
            "fr" | "fr-fr" => Some(Self::FrFr),
            "de" | "de-de" => Some(Self::DeDe),
            "es" | "es-es" => Some(Self::EsEs),
            "ja" | "ja-jp" => Some(Self::JaJp),
            _ => None,
        }
    }

    /// Resolve locale from environment candidates, defaulting to `en-GB`.
    pub fn from_env_vars(candidates: &[Option<&str>]) -> Self {
        for cand in candidates.iter().flatten() {
            if let Some(loc) = Self::parse(cand) {
                return loc;
            }
        }
        Self::EnGb
    }
}

/// Exhaustive localized message keys for `beonux-upgrade`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageKey {
    /// Status summary banner.
    StatusHeader,
    /// Checking for atomic A/B update (`{0}` channel).
    CheckingUpdates,
    /// Update available (`{0}` current, `{1}` target).
    UpdateAvailable,
    /// Already up to date (`{0}` version).
    AlreadyUpToDate,
    /// Boot health verified and blessed.
    HealthPassed,
    /// Boot health failed (`{0}` failed check count).
    HealthFailed,
    /// Rolling back to blessed slot (`{0}` slot filename).
    RollingBack,
    /// Recovery partition verified (`{0}` version).
    RecoveryVerified,
    /// Checksum mismatch error (`{0}` filename).
    ErrChecksumMismatch,
    /// No rollback slot available error.
    ErrNoRollbackSlot,
}

impl MessageKey {
    /// All message keys in canonical order.
    pub const ALL: [MessageKey; 10] = [
        Self::StatusHeader,
        Self::CheckingUpdates,
        Self::UpdateAvailable,
        Self::AlreadyUpToDate,
        Self::HealthPassed,
        Self::HealthFailed,
        Self::RollingBack,
        Self::RecoveryVerified,
        Self::ErrChecksumMismatch,
        Self::ErrNoRollbackSlot,
    ];
}

/// Return the localized template for `(locale, key)`.
pub const fn translate(locale: Locale, key: MessageKey) -> &'static str {
    match (locale, key) {
        (Locale::EnGb, MessageKey::StatusHeader) | (Locale::EnUs, MessageKey::StatusHeader) => {
            "=== beonux A/B Upgrade Status ==="
        },
        (Locale::FrFr, MessageKey::StatusHeader) => "=== État des mises à jour A/B beonux ===",
        (Locale::DeDe, MessageKey::StatusHeader) => "=== beonux A/B-Aktualisierungsstatus ===",
        (Locale::EsEs, MessageKey::StatusHeader) => {
            "=== Estado de actualizaciones A/B de beonux ==="
        },
        (Locale::JaJp, MessageKey::StatusHeader) => "=== beonux A/B アップグレード状態 ===",

        (Locale::EnGb, MessageKey::CheckingUpdates)
        | (Locale::EnUs, MessageKey::CheckingUpdates) => {
            "Checking {0} channel for atomic updates..."
        },
        (Locale::FrFr, MessageKey::CheckingUpdates) => {
            "Vérification du canal {0} pour les mises à jour atomiques..."
        },
        (Locale::DeDe, MessageKey::CheckingUpdates) => {
            "Prüfe Kanal {0} auf atomare Aktualisierungen..."
        },
        (Locale::EsEs, MessageKey::CheckingUpdates) => {
            "Comprobando el canal {0} en busca de actualizaciones atómicas..."
        },
        (Locale::JaJp, MessageKey::CheckingUpdates) => {
            "チャネル {0} のアトミック更新を確認しています..."
        },

        (Locale::EnGb, MessageKey::UpdateAvailable)
        | (Locale::EnUs, MessageKey::UpdateAvailable) => "Update available: {0} -> {1}",
        (Locale::FrFr, MessageKey::UpdateAvailable) => "Mise à jour disponible : {0} -> {1}",
        (Locale::DeDe, MessageKey::UpdateAvailable) => "Aktualisierung verfügbar: {0} -> {1}",
        (Locale::EsEs, MessageKey::UpdateAvailable) => "Actualización disponible: {0} -> {1}",
        (Locale::JaJp, MessageKey::UpdateAvailable) => "利用可能な更新: {0} -> {1}",

        (Locale::EnGb, MessageKey::AlreadyUpToDate)
        | (Locale::EnUs, MessageKey::AlreadyUpToDate) => "beonux {0} is already up to date.",
        (Locale::FrFr, MessageKey::AlreadyUpToDate) => "beonux {0} est déjà à jour.",
        (Locale::DeDe, MessageKey::AlreadyUpToDate) => "beonux {0} ist bereits aktuell.",
        (Locale::EsEs, MessageKey::AlreadyUpToDate) => "beonux {0} ya está actualizado.",
        (Locale::JaJp, MessageKey::AlreadyUpToDate) => "beonux {0} は最新です。",

        (Locale::EnGb, MessageKey::HealthPassed) | (Locale::EnUs, MessageKey::HealthPassed) => {
            "Boot health checks passed; slot blessed."
        },
        (Locale::FrFr, MessageKey::HealthPassed) => {
            "Contrôles de démarrage réussis ; emplacement validé."
        },
        (Locale::DeDe, MessageKey::HealthPassed) => "Startprüfungen bestanden; Slot freigegeben.",
        (Locale::EsEs, MessageKey::HealthPassed) => {
            "Comprobaciones de arranque superadas; ranura validada."
        },
        (Locale::JaJp, MessageKey::HealthPassed) => {
            "起動ヘルスチェックに合格しました。スロットを承認しました。"
        },

        (Locale::EnGb, MessageKey::HealthFailed) | (Locale::EnUs, MessageKey::HealthFailed) => {
            "Boot health failed ({0} failed checks); slot not blessed."
        },
        (Locale::FrFr, MessageKey::HealthFailed) => {
            "Échec du démarrage ({0} contrôle(s) en échec) ; emplacement non validé."
        },
        (Locale::DeDe, MessageKey::HealthFailed) => {
            "Startprüfung fehlgeschlagen ({0} Fehler); Slot nicht freigegeben."
        },
        (Locale::EsEs, MessageKey::HealthFailed) => {
            "Fallo de arranque ({0} comprobaciones fallidas); ranura no validada."
        },
        (Locale::JaJp, MessageKey::HealthFailed) => {
            "起動ヘルスチェック失敗 ({0} 件)。スロットは承認されませんでした。"
        },

        (Locale::EnGb, MessageKey::RollingBack) | (Locale::EnUs, MessageKey::RollingBack) => {
            "Rolling back to known-good slot {0}."
        },
        (Locale::FrFr, MessageKey::RollingBack) => "Restauration de l'emplacement valide {0}.",
        (Locale::DeDe, MessageKey::RollingBack) => "Rollback auf funktionierenden Slot {0}.",
        (Locale::EsEs, MessageKey::RollingBack) => "Revirtiendo a la ranura estable {0}.",
        (Locale::JaJp, MessageKey::RollingBack) => "正常なスロット {0} にロールバックしています。",

        (Locale::EnGb, MessageKey::RecoveryVerified)
        | (Locale::EnUs, MessageKey::RecoveryVerified) => {
            "Recovery partition verified (version {0})."
        },
        (Locale::FrFr, MessageKey::RecoveryVerified) => {
            "Partition de récupération vérifiée (version {0})."
        },
        (Locale::DeDe, MessageKey::RecoveryVerified) => {
            "Wiederherstellungspartition verifiziert (Version {0})."
        },
        (Locale::EsEs, MessageKey::RecoveryVerified) => {
            "Partición de recuperación verificada (versión {0})."
        },
        (Locale::JaJp, MessageKey::RecoveryVerified) => {
            "リカバリパーティションを検証しました (バージョン {0})。"
        },

        (Locale::EnGb, MessageKey::ErrChecksumMismatch)
        | (Locale::EnUs, MessageKey::ErrChecksumMismatch) => "SHA-256 verification failed for {0}.",
        (Locale::FrFr, MessageKey::ErrChecksumMismatch) => {
            "Échec de la vérification SHA-256 pour {0}."
        },
        (Locale::DeDe, MessageKey::ErrChecksumMismatch) => {
            "SHA-256-Prüfung für {0} fehlgeschlagen."
        },
        (Locale::EsEs, MessageKey::ErrChecksumMismatch) => {
            "Error de verificación SHA-256 para {0}."
        },
        (Locale::JaJp, MessageKey::ErrChecksumMismatch) => "{0} の SHA-256 検証に失敗しました。",

        (Locale::EnGb, MessageKey::ErrNoRollbackSlot)
        | (Locale::EnUs, MessageKey::ErrNoRollbackSlot) => {
            "No previous blessed A/B slot is available for rollback."
        },
        (Locale::FrFr, MessageKey::ErrNoRollbackSlot) => {
            "Aucun emplacement A/B validé précédent n'est disponible."
        },
        (Locale::DeDe, MessageKey::ErrNoRollbackSlot) => {
            "Kein vorheriger freigegebener A/B-Slot für Rollback verfügbar."
        },
        (Locale::EsEs, MessageKey::ErrNoRollbackSlot) => {
            "No hay ninguna ranura A/B validada anterior disponible."
        },
        (Locale::JaJp, MessageKey::ErrNoRollbackSlot) => {
            "ロールバック可能な承認済み A/B スロットがありません。"
        },
    }
}

/// Format a localized template with positional `{0}`, `{1}` placeholders.
pub fn format_message(locale: Locale, key: MessageKey, args: &[&str]) -> String {
    let mut out = translate(locale, key).to_string();
    for (i, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), arg);
    }
    out
}

/// Extract sorted unique placeholder indices from a template string.
pub fn extract_placeholders(template: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let b = template.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'{' {
            let start = i + 1;
            let mut end = start;
            while end < b.len() && b[end].is_ascii_digit() {
                end += 1;
            }
            if end > start && end < b.len() && b[end] == b'}' {
                if let Ok(n) = template[start..end].parse::<usize>() {
                    if !out.contains(&n) {
                        out.push(n);
                    }
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out.sort_unstable();
    out
}
