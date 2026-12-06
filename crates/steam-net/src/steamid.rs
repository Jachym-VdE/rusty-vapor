//! 64-bit SteamID packing.
//!
//! Layout (high to low bits): universe (8) | account type (4) | instance (20) | account id (32).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SteamId(pub u64);

/// The public Steam universe.
pub const UNIVERSE_PUBLIC: u64 = 1;
pub const ACCOUNT_TYPE_INDIVIDUAL: u64 = 1;
pub const ACCOUNT_TYPE_ANON_USER: u64 = 10;
/// The instance used by the desktop client for individual accounts.
pub const INSTANCE_DESKTOP: u64 = 1;

impl SteamId {
    pub const fn new(universe: u64, account_type: u64, instance: u64, account_id: u32) -> Self {
        SteamId(
            (universe << 56)
                | ((account_type & 0xF) << 52)
                | ((instance & 0xF_FFFF) << 32)
                | account_id as u64,
        )
    }

    /// The SteamID an anonymous logon must carry in its header.
    pub const ANONYMOUS: SteamId = SteamId::new(UNIVERSE_PUBLIC, ACCOUNT_TYPE_ANON_USER, 0, 0);

    /// The SteamID a user logon carries before Steam assigns the account id.
    pub const INDIVIDUAL_UNKNOWN: SteamId =
        SteamId::new(UNIVERSE_PUBLIC, ACCOUNT_TYPE_INDIVIDUAL, INSTANCE_DESKTOP, 0);

    pub const fn account_id(self) -> u32 {
        self.0 as u32
    }

    pub const fn account_type(self) -> u64 {
        (self.0 >> 52) & 0xF
    }
}

impl std::fmt::Display for SteamId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        // Well-known base value for individual accounts.
        assert_eq!(SteamId::INDIVIDUAL_UNKNOWN.0, 76561197960265728);
        assert_eq!(SteamId::ANONYMOUS.0, 0x01A0_0000_0000_0000);
        let id = SteamId(76561197960287930);
        assert_eq!(id.account_id(), 22202);
        assert_eq!(id.account_type(), ACCOUNT_TYPE_INDIVIDUAL);
    }
}
