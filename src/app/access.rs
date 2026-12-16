use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use subtle::ConstantTimeEq;

pub(crate) const ACCESS_TOKEN_HEADER: &str = "XXL-JOB-ACCESS-TOKEN";

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccessToken(String);

impl AccessToken {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_stored(value: &str) -> Self {
        Self(value.to_owned())
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.0.len() <= 512 && self.0.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken([redacted])")
    }
}

// Only a fingerprint of the caller's credential is sent through Raft, never the raw header.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorAuth {
    fingerprint: Option<[u8; 32]>,
    pub(crate) global_match: bool,
}

impl ExecutorAuth {
    pub(crate) fn new(presented: Option<&[u8]>, global_token: &str) -> Self {
        let mut auth = Self {
            fingerprint: presented.map(|value| Sha256::digest(value).into()),
            global_match: false,
        };
        auth.global_match = global_token.is_empty() || auth.matches(global_token);
        auth
    }

    fn matches(&self, expected: &str) -> bool {
        self.fingerprint.is_some_and(|fingerprint| {
            let expected: [u8; 32] = Sha256::digest(expected.as_bytes()).into();
            bool::from(fingerprint.ct_eq(&expected))
        })
    }

    pub(crate) fn allows(&self, token: Option<&AccessToken>) -> bool {
        match token.filter(|token| !token.is_empty()) {
            Some(token) => self.matches(token.as_str()),
            None => self.global_match,
        }
    }
}

impl fmt::Debug for ExecutorAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExecutorAuth([redacted])")
    }
}
