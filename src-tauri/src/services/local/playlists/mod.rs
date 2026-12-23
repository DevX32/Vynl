mod covers;
mod crud;
mod store;
mod tracks;

use crate::commands::types::Playlist;
use crate::services::common::util;

crate::declare_file_mutex!();

pub const LIKED_PLAYLIST_ID: &str = "liked";

pub(crate) const CATALOGUE_PREFIX: &str = "ytm:";

pub fn validate_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id != "order"
        && id != LIKED_PLAYLIST_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(super) fn touch(pl: &mut Playlist) {
    pl.updated_at = util::now_ms();
}

pub use covers::{
    covers_dir, remove_playlist_covers, save_imported_cover, set_playlist_cover, validate_cover_ext,
};
pub use crud::{
    create_playlist, delete_playlist, find_playlist_by_name, get_playlist, get_reserved_playlist,
    list_playlists, rename_playlist, reorder_playlists, upsert_playlist, upsert_reserved_playlist,
};
pub use store::migrate_legacy_playlists;
pub(crate) use tracks::record_marks;
pub use tracks::{
    add_local_replacing_stream, add_local_replacing_streams, add_stream_to_playlist,
    add_streams_to_playlist, add_to_playlist, move_in_playlist, remove_from_playlist,
    remove_paths_from_all, replace_playlist_contents,
};
