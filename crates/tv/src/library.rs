//! Rows that are not plain TMDB lists: the account's lists and the watched list kept on the TV.

use crate::{api, store};
use noxen_tmdb::{library_url, parse_list_page, Kind, Library, Title};

pub const WATCHLIST: &str = "@watchlist";
pub const FAVORITES: &str = "@favorites";
pub const RATED: &str = "@rated";
pub const WATCHED: &str = "@watched";
/// Titles left in the middle (kept on the TV).
pub const CONTINUE: &str = "@continue";

/// The titles of a `@...` row and how many the whole list has.
pub async fn load(spec: &str) -> Result<(Vec<Title>, u32), String> {
  let library = match spec {
    WATCHLIST => Library::Watchlist,
    FAVORITES => Library::Favorites,
    RATED => Library::Rated,
    WATCHED => {
      let list = store::watched();
      let total = list.len() as u32;
      return Ok((list, total));
    }
    CONTINUE => {
      let list = store::continuing();
      let total = list.len() as u32;
      return Ok((list, total));
    }
    _ => return Err(format!("unknown list {spec}")),
  };
  let session = store::session().ok_or("TMDB hesabına bağlı değilsin")?;
  let (mut titles, mut total) = (Vec::new(), 0);
  for kind in [Kind::Movie, Kind::Tv] {
    let page = parse_list_page(&api::get(&library_url(library, kind, &session, api::LANGUAGE)).await?, kind)?;
    total += page.total;
    titles.extend(page.titles);
  }
  Ok((titles, total))
}
