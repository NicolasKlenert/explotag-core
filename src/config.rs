use serde::{Deserialize, Serialize};

use figment::{Error, Figment, Metadata, Profile, Provider};

// The library's required configuration.
#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    //TODO
}

// The default configuration.
impl Default for Config {
    fn default() -> Self {
        Config { /* default values */ }
    }
}

impl Config {
    // Allow the configuration to be extracted from any `Provider`.
    #[allow(clippy::result_large_err)]
    pub fn from<T: Provider>(provider: T) -> Result<Config, Error> {
        Figment::from(provider).extract()
    }

    // Provide a default provider, a `Figment`.
    pub fn figment() -> Figment {
        Figment::from(Config::default())
    }
}

use figment::value::{Dict, Map};

// Make `Config` a provider itself for composability.
impl Provider for Config {
    fn metadata(&self) -> Metadata {
        Metadata::named("Explotag Config")
    }

    fn data(&self) -> Result<Map<Profile, Dict>, Error> {
        figment::providers::Serialized::defaults(Config::default()).data()
    }

    fn profile(&self) -> Option<Profile> {
        // Optionally, a profile that's selected by default.
        None
    }
}
