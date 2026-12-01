pub mod app;
pub mod audio;
pub mod commands;
pub mod database;
pub mod domain;
pub mod errors;
pub mod filesystem;
pub mod library;
pub mod logging;
pub mod metadata;
pub mod playback;
pub mod playlists;
pub mod services;
pub mod settings;
pub mod shortcuts;

pub use app::run;
