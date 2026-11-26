//! Reference probe strings and names used by recognizers and stored answers.
//!
//! Builds randomize fields, states, and options; [`super::vocabulary`] translates session names
//! to this reference. This module declares all reference names used by the crate. Tests check
//! them against their probe families so regenerating `reference.json` exposes stale
//! declarations.

use std::sync::LazyLock;

use serde::Deserialize;
use sha2::Sha256;

/// The reference build: each probe's collection strings, in program order.
#[derive(Deserialize)]
pub(crate) struct Reference {
    pub probes: Vec<Vec<String>>,
    /// Reference-text identifier used by stored answers.
    #[serde(skip)]
    pub digest: String,
}

/// The embedded reference build, parsed once.
pub(crate) static REFERENCE: LazyLock<Reference> = LazyLock::new(|| {
    use sha2::Digest;

    let text = include_str!("reference.json");
    let mut reference: Reference =
        serde_json::from_str(text).expect("the embedded reference is valid JSON");
    reference.digest = format!("{:x}", Sha256::digest(text))[..16].to_owned();
    reference
});

/// The challenge option (`_cf_chl_opt`) naming the platform segment of a probe's request path.
pub(crate) const PLATFORM_OPTION: &str = "_52ba01b61ab6db2b356ae984";
/// The option holding the session's ray, which the worker fetch requests.
pub(crate) const RAY_OPTION: &str = "_dadb67116ce551f7a549228d";
/// The option holding the nonce the worker fetch requests.
pub(crate) const NONCE_OPTION: &str = "_8baffea8696fb3d7d8c7367c";

/// Shared result field used by clock and private-token probes.
pub(crate) const SHARED_RESULT: &str = "_4f138de7d7c578ce5a6133f0";

/// What the clock probe reports when its worker fails.
pub(crate) const CLOCK_FALLBACK: &str = "_cf50ed77d3c9459e83691b3e";

pub(crate) const DATES_TODAY: &str = "_99089b6c8ce4892229a98150";
pub(crate) const DATES_OFFSET: &str = "_54d2a6fbbc87a0c2b1faee4e";
pub(crate) const DATES_ZONE: &str = "_be74f8303061dfa051383342";

pub(crate) const DOM_MUTATION_RESULT: &str = "_058c36c13aac7c065e70340b";

// Environment and environment-audit names with session-specific replay patches.

/// The environment probe's `document.referrer`.
pub(crate) const ENVIRONMENT_REFERRER: &str = "_5d80d868c72eaa9c2732eecf";
/// The audit's groups of readers, by the value they read.
pub(crate) const ENVIRONMENT_AUDIT_GROUPS: &str = "_478ffc22253e185caf623127";
/// The audit's measured values.
pub(crate) const ENVIRONMENT_AUDIT_VALUES: &str = "_0bf34a30b699f10823278643";
/// Navigation decoded size minus a Server-Timing duration.
pub(crate) const ENVIRONMENT_AUDIT_REDUCTION: &str = "_3c8bcab64a3daa89aa95b815";
/// Navigation decoded size.
pub(crate) const ENVIRONMENT_AUDIT_DECODED: &str = "_59bc2be45aff7dafcd7f4fab";
/// Navigation encoded size.
pub(crate) const ENVIRONMENT_AUDIT_ENCODED: &str = "_3ead4a01fe51a94123c6e6a6";
/// Whether the probe's frame supports touch events.
pub(crate) const ENVIRONMENT_AUDIT_TOUCH: &str = "_2f6bce6af8af97e308818ee3";
/// The probe frame's `isSecureContext` value.
pub(crate) const ENVIRONMENT_AUDIT_SECURE: &str = "_3950cd0db21bbffaa1c41783";
/// The value of `Notification.permission`.
pub(crate) const ENVIRONMENT_AUDIT_PERMISSION: &str = "_6e285bb7d6a7eb09f041fdbd";

/// The isolation probe's results for blocked evaluation and cross-origin history writes.
pub(crate) const ISOLATION_FAILURE_FIELDS: [&str; 2] =
    ["_fb893f75bc57162bb98f84b4", "_73dd605b58ab9dbd31fde437"];
pub(crate) const STYLESHEETS_TEXT: &str = "_134cc68bef5926857d5f6021";
pub(crate) const STYLESHEETS_HASH: &str = "_4e3434d0e6a2a13a7a37d82f";

pub(crate) const ERROR_MESSAGE_LENGTH_RESULT: &str = "_0e3485ed004a17a07f8367cd";

pub(crate) const IMAGE_WIDTH: &str = "_d3c7a89e1ab4152d1469c1c4";
pub(crate) const IMAGE_HEIGHT: &str = "_2ea07f93f5617f489f42279f";
pub(crate) const IMAGE_EFFECTIVE_TYPE: &str = "_c7a3701d4ab6dbcd5e5f5a72";
pub(crate) const IMAGE_ONLINE: &str = "_f66f534ad50b1a0e6bfc9ec9";
pub(crate) const IMAGE_COMPLETE: &str = "_0c8d2ca690a3c557f0667b16";
pub(crate) const IMAGE_NATURAL_WIDTH: &str = "_645b3c7609149173d8c104a5";
pub(crate) const IMAGE_TIMESTAMP: &str = "_926154780b8e23968f63f110";
/// What the probe reports as both dimensions when the image fails to load.
pub(crate) const IMAGE_LOAD_ERROR: &str = "_30b8ca9743bc7a8716141f46";
/// Dimension values reported before the image load finishes.
pub(crate) const IMAGE_PENDING: &str = "_f25b2563f03aa7ce83fb1262";
/// The key the probe's worker replies with when its deadline passes.
pub(crate) const IMAGE_WORKER_TIMEOUT: &str = "_029b984ccb3fa2f37e7fdab2";
/// A name the probe shares with the other probes that await a promise.
pub(crate) const IMAGE_AWAITING: &str = "_c57752223fae2264bc4d4e2e";

pub(crate) const MEDIA_STATE: &str = "_934d49ef24ef3dacb13bdc00";
pub(crate) const MEDIA_CODECS: &str = "_bcfaf661d720b11e82ecada2";
pub(crate) const MEDIA_CANDIDATES: &str = "_b79edc4ecfb1a5cb84f1a394";
pub(crate) const MEDIA_SDP: &str = "_8673a61777b765a91791fdfb";
pub(crate) const MEDIA_SUPPORT: &str = "_1c08d7712a515460d5318896";
pub(crate) const MEDIA_ICE_STATE: &str = "_e28f745e53a17b346e3b00ad";
pub(crate) const MEDIA_UNAVAILABLE: &str = "_d16f42001021eb617f04bc5c";
pub(crate) const MEDIA_CANDIDATE: &str = "_8c6502320a93dc4e61636e15";
pub(crate) const MEDIA_CANDIDATE_TIME: &str = "_e4a9d74eee04a4fde4a0a21a";
pub(crate) const MEDIA_DATA_CHANNEL: &str = "_49eeae638e10405b0e0a9835";
pub(crate) const MEDIA_REUSED: &str = "_a865685f8637041014a7eb14";
pub(crate) const MEDIA_PRIOR_COUNT: &str = "_38609b5ccf122948f7c44a0a";
pub(crate) const MEDIA_FIRST_CANDIDATE: &str = "_ed6f2c5f4946f24725cf9cbf";
pub(crate) const MEDIA_ELAPSED: &str = "_98988624ba35bf7887694654";
pub(crate) const MEDIA_CHANNEL_ERROR: &str = "_ad3acf24cfc790b342e3f75f";
pub(crate) const MEDIA_SEED_OFFER_ERROR: &str = "_8acee749a1877e09b6916f4b";
pub(crate) const MEDIA_SEED_GATHER_ERROR: &str = "_961be927a4d5b3f71f3062d1";

/// Recognition recovers the network information probe's output names from the probe itself.
#[cfg(test)]
pub(crate) const NETWORK_INFORMATION_OUTPUTS: [&str; 6] = [
    "_203bf3ce93574fbf99ca6817",
    "_3f82735c34e070ce61964a7a",
    "_4e4ef5218df02478330ca691",
    "_ae5aa7eb0645f5bd00f2c724",
    "_b096e6ec67d42ea4dcf3ea70",
    "_962e78dfe95962d959a6ada8",
];

pub(crate) const PRIVATE_TOKEN_ELAPSED: &str = "_423dac33f52a24ee328d1eea";
pub(crate) const PRIVATE_TOKEN_ERROR: &str = "_6b34ff376237004060236b65";
pub(crate) const PRIVATE_TOKEN_TOKEN: &str = "_07e70a9aaefacf60fa75b54d";
pub(crate) const PRIVATE_TOKEN_TIMESTAMP: &str = "_6d2acf529b33df98a3d9f38b";
/// The error the probe reports when its worker reaches its deadline.
pub(crate) const PRIVATE_TOKEN_TIMEOUT_ERROR: &str = "_9cb97127338ea2bc9abfc588";
/// The flag every reply of the probe's worker sets.
pub(crate) const PRIVATE_TOKEN_WORKER_REPLIED: &str = "_92a379bb2b408747eeb67cdb";
/// The reply field holding the worker fetch error.
pub(crate) const PRIVATE_TOKEN_WORKER_ERROR: &str = "_85b256897a5ccac7f064972a";

pub(crate) const WORKER_FETCH_STATUS: &str = "_8349805da52899a3bf9828a5";
pub(crate) const WORKER_FETCH_TOKEN: &str = "_420507773ad6282d5a37e456";

pub(crate) const WORKER_NAVIGATOR_INDICATOR: &str = "_c381a75f612bbe7a1cc7f054";
pub(crate) const WORKER_NAVIGATOR_RESULT: &str = "_1abae9cb98f73fe233d61364";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage2::registry::Kind;

    #[test]
    fn every_name_is_in_its_familys_reference_probes() {
        let mut names = vec![
            (Kind::ClockResolution, SHARED_RESULT),
            (Kind::ClockResolution, CLOCK_FALLBACK),
            (Kind::DateParsingOffsets, DATES_TODAY),
            (Kind::DateParsingOffsets, DATES_OFFSET),
            (Kind::DateParsingOffsets, DATES_ZONE),
            (Kind::DomMutation, DOM_MUTATION_RESULT),
            (Kind::Environment, ENVIRONMENT_REFERRER),
            (Kind::Stylesheets, STYLESHEETS_TEXT),
            (Kind::Stylesheets, STYLESHEETS_HASH),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_GROUPS),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_VALUES),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_REDUCTION),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_DECODED),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_ENCODED),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_TOUCH),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_SECURE),
            (Kind::EnvironmentAudit, ENVIRONMENT_AUDIT_PERMISSION),
            (Kind::ErrorMessageLength, ERROR_MESSAGE_LENGTH_RESULT),
            (Kind::Image, PLATFORM_OPTION),
            (Kind::Image, IMAGE_WIDTH),
            (Kind::Image, IMAGE_HEIGHT),
            (Kind::Image, IMAGE_EFFECTIVE_TYPE),
            (Kind::Image, IMAGE_ONLINE),
            (Kind::Image, IMAGE_COMPLETE),
            (Kind::Image, IMAGE_NATURAL_WIDTH),
            (Kind::Image, IMAGE_TIMESTAMP),
            (Kind::Image, IMAGE_LOAD_ERROR),
            (Kind::Image, IMAGE_PENDING),
            (Kind::Image, IMAGE_WORKER_TIMEOUT),
            (Kind::Image, IMAGE_AWAITING),
            (Kind::Media, MEDIA_STATE),
            (Kind::Media, MEDIA_CODECS),
            (Kind::Media, MEDIA_CANDIDATES),
            (Kind::Media, MEDIA_SDP),
            (Kind::Media, MEDIA_SUPPORT),
            (Kind::Media, MEDIA_ICE_STATE),
            (Kind::Media, MEDIA_UNAVAILABLE),
            (Kind::Media, MEDIA_CANDIDATE),
            (Kind::Media, MEDIA_CANDIDATE_TIME),
            (Kind::Media, MEDIA_DATA_CHANNEL),
            (Kind::Media, MEDIA_REUSED),
            (Kind::Media, MEDIA_PRIOR_COUNT),
            (Kind::Media, MEDIA_FIRST_CANDIDATE),
            (Kind::Media, MEDIA_ELAPSED),
            (Kind::Media, MEDIA_CHANNEL_ERROR),
            (Kind::Media, MEDIA_SEED_OFFER_ERROR),
            (Kind::Media, MEDIA_SEED_GATHER_ERROR),
            (Kind::PrivateToken, PLATFORM_OPTION),
            (Kind::PrivateToken, SHARED_RESULT),
            (Kind::PrivateToken, PRIVATE_TOKEN_ELAPSED),
            (Kind::PrivateToken, PRIVATE_TOKEN_ERROR),
            (Kind::PrivateToken, PRIVATE_TOKEN_TOKEN),
            (Kind::PrivateToken, PRIVATE_TOKEN_TIMESTAMP),
            (Kind::PrivateToken, PRIVATE_TOKEN_TIMEOUT_ERROR),
            (Kind::PrivateToken, PRIVATE_TOKEN_WORKER_REPLIED),
            (Kind::PrivateToken, PRIVATE_TOKEN_WORKER_ERROR),
            (Kind::WorkerFetch, PLATFORM_OPTION),
            (Kind::WorkerFetch, RAY_OPTION),
            (Kind::WorkerFetch, NONCE_OPTION),
            (Kind::WorkerFetch, WORKER_FETCH_STATUS),
            (Kind::WorkerFetch, WORKER_FETCH_TOKEN),
            (Kind::WorkerNavigator, WORKER_NAVIGATOR_INDICATOR),
            (Kind::WorkerNavigator, WORKER_NAVIGATOR_RESULT),
        ];
        names.extend(NETWORK_INFORMATION_OUTPUTS.map(|name| (Kind::NetworkInformation, name)));
        for (kind, name) in names {
            for &reference in kind.references() {
                assert!(
                    REFERENCE.probes[reference - 1]
                        .iter()
                        .any(|text| text == name),
                    "reference probe {reference} ({kind}) has no {name}: update the name to the \
                     reference build's"
                );
            }
        }
    }
}
