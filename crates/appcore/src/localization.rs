//! Language selection shared by applications. Presentation strings belong in each app.

/// The supported system interface languages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    English,
    Japanese,
}

impl Language {
    /// Interpret an existing Settings value or a language tag.
    pub fn from_preference(value: &str) -> Self {
        let value = value.trim();
        let primary = value.split(['-', '_', '.', '@']).next().unwrap_or_default();
        if value.eq_ignore_ascii_case("Japanese") || primary.eq_ignore_ascii_case("ja") {
            Self::Japanese
        } else {
            Self::English
        }
    }

    /// Read the saved system language, or the locale of a desktop preview.
    pub fn current() -> Self {
        #[cfg(target_os = "mochios")]
        {
            use std::io::Read;
            const MAX_SETTINGS_BYTES: u64 = 16 * 1024;
            let mut config = String::new();
            if let Ok(file) = std::fs::File::open("/var/config/general/settings.conf")
                && file.take(MAX_SETTINGS_BYTES + 1).read_to_string(&mut config).is_ok()
                && config.len() as u64 <= MAX_SETTINGS_BYTES
                && let Some(language) = configured_language(&config)
            {
                return language;
            }
            Self::Japanese
        }
        #[cfg(not(target_os = "mochios"))]
        {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|key| std::env::var(key).ok())
                .find(|value| !value.trim().is_empty())
                .map_or(Self::English, |value| Self::from_preference(&value))
        }
    }

    /// Select the app's copy in the current interface language.
    pub const fn text<'a>(self, english: &'a str, japanese: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::Japanese => japanese,
        }
    }
}

#[cfg(any(test, target_os = "mochios"))]
fn configured_language(config: &str) -> Option<Language> {
    config.lines().rev().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "language" && !value.trim().is_empty())
            .then(|| Language::from_preference(value))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_settings_values_and_preview_locale_tags() {
        for value in ["Japanese", " ja ", "JA-jp", "ja_JP.UTF-8", "ja@variant"] {
            assert_eq!(Language::from_preference(value), Language::Japanese);
        }
        for value in ["English", "en-US", "C.UTF-8", "japanese-unknown", ""] {
            assert_eq!(Language::from_preference(value), Language::English);
        }
        assert_eq!(configured_language("region=Japan
language=ja-JP
"), Some(Language::Japanese));
        assert_eq!(configured_language("language=ja
language=English
"), Some(Language::English));
        assert_eq!(configured_language("region=Japan
language=
"), None);
    }
}
