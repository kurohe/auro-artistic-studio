//! # sue-pkg: atomic updater and package manager
//!
//! Packages ([`PackageManifest`]: applets, codecs, AI models, rice themes and
//! core updates) carry SHA-256 [`ContentHash`]es of their payloads, are signed
//! with Ed25519 ([`SignedManifest`], [`TrustStore`]), resolved with Cargo's
//! SemVer rules ([`resolve`]) and installed as immutable generations by the
//! [`AtomicUpdater`] state machine, which rolls back automatically when a
//! health check fails.
//!
//! Specification: `HUMANZ.md` §5.

#[path = "errors/name_package_errors.rs"]
mod error;
#[path = "optional/fetch_package_files.rs"]
mod fetch;
#[path = "content/address_by_hash.rs"]
mod hash;
#[path = "optional/install_packages.rs"]
mod home;
#[path = "manifest/describe_packages.rs"]
mod manifest;
#[path = "optional/read_package_manifest.rs"]
mod optional_manifest;
#[cfg(test)]
#[path = "optional/tests.rs"]
mod optional_tests;
#[path = "resolver/resolve_dependencies.rs"]
mod resolver;
#[path = "trust/sign_and_verify.rs"]
mod trust;
#[path = "updater/switch_generations.rs"]
mod updater;

pub use ed25519_dalek::SigningKey;
pub use error::PkgError;
pub use fetch::{Chunk, Fetch, FetchError, NoNetwork};
pub use hash::{ContentHash, ContentStore};
pub use home::{PackageHome, Progress};
pub use manifest::{Dependency, PackageKind, PackageManifest};
pub use optional_manifest::{FORMAT, MANIFEST, OptionalPackage, PackageFile};
pub use resolver::{PackageIndex, Resolution, resolve};
pub use semver::{Version, VersionReq};
pub use trust::{SignedManifest, TrustStore};
pub use updater::{
    AtomicUpdater, Generation, UpdateOutcome, UpdatePhase, persist_active_pointer,
    read_active_pointer,
};
