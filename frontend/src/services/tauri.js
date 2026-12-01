/**
 * Centralized Tauri command and event bridge for AURELIS.
 */

function getInvoke() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    throw new Error("Tauri runtime bridge is unavailable.");
  }
  return invoke;
}

function getListen() {
  const listen = window.__TAURI__?.event?.listen;
  if (typeof listen !== "function") {
    throw new Error("Tauri event listener is unavailable.");
  }
  return listen;
}

export async function getAppInfo() {
  return getInvoke()("system_get_app_info");
}

export async function systemGetUserGreeting() {
  return getInvoke()("system_get_user_greeting");
}

export async function systemUninstallApp(removeAppData = false) {
  return getInvoke()("system_uninstall_app", { removeAppData });
}

export async function systemResetAppData() {
  return getInvoke()("system_reset_app_data");
}

// --- Settings ---
export async function settingsGet() {
  return getInvoke()("settings_get");
}

export async function settingsUpdate(settings) {
  return getInvoke()("settings_update", { settings });
}

// --- Library ---
export async function libraryPickFiles() {
  return getInvoke()("library_pick_files");
}

export async function libraryScanFiles(paths) {
  return getInvoke()("library_scan_files", { paths });
}

export async function libraryPickFolder() {
  return getInvoke()("library_pick_folder");
}

export async function libraryListFolders() {
  return getInvoke()("library_list_folders");
}

export async function libraryAddAndScanFolder(path) {
  return getInvoke()("library_add_and_scan_folder", { path });
}

export async function libraryRemoveFolder(folderId) {
  return getInvoke()("library_remove_folder", { folderId });
}

export async function libraryRescan() {
  return getInvoke()("library_rescan");
}

export async function libraryCancelScan() {
  return getInvoke()("library_cancel_scan");
}

export async function libraryConfirmImport(decisions) {
  return getInvoke()("library_confirm_import", { decisions });
}

export async function libraryListTracks() {
  return getInvoke()("library_list_tracks");
}

export async function libraryGetRecentlyAdded(limit = 25) {
  return getInvoke()("library_get_recently_added", { limit });
}

export async function libraryGetRandomTracks(limit = 10) {
  return getInvoke()("library_get_random_tracks", { limit });
}

export async function libraryGetRecentlyPlayed(limit = 12) {
  return getInvoke()("library_get_recently_played", { limit });
}

export async function libraryGetPopularTracks(limit = 8) {
  return getInvoke()("library_get_popular_tracks", { limit });
}

export async function librarySearchTracks(query, limit = 20) {
  return getInvoke()("library_search_tracks", { query, limit });
}

export async function libraryGetArtwork(artworkHash) {
  return getInvoke()("library_get_artwork", { artworkHash });
}

export async function libraryPlayTrack(trackId, contextTrackIds = null) {
  return getInvoke()("library_play_track", { trackId, contextTrackIds });
}

export async function libraryVerifyIntegrity() {
  return getInvoke()("library_verify_integrity");
}

export async function libraryRemoveUnavailable() {
  return getInvoke()("library_remove_unavailable");
}

export async function libraryRemoveTrack(trackId) {
  return getInvoke()("library_remove_track", { trackId });
}

export async function libraryDeleteTracks(trackIds) {
  return getInvoke()("library_delete_tracks", { trackIds });
}

export async function onLibraryScanProgress(handler) {
  return getListen()("library://scan-progress", (e) => handler(e.payload));
}

export async function onLibraryScanCompleted(handler) {
  return getListen()("library://scan-completed", (e) => handler(e.payload));
}

export async function onLibraryChanged(handler) {
  return getListen()("library://changed", (e) => handler(e.payload));
}

// --- Playlists ---
export async function playlistCreate(name, artworkPath = null) {
  return getInvoke()("playlist_create", { name, artworkPath });
}

export async function playlistList() {
  return getInvoke()("playlist_list");
}

export async function playlistGet(playlistId) {
  return getInvoke()("playlist_get", { playlistId });
}

export async function playlistRename(playlistId, name) {
  return getInvoke()("playlist_rename", { playlistId, name });
}

export async function playlistDelete(playlistId) {
  return getInvoke()("playlist_delete", { playlistId });
}

export async function playlistAddTracks(playlistId, trackIds) {
  return getInvoke()("playlist_add_tracks", { playlistId, trackIds });
}

export async function playlistRemoveTrack(playlistId, trackId) {
  return getInvoke()("playlist_remove_track", { playlistId, trackId });
}

export async function playlistReorderTracks(playlistId, orderedTrackIds) {
  return getInvoke()("playlist_reorder_tracks", { playlistId, orderedTrackIds });
}

export async function playlistReorderPlaylists(orderedPlaylistIds) {
  return getInvoke()("playlist_reorder_playlists", { orderedPlaylistIds });
}

export async function playlistGetTracks(playlistId) {
  return getInvoke()("playlist_get_tracks", { playlistId });
}

export async function playlistGetTrackMembership(trackId) {
  return getInvoke()("playlist_get_track_membership", { trackId });
}

export async function playlistGetMostPlayed(limit = 50) {
  return getInvoke()("playlist_get_most_played", { limit });
}

export async function playlistSetMostPlayedCover(
  coverMode,
  sourcePath = null,
  limit = 50,
) {
  return getInvoke()("playlist_set_most_played_cover", {
    coverMode,
    sourcePath,
    limit,
  });
}

export async function playlistPickCoverImage() {
  return getInvoke()("playlist_pick_cover_image");
}

export async function playlistCustomize(
  playlistId,
  name,
  coverMode = "keep",
  sourcePath = null,
) {
  return getInvoke()("playlist_customize", {
    playlistId,
    name,
    coverMode,
    sourcePath,
  });
}

// --- Playback ---
export async function playbackPlay() {
  return getInvoke()("playback_play");
}

export async function playbackPause() {
  return getInvoke()("playback_pause");
}

export async function playbackResume() {
  return getInvoke()("playback_resume");
}

export async function playbackStop() {
  return getInvoke()("playback_stop");
}

export async function playbackSeek(positionMs) {
  const roundedMs = Math.max(0, Math.round(Number(positionMs) || 0));
  return getInvoke()("playback_seek", { positionMs: roundedMs });
}

export async function playbackSetVolume(volume) {
  return getInvoke()("playback_set_volume", { volume });
}

export async function playbackSetMute(muted) {
  return getInvoke()("playback_set_mute", { muted });
}

export async function playbackGetState() {
  return getInvoke()("playback_get_state");
}

export async function playbackNext() {
  return getInvoke()("playback_next");
}

export async function playbackPrevious() {
  return getInvoke()("playback_previous");
}

export async function playbackToggleShuffle() {
  return getInvoke()("playback_toggle_shuffle");
}

export async function playbackSetRepeat(mode) {
  return getInvoke()("playback_set_repeat", { mode });
}

export async function onPlaybackStateChanged(handler) {
  return getListen()("playback://state-changed", (e) => handler(e.payload));
}

// --- Playback Queue (Milestone 5) ---
export async function playbackGetQueue() {
  return getInvoke()("playback_get_queue");
}

export async function playbackPlayNext(trackId) {
  return getInvoke()("playback_play_next", { trackId });
}

export async function playbackAddToQueue(trackId) {
  return getInvoke()("playback_add_to_queue", { trackId });
}

export async function playbackRemoveFromQueue(trackId) {
  return getInvoke()("playback_remove_from_queue", { trackId });
}

export async function playbackClearUpcoming() {
  return getInvoke()("playback_clear_upcoming");
}

export async function playbackPlayQueuedTrack(trackId) {
  return getInvoke()("playback_play_queued_track", { trackId });
}

export async function onPlaybackQueueChanged(handler) {
  return getListen()("playback://queue-changed", (e) => handler(e.payload));
}

// --- Favorites (Milestone 5) ---
export async function favoritesToggle(trackId) {
  return getInvoke()("favorites_toggle", { trackId });
}

export async function favoritesListIds() {
  return getInvoke()("favorites_list_ids");
}

export async function favoritesList() {
  return getInvoke()("favorites_list");
}

export async function onFavoritesChanged(handler) {
  return getListen()("favorites://changed", (e) => handler(e.payload));
}

// --- Artists & Albums (Milestone 5) ---
export async function libraryListArtists() {
  return getInvoke()("library_list_artists");
}

export async function libraryGetArtistDetail(artistKey) {
  return getInvoke()("library_get_artist_detail", { artistKey });
}

export async function libraryListAlbums() {
  return getInvoke()("library_list_albums");
}

export async function libraryGetAlbumDetail(albumKey) {
  return getInvoke()("library_get_album_detail", { albumKey });
}

// --- Global Search (Milestone 5) ---
export async function searchGlobal(query, limit = 6) {
  return getInvoke()("search_global", { query, limit });
}

// --- Equalizer & Audio Enhancements (Milestone 5) ---
export async function audioGetEngineState() {
  return getInvoke()("audio_get_engine_state");
}

export async function audioUpdateProcessing(processing) {
  return getInvoke()("audio_update_processing", { processing });
}

export async function audioResetEq() {
  return getInvoke()("audio_reset_eq");
}

export async function audioResetEnhancements() {
  return getInvoke()("audio_reset_enhancements");
}

export async function audioGetVisualizerData() {
  return getInvoke()("audio_get_visualizer_data");
}

export async function audioListOutputDevices() {
  return getInvoke()("audio_list_output_devices");
}

export async function audioSetOutputDevice(deviceName = null) {
  return getInvoke()("audio_set_output_device", { deviceName });
}

export async function onAudioProcessingChanged(handler) {
  return getListen()("audio://processing-changed", (e) => handler(e.payload));
}

// --- AURELIS AIR (Milestone 7) ---
export async function airGetStatus() {
  return getInvoke()("air_get_status");
}

export async function airUpdateSettings(air) {
  return getInvoke()("air_update_settings", { air });
}

export async function airSetWebcamStatus(status, error = null) {
  return getInvoke()("air_set_webcam_status", { status, error });
}

export async function airProcessWebcamLandmarks(frame) {
  return getInvoke()("air_process_webcam_landmarks", { frame });
}

export async function airSetDetectionActive(active) {
  return getInvoke()("air_set_detection_active", { active });
}

export async function airResetGestureFeedback() {
  return getInvoke()("air_reset_gesture_feedback");
}

export async function airStartPhonePairing() {
  return getInvoke()("air_start_phone_pairing");
}

export async function airDisconnectPhone() {
  return getInvoke()("air_disconnect_phone");
}

export async function airForgetPairedPhone() {
  return getInvoke()("air_forget_paired_phone");
}

export async function airGetDiagnostics() {
  return getInvoke()("air_get_diagnostics");
}

export async function onAirStatusChanged(handler) {
  return getListen()("air://status-changed", (e) => handler(e.payload));
}

export async function onAirShortcutPressed(handler) {
  return getListen()("air://shortcut-pressed", () => handler());
}

export async function onAirShortcutReleased(handler) {
  return getListen()("air://shortcut-released", () => handler());
}

// --- Window Controls (Tauri 2 Native Window API) ---
function getAppWindow() {
  const getCurrent = window.__TAURI__?.window?.getCurrentWindow;
  if (typeof getCurrent !== "function") {
    throw new Error("Tauri 2 window API (window.__TAURI__.window.getCurrentWindow) is unavailable.");
  }
  const win = getCurrent();
  if (!win) {
    throw new Error("Tauri 2 getCurrentWindow() returned null/undefined.");
  }
  return win;
}

export async function windowMinimize() {
  const appWindow = getAppWindow();
  await appWindow.minimize();
}

export async function windowToggleMaximize() {
  const appWindow = getAppWindow();
  const isMax = await appWindow.isMaximized();
  if (isMax) {
    await appWindow.unmaximize();
    return false;
  }
  await appWindow.maximize();
  return true;
}

export async function windowClose() {
  const appWindow = getAppWindow();
  await appWindow.close();
}

export async function windowIsMaximized() {
  const appWindow = getAppWindow();
  return appWindow.isMaximized();
}
