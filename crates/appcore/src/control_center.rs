//! Declarative cards rendered inside the system Control Center.
//!
//! Applications publish data, not executable UI code, so a faulty provider
//! cannot crash Binder. Binder renders every card with the standard ViewKit
//! controls and applies the user's ordering and visibility preferences.

use crate::localization::Language;
use crate::{Error, Result};

#[allow(unused)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkState {
    Unavailable,
    Disabled,
    Disconnected,
    Connecting,

    Connected {
        network_name: Option<String>,
        signal_strength: Option<u8>,
        interface: Option<String>,
        address: Option<String>,
    },
}

impl Default for NetworkState {
    fn default() -> Self {
        Self::Unavailable
    }
}

impl NetworkState {
    pub fn available(&self) -> bool {
        !matches!(self, Self::Unavailable)
    }

    pub fn enabled(&self) -> bool {
        !matches!(self, Self::Unavailable | Self::Disabled)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatteryState {
    pub available: bool,
    pub charging: bool,
    pub percentage: u8,
}

impl NetworkState {
    pub fn details(&self, language: Language) -> (&str, [(&str, &str); 3]) {
        let (status, network_name, interface, address) = match self {
            NetworkState::Unavailable => (
                language.text("Unavailable", "利用できません"),
                "—",
                "—",
                "—",
            ),
            NetworkState::Disabled => (language.text("Off", "オフ"), "—", "—", "—"),
            NetworkState::Disconnected => (language.text("Not connected", "未接続"), "—", "—", "—"),
            NetworkState::Connecting => (language.text("Connecting…", "接続中…"), "—", "—", "—"),
            NetworkState::Connected {
                network_name,
                interface,
                address,
                ..
            } => (
                language.text("Connected", "接続済み"),
                network_name
                    .as_deref()
                    .unwrap_or_else(|| language.text("Connected network", "接続先のネットワーク")),
                interface.as_deref().unwrap_or("—"),
                address.as_deref().unwrap_or("—"),
            ),
        };
        let details = [
            (language.text("Network", "ネットワーク"), network_name),
            (language.text("Interface", "インターフェース"), interface),
            (language.text("IP address", "IP アドレス"), address),
        ];

        (status, details)
    }

    #[cfg(target_os = "mochios")]
    pub fn read() -> Self {
        use mochi_user_platform::mboot_wifi;

        let Ok(status) = mboot_wifi::status() else {
            return Self::Unavailable;
        };
        if !status.available {
            return Self::Unavailable;
        }
        if !status.enabled {
            return Self::Disabled;
        }
        if !status.connected {
            return Self::Disconnected;
        }
        Self::Connected {
            network_name: (!status.ssid.is_empty()).then_some(status.ssid),
            signal_strength: None,
            interface: (!status.interface.is_empty()).then_some(status.interface),
            address: (!status.address.is_empty()).then_some(status.address),
        }
    }

    #[cfg(target_os = "mochios")]
    pub fn request_enabled(enabled: bool) -> Result<()> {
        mochi_user_platform::mboot_wifi::set_enabled(enabled).map_err(|_| Error::System(5))
    }
}

impl BatteryState {
    pub fn details(&self, language: Language) -> (String, Option<&'static str>) {
        let value = if self.available {
            format!("{}%", self.percentage.min(100))
        } else {
            language
                .text(
                    "Battery information is unavailable.",
                    "バッテリー情報を取得できません",
                )
                .into()
        };

        let power = self.available.then(|| {
            if self.charging {
                language.text("Charging", "充電中")
            } else {
                language.text("On battery power", "バッテリーで動作中")
            }
        });
        (value, power)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlCenterCardRow {
    label: String,
    value: String,
}

impl ControlCenterCardRow {
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlCenterCard {
    title: String,
    rows: Vec<ControlCenterCardRow>,
}

impl ControlCenterCard {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
        }
    }

    #[must_use]
    pub fn row(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.rows.push(ControlCenterCardRow::new(label, value));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlCenterItem {
    bundle_id: String,
    item_id: String,
    card: Option<ControlCenterCard>,
}

impl ControlCenterItem {
    /// Begins runtime registration for an item declared in `manifest.toml`.
    #[must_use]
    pub fn register(bundle_id: impl Into<String>, item_id: impl Into<String>) -> Self {
        Self {
            bundle_id: bundle_id.into(),
            item_id: item_id.into(),
            card: None,
        }
    }

    #[must_use]
    pub fn card(mut self, card: ControlCenterCard) -> Self {
        self.card = Some(card);
        self
    }

    /// Request a fresh snapshot without activating the provider's main window.
    pub fn refresh(&self) -> Result<()> {
        #[cfg(target_os = "mochios")]
        {
            mochi_user_platform::workspace::refresh_control_center_card(
                &self.bundle_id,
                &self.item_id,
            )?;
            Ok(())
        }
        #[cfg(not(target_os = "mochios"))]
        Err(Error::UnsupportedPlatform)
    }

    /// A refresh is a read-only request. It does not authorize mutations.
    pub fn requested_card() -> Option<String> {
        let argument = std::env::args_os().nth(1)?.into_string().ok()?;
        let id = argument.strip_prefix("--control-center-card=")?;
        (!id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        .then(|| id.to_owned())
    }

    /// Publishes or replaces the card. Re-register to update its values.
    pub fn publish(self) -> Result<()> {
        let Some(card) = self.card else {
            return Err(Error::InvalidArgument);
        };
        if self.bundle_id.is_empty()
            || self.item_id.is_empty()
            || card.title.is_empty()
            || self.bundle_id.len() > 255
            || !self.bundle_id.is_ascii()
            || !self
                .bundle_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
            || self.item_id.len() > 64
            || !self
                .item_id
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
            || card.title.chars().any(char::is_control)
            || card.title.len() > 96
            || card.rows.is_empty()
            || card.rows.len() > 4
            || card
                .rows
                .iter()
                .map(|row| row.label.len() + 1 + row.value.len())
                .sum::<usize>()
                .saturating_add(card.rows.len().saturating_sub(1))
                > 2048
            || card.rows.iter().any(|row| {
                row.label.is_empty()
                    || row.value.is_empty()
                    || row.label.chars().any(char::is_control)
                    || row.value.chars().any(char::is_control)
            })
        {
            return Err(Error::InvalidArgument);
        }

        #[cfg(target_os = "mochios")]
        {
            let card = mochi_user_platform::workspace::ControlCenterCard {
                bundle_id: self.bundle_id,
                item_id: self.item_id,
                title: card.title,
                rows: card
                    .rows
                    .into_iter()
                    .map(|row| mochi_user_platform::workspace::ControlCenterCardRow {
                        label: row.label,
                        value: row.value,
                    })
                    .collect(),
            };
            mochi_user_platform::workspace::register_control_center_card(&card)?;
            Ok(())
        }
        #[cfg(all(target_os = "linux", feature = "ui"))]
        {
            if std::env::var_os(viewkit::platform::linux::preview::SOCKET_ENV).is_none() {
                return Err(Error::UnsupportedPlatform);
            }
            viewkit::platform::linux::preview::publish_control_center_card(
                self.bundle_id,
                self.item_id,
                card.title,
                card.rows
                    .into_iter()
                    .map(|row| (row.label, row.value))
                    .collect(),
            )
            .map_err(|_| Error::System(5))
        }
        #[cfg(not(any(target_os = "mochios", all(target_os = "linux", feature = "ui"))))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_requires_a_non_empty_card() {
        assert_eq!(
            ControlCenterItem::register("org.mochios.example", "status").publish(),
            Err(Error::InvalidArgument)
        );
        assert_eq!(
            ControlCenterItem::register("org.mochios.example", "status")
                .card(ControlCenterCard::new("Status"))
                .publish(),
            Err(Error::InvalidArgument)
        );
    }
}
