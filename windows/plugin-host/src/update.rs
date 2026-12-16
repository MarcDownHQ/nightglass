use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;
use wasmparser::{Parser, Payload};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct UpdateSource {
    pub version: Version,
    #[serde(skip_serializing)]
    pub manifest: Url,
    #[serde(skip)]
    digest: [u8; 32],
}

impl UpdateSource {
    pub fn read(path: &Path) -> Option<Self> {
        Self::parse(&std::fs::read(path).ok()?)
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let mut source = None;
        for payload in Parser::new(0).parse_all(bytes) {
            if let Payload::CustomSection(section) = payload.ok()?
                && section.name() == "nightglass.update"
            {
                if source.is_some() || section.data().len() > 4096 {
                    return None;
                }
                let mut update: Self = serde_json::from_slice(section.data()).ok()?;
                let url = &update.manifest;
                if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
                    return None;
                }
                update.digest = Sha256::digest(bytes).into();
                source = Some(update);
            }
        }
        source
    }
}
