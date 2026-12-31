mod client;
mod model;

pub use client::{Client, ClientError, Repeat, SearchKind, join};
pub use model::{
    Current, Entity, ItemKind, LibraryItem, Match, SearchPage, Song, User, is_liked_songs,
    liked_songs,
};
