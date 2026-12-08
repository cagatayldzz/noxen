//! Makes the Samsung developer certificate for a TV, the way Samsung's own tools do, without Tizen Studio:
//! the user signs in to Samsung in the browser (`signin`), Noxen sends two certificate requests (`csr`, `request`)
//! and keeps the answers as `author.p12`, `distributor.p12` and `password.txt` (`profile`).
//! Nothing here reads the user's Samsung password: it is typed on Samsung's own page.

pub mod csr;
pub mod profile;
pub mod request;
pub mod signin;

pub use profile::create_profile;
pub use signin::{sign_in, Auth};
