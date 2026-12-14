//! Builds and signs the Tizen .wgt package (W3C widget XML signatures), without Tizen Studio.

pub mod credentials;
mod identity;
mod package;
mod signature;

pub use identity::{load_profile, load_profile_with_password, Identity, Profile};
pub use package::package;
pub use signature::{distributor_signature_name, AUTHOR_SIGNATURE, DISTRIBUTOR_SIGNATURE};
