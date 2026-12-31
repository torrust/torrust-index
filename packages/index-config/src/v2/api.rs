use serde::{Deserialize, Serialize};

/// Default maximum size, in bytes, of a torrent upload request body (10 MiB).
pub const DEFAULT_MAX_UPLOAD_TORRENT_SIZE: usize = 10_485_760;

/// Core configuration for the API
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Api {
    /// The default page size for torrent lists.
    #[serde(default = "Api::default_default_torrent_page_size")]
    pub default_torrent_page_size: u8,

    /// The maximum page size for torrent lists.
    #[serde(default = "Api::default_max_torrent_page_size")]
    pub max_torrent_page_size: u8,

    /// The default page size for user profile lists.
    #[serde(default = "Api::default_user_profile_page_size")]
    pub default_user_profile_page_size: u8,

    /// The maximum page size for user profile lists.
    #[serde(default = "Api::default_max_user_profile_page_size")]
    pub max_user_profile_page_size: u8,

    /// The maximum size, in bytes, of a torrent file uploaded through
    /// `POST /v1/torrent/upload`. Defaults to 10 MiB (10 485 760 bytes).
    /// A value of `0` blocks all torrent uploads.
    #[serde(default = "Api::default_max_upload_torrent_size")]
    pub max_upload_torrent_size: usize,
}

impl Default for Api {
    fn default() -> Self {
        Self {
            default_torrent_page_size: Self::default_default_torrent_page_size(),
            max_torrent_page_size: Self::default_max_torrent_page_size(),
            default_user_profile_page_size: Self::default_user_profile_page_size(),
            max_user_profile_page_size: Self::default_max_user_profile_page_size(),
            max_upload_torrent_size: Self::default_max_upload_torrent_size(),
        }
    }
}

impl Api {
    const fn default_default_torrent_page_size() -> u8 {
        10
    }

    const fn default_max_torrent_page_size() -> u8 {
        100
    }

    const fn default_user_profile_page_size() -> u8 {
        10
    }

    const fn default_max_user_profile_page_size() -> u8 {
        100
    }

    const fn default_max_upload_torrent_size() -> usize {
        DEFAULT_MAX_UPLOAD_TORRENT_SIZE
    }
}
