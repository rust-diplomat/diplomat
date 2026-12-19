use diplomat_core::Env;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct DiplomatVersion { 
    pub major: usize,
    pub minor: usize,
    pub patch: usize,
}

pub const DIPLOMAT_VERSION : DiplomatVersion = DiplomatVersion {
    major: if let Ok(n) = usize::from_str_radix(std::env!("CARGO_PKG_VERSION_MAJOR"), 10) { n } else { 0 },
    minor: if let Ok(n) = usize::from_str_radix(std::env!("CARGO_PKG_VERSION_MINOR"), 10) { n } else { 0 },
    patch: if let Ok(n) = usize::from_str_radix(std::env!("CARGO_PKG_VERSION_PATCH"), 10) { n } else { 0 },
};

#[derive(Serialize, Deserialize)]
pub struct VersionedEnv {
    pub env : Env,
    version : DiplomatVersion,
}

impl VersionedEnv {
    pub fn new(env : Env) -> Self {
        if DIPLOMAT_VERSION.major == 0 && DIPLOMAT_VERSION.minor == 0 && DIPLOMAT_VERSION.patch == 0 {
            panic!("Invalid Diplomat tool version");
        }
        VersionedEnv { env, version: DIPLOMAT_VERSION }
    }

    pub fn version(&self) -> &DiplomatVersion {
        &self.version
    }
}