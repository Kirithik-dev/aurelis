import {
  airDisconnectPhone,
  airForgetPairedPhone,
  airGetStatus,
  airProcessWebcamLandmarks,
  airResetGestureFeedback,
  airSetWebcamStatus,
  airStartPhonePairing,
  airUpdateSettings,
  audioGetEngineState,
  audioGetVisualizerData,
  audioResetEnhancements,
  audioResetEq,
  audioSetOutputDevice,
  audioUpdateProcessing,
  favoritesList,
  favoritesListIds,
  favoritesToggle,
  libraryAddAndScanFolder,
  libraryCancelScan,
  libraryConfirmImport,
  libraryDeleteTracks,
  libraryGetAlbumDetail,
  libraryGetArtistDetail,
  libraryGetArtwork,
  libraryGetPopularTracks,
  libraryGetRandomTracks,
  libraryGetRecentlyAdded,
  libraryGetRecentlyPlayed,
  libraryListAlbums,
  libraryListArtists,
  libraryListFolders,
  libraryListTracks,
  libraryPickFiles,
  libraryPickFolder,
  libraryPlayTrack,
  libraryRemoveFolder,
  libraryRemoveTrack,
  libraryRemoveUnavailable,
  libraryRescan,
  libraryScanFiles,
  libraryVerifyIntegrity,
  onAirStatusChanged,
  onAirShortcutPressed,
  onAirShortcutReleased,
  airSetDetectionActive,
  onAudioProcessingChanged,
  onFavoritesChanged,
  onLibraryChanged,
  onLibraryScanCompleted,
  onLibraryScanProgress,
  onPlaybackQueueChanged,
  onPlaybackStateChanged,
  playbackClearUpcoming,
  playbackGetQueue,
  playbackGetState,
  playbackNext,
  playbackPause,
  playbackPlay,
  playbackPlayNext,
  playbackPlayQueuedTrack,
  playbackPrevious,
  playbackRemoveFromQueue,
  playbackResume,
  playbackSeek,
  playbackSetMute,
  playbackSetRepeat,
  playbackSetVolume,
  playbackToggleShuffle,
  playlistAddTracks,
  playlistCreate,
  playlistCustomize,
  playlistDelete,
  playlistGetMostPlayed,
  playlistGetTrackMembership,
  playlistGetTracks,
  playlistList,
  playlistPickCoverImage,
  playlistRemoveTrack,
  playlistRename,
  playlistReorderPlaylists,
  playlistSetMostPlayedCover,
  searchGlobal,
  settingsGet,
  settingsUpdate,
  systemGetUserGreeting,
  systemResetAppData,
  systemUninstallApp,
  getAppInfo,
  airGetDiagnostics,
  windowClose,
  windowIsMaximized,
  windowMinimize,
  windowToggleMaximize,
} from "./services/tauri.js";
import { AirWebcamTracker, formatCameraError } from "./air-tracker.js";

function formatTime(ms) {
  if (typeof ms !== "number" || !Number.isFinite(ms) || ms < 0) return "0:00";
  const totalSeconds = Math.floor(ms / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

function formatError(err) {
  if (!err) return "Unknown error";
  if (typeof err === "string") return err;
  if (typeof err === "object" && "message" in err) return String(err.message);
  return String(err);
}

// ============================================================================
// Fluted Glass Startup Loading Screen Controller
// ============================================================================

const RIB_FLEX_PATTERN = [
  0.94, 1.08, 0.91, 1.12, 0.96, 1.04, 0.89, 1.10,
  0.98, 1.05, 0.92, 1.14, 0.95, 1.02, 0.90, 1.09,
];
const RIB_TOP_STOPS = [36, 40, 34, 42, 37, 35, 41, 36, 39, 35, 43, 38, 34, 40, 36, 39];
const RIB_BOT_STOPS = [86, 90, 84, 92, 87, 85, 89, 86, 91, 85, 88, 92, 86, 89, 84, 88];
const RIB_GLOW_LEVELS = [0.03, 0.055, 0.025, 0.06, 0.04, 0.032, 0.05, 0.038];

function getPanelCount(viewportWidth) {
  const targetWidth = 54;
  return Math.max(15, Math.min(34, Math.round(viewportWidth / targetWidth)));
}

function buildFlutedPanels(container) {
  if (!container) return;
  const count = getPanelCount(window.innerWidth);
  if (container.childElementCount === count) return;

  const fragment = document.createDocumentFragment();
  const centerIndex = (count - 1) / 2;

  for (let i = 0; i < count; i += 1) {
    const panel = document.createElement("div");
    panel.className = "flute-panel";

    const flexWeight = RIB_FLEX_PATTERN[i % RIB_FLEX_PATTERN.length];
    const topStop = RIB_TOP_STOPS[i % RIB_TOP_STOPS.length];
    const botStop = RIB_BOT_STOPS[i % RIB_BOT_STOPS.length];
    const glow = RIB_GLOW_LEVELS[i % RIB_GLOW_LEVELS.length];

    const normalizedPos = i / Math.max(1, count - 1);
    const distFromCenter = Math.abs(i - centerIndex) / Math.max(1, centerIndex);
    const sheenDelay = (-normalizedPos * 14).toFixed(2);
    const sheenDuration = (15 + (i % 5) * 1.4 + distFromCenter * 2).toFixed(2);

    panel.style.setProperty("--rib-flex", String(flexWeight));
    panel.style.setProperty("--rib-top-stop", `${topStop}%`);
    panel.style.setProperty("--rib-bot-stop", `${botStop}%`);
    panel.style.setProperty("--rib-glow", String(glow));
    panel.style.setProperty("--sheen-delay", `${sheenDelay}s`);
    panel.style.setProperty("--sheen-duration", `${sheenDuration}s`);

    fragment.appendChild(panel);
  }

  container.replaceChildren(fragment);
}

function getTimeOfDayGreeting() {
  const hour = new Date().getHours();
  if (hour >= 4 && hour < 12) return "Good morning";
  if (hour >= 12 && hour < 17) return "Good afternoon";
  if (hour >= 17 && hour < 22) return "Good evening";
  return "Welcome";
}

async function initApp() {
  // AURELIS Fluted Glass Startup Screen Elements
  const aurelisStartup = document.getElementById("aurelis-startup");
  const flutedPanels = document.getElementById("flutedPanels");
  const greetingText = document.getElementById("greetingText");
  const startupStatus = document.getElementById("startupStatus");
  const startupIndicator = document.getElementById("startupIndicator");
  const startupError = document.getElementById("startupError");
  const startupErrorText = document.getElementById("startupErrorText");
  const btnStartupRetry = document.getElementById("btn-startup-retry");

  if (flutedPanels) {
    buildFlutedPanels(flutedPanels);
    let resizeTimer = 0;
    window.addEventListener(
      "resize",
      () => {
        window.clearTimeout(resizeTimer);
        resizeTimer = window.setTimeout(() => {
          buildFlutedPanels(flutedPanels);
        }, 120);
      },
      { passive: true }
    );
  }

  // Frameless Window Controls
  const appFrame = document.getElementById("app-frame");
  const winMinimize = document.getElementById("win-minimize");
  const winMaximize = document.getElementById("win-maximize");
  const winClose = document.getElementById("win-close");
  const startupWinMinimize = document.getElementById("startup-win-minimize");
  const startupWinMaximize = document.getElementById("startup-win-maximize");
  const startupWinClose = document.getElementById("startup-win-close");

  // Views & Navigation
  const mainContentEl = document.querySelector(".main-content");
  const navItems = Array.from(document.querySelectorAll(".nav-item"));
  const views = {
    home: document.getElementById("view-home"),
    library: document.getElementById("view-library"),
    playlists: document.getElementById("view-playlists"),
    playlistDetail: document.getElementById("view-playlist-detail"),
    recent: document.getElementById("view-recent"),
    collection: document.getElementById("view-collection"),
    favorites: document.getElementById("view-favorites"),
    artists: document.getElementById("view-artists"),
    artistDetail: document.getElementById("view-artist-detail"),
    albums: document.getElementById("view-albums"),
    albumDetail: document.getElementById("view-album-detail"),
    settings: document.getElementById("view-settings"),
  };

  // Settings & AURELIS AIR DOM
  const settingsAirCard = document.getElementById("settings-air-card");
  const airCardToggle = document.getElementById("air-card-toggle");
  const airCardBody = document.getElementById("air-card-body");
  const btnAirAccordionChevron = document.getElementById("btn-air-accordion-chevron");
  const settingsReducedMotionToggle = document.getElementById("settings-reduced-motion-toggle");
  const settingsScanStartupToggle = document.getElementById("settings-scan-startup-toggle");
  const airEnableToggle = document.getElementById("air-enable-toggle");
  const airEnableLabel = document.getElementById("air-enable-label");
  const airEngineStatusBadge = document.getElementById("air-engine-status-badge");
  const airCameraNotice = document.getElementById("air-camera-notice");
  const airModeWebcamBtn = document.getElementById("air-mode-webcam");
  const airModePhoneBtn = document.getElementById("air-mode-phone");
  const airWebcamControls = document.getElementById("air-webcam-controls");
  const airWebcamDeviceSelect = document.getElementById("air-webcam-device-select");
  const btnAirCalibrate = document.getElementById("btn-air-calibrate");
  const airWebcamVideo = document.getElementById("air-webcam-video");
  const airWebcamCanvas = document.getElementById("air-webcam-canvas");
  const airTelCamera = document.getElementById("air-tel-camera");
  const airTelDevice = document.getElementById("air-tel-device");
  const airTelHand = document.getElementById("air-tel-hand");
  const airTelShortcut = document.getElementById("air-tel-shortcut");
  const airCalibrationStatus = document.getElementById("air-calibration-status");
  const airPhoneControls = document.getElementById("air-phone-controls");
  const btnAirPhonePair = document.getElementById("btn-air-phone-pair");
  const btnAirPhoneReconnect = document.getElementById("btn-air-phone-reconnect");
  const btnAirPhoneDisconnect = document.getElementById("btn-air-phone-disconnect");
  const btnAirPhoneForget = document.getElementById("btn-air-phone-forget");
  const airPhonePairedCard = document.getElementById("air-phone-paired-card");
  const airPhonePairedInfo = document.getElementById("air-phone-paired-info");
  const airQrWrap = document.getElementById("air-qr-wrap");
  const airQrContainer = document.getElementById("air-qr-container");
  const airQrMeta = document.getElementById("air-qr-meta");
  const airPairingUrlEl = document.getElementById("air-pairing-url");
  const airCaUrlEl = document.getElementById("air-ca-url");
  const airSensitivitySlider = document.getElementById("air-sensitivity-slider");
  const airSensitivityValue = document.getElementById("air-sensitivity-value");
  const airShortcutDisplay = document.getElementById("air-shortcut-display");
  const btnAirChangeShortcut = document.getElementById("btn-air-change-shortcut");
  const btnAirResetShortcut = document.getElementById("btn-air-reset-shortcut");
  const airShortcutConflictWarning = document.getElementById("air-shortcut-conflict-warning");
  const airHowtoStatusSummary = document.getElementById("air-howto-status-summary");
  const btnAirLearnGestures = document.getElementById("btn-air-learn-gestures");
  const btnAirStartOnboarding = document.getElementById("btn-air-start-onboarding");
  const airGuidePanel = document.getElementById("air-guide-panel");
  const btnAirCloseGuide = document.getElementById("btn-air-close-guide");
  const airGuideSyncBanner = document.getElementById("air-guide-sync-banner");
  const airGestureGrid = document.getElementById("air-gesture-grid");
  const airGuideModeDetails = document.getElementById("air-guide-mode-details");
  const airOnboardingPanel = document.getElementById("air-onboarding-panel");
  const btnAirSkipOnboarding = document.getElementById("btn-air-skip-onboarding");
  const airOnboardingStepBody = document.getElementById("air-onboarding-step-body");
  const btnAirOnboardPrev = document.getElementById("btn-air-onboard-prev");
  const btnAirOnboardNext = document.getElementById("btn-air-onboard-next");
  const airStepPills = Array.from(document.querySelectorAll(".air-step-pill[data-air-step]"));

  // Milestone 5 Views DOM
  const favoritesCountEl = document.getElementById("favorites-count");
  const favoritesSortSelect = document.getElementById("favorites-sort-select");
  const btnFavoritesShuffle = document.getElementById("btn-favorites-shuffle");
  const btnFavoritesPlayAll = document.getElementById("btn-favorites-play-all");
  const favoritesEmptyEl = document.getElementById("favorites-empty");
  const btnFavoritesGoLibrary = document.getElementById("btn-favorites-go-library");
  const favoritesTrackListEl = document.getElementById("favorites-track-list");

  const artistsCountEl = document.getElementById("artists-count");
  const artistsEmptyEl = document.getElementById("artists-empty");
  const artistsGridEl = document.getElementById("artists-grid");

  const btnArtistDetailBack = document.getElementById("btn-artist-detail-back");
  const artistDetailArt = document.getElementById("artist-detail-art");
  const artistDetailName = document.getElementById("artist-detail-name");
  const artistDetailStats = document.getElementById("artist-detail-stats");
  const btnArtistPlayAll = document.getElementById("btn-artist-play-all");
  const btnArtistShuffle = document.getElementById("btn-artist-shuffle");
  const artistDetailAlbumsSection = document.getElementById("artist-detail-albums-section");
  const artistDetailAlbumsGrid = document.getElementById("artist-detail-albums-grid");
  const artistDetailTracksEl = document.getElementById("artist-detail-tracks");

  const albumsCountEl = document.getElementById("albums-count");
  const albumsEmptyEl = document.getElementById("albums-empty");
  const albumsGridEl = document.getElementById("albums-grid");

  const btnAlbumDetailBack = document.getElementById("btn-album-detail-back");
  const albumDetailArt = document.getElementById("album-detail-art");
  const albumDetailTitle = document.getElementById("album-detail-title");
  const btnAlbumDetailArtist = document.getElementById("btn-album-detail-artist");
  const albumDetailYear = document.getElementById("album-detail-year");
  const albumDetailStats = document.getElementById("album-detail-stats");
  const btnAlbumPlay = document.getElementById("btn-album-play");
  const btnAlbumShuffle = document.getElementById("btn-album-shuffle");
  const albumDetailTracksEl = document.getElementById("album-detail-tracks");

  // Home Elements
  const btnNavBack = document.getElementById("btn-nav-back");
  const btnNavForward = document.getElementById("btn-nav-forward");
  const homeSearchInput = document.getElementById("home-search-input");
  const homeSearchResults = document.getElementById("home-search-results");
  const btnNotifications = document.getElementById("btn-notifications");
  const notificationsPopover = document.getElementById("notifications-popover");
  const notificationsList = document.getElementById("notifications-list");

  const homeHeroPopulated = document.getElementById("home-hero-populated");
  const homeHeroOnboarding = document.getElementById("home-hero-onboarding");
  const heroVinyl = document.getElementById("hero-vinyl");
  const homeHeroArt = document.getElementById("home-hero-art");
  const homeHeroEyebrow = document.getElementById("home-hero-eyebrow");
  const btnHeroFavourite = document.getElementById("btn-hero-favourite");
  const btnHeroDelete = document.getElementById("btn-hero-delete");
  const homeHeroTitle = document.getElementById("home-hero-title");
  const homeHeroArtist = document.getElementById("home-hero-artist");
  const homeHeroMeta = document.getElementById("home-hero-meta");
  const btnHeroPrev = document.getElementById("btn-hero-prev");
  const btnHeroPlay = document.getElementById("btn-hero-play");
  const btnHeroNext = document.getElementById("btn-hero-next");
  const btnHeroShuffle = document.getElementById("btn-hero-shuffle");
  const btnHeroRepeat = document.getElementById("btn-hero-repeat");
  const heroRepeatOneBadge = document.getElementById("hero-repeat-one-badge");
  const btnHeroLibrary = document.getElementById("btn-hero-library");
  const heroWaveform = document.getElementById("hero-waveform");
  const heroTimeCurrent = document.getElementById("hero-time-current");
  const heroTimeDuration = document.getElementById("hero-time-duration");
  const heroSeekSlider = document.getElementById("hero-seek-slider");
  const btnHomeAddMusic = document.getElementById("btn-home-add-music");
  const btnHomeGoLibrary = document.getElementById("btn-home-go-library");
  const homeMadeForYou = document.getElementById("home-made-for-you");
  const btnRefreshDiscovery = document.getElementById("btn-refresh-discovery");
  const homeRecentlyAdded = document.getElementById("home-recently-added");
  const btnHomeViewAdded = document.getElementById("btn-home-view-added");
  const homeMyPlaylistsScroll = document.getElementById("home-my-playlists-scroll");
  const homeMyPlaylistsState = document.getElementById("home-my-playlists-state");
  const homeMyPlaylistsGrid = document.getElementById("home-my-playlists-grid");
  const btnHomeViewPlaylists = document.getElementById("btn-home-view-playlists");
  const homePopularScroll = document.getElementById("home-popular-scroll");
  const btnHomeViewPopular = document.getElementById("btn-home-view-popular");
  const homeRecentRow = document.getElementById("home-recent-row");
  const btnHomeViewRecent = document.getElementById("btn-home-view-recent");
  const homePopularList = document.getElementById("home-popular-list");

  // Recently Played page
  const recentEmpty = document.getElementById("recent-empty");
  const recentPageList = document.getElementById("recent-page-list");

  // Playlists Overview page
  const playlistsCountEl = document.getElementById("playlists-count");
  const playlistsMyCountEl = document.getElementById("playlists-my-count");
  const btnCreatePlaylist = document.getElementById("btn-create-playlist");
  const btnEmptyCreatePlaylist = document.getElementById("btn-empty-create-playlist");
  const playlistsFeedback = document.getElementById("playlists-feedback");
  const playlistsFeedbackText = document.getElementById("playlists-feedback-text");
  const btnPlaylistsRetry = document.getElementById("btn-playlists-retry");
  const playlistsLoading = document.getElementById("playlists-loading");
  const playlistsMySection = document.getElementById("playlists-my-section");
  const playlistsEmpty = document.getElementById("playlists-empty");
  const playlistsCustomGrid = document.getElementById("playlists-custom-grid");
  const playlistsSmartSection = document.getElementById("playlists-smart-section");
  const playlistsSmartGrid = document.getElementById("playlists-smart-grid");

  // Playlist Modals & Context Menu
  const playlistNameModal = document.getElementById("playlist-name-modal");
  const playlistNameForm = document.getElementById("playlist-name-form");
  const playlistNameModalTitle = document.getElementById("playlist-name-modal-title");
  const playlistNameModalSubtitle = document.getElementById("playlist-name-modal-subtitle");
  const playlistNameInput = document.getElementById("playlist-name-input");
  const playlistNameError = document.getElementById("playlist-name-error");
  const btnClosePlaylistName = document.getElementById("btn-close-playlist-name");
  const btnCancelPlaylistName = document.getElementById("btn-cancel-playlist-name");
  const btnSubmitPlaylistName = document.getElementById("btn-submit-playlist-name");

  const playlistDeleteModal = document.getElementById("playlist-delete-modal");
  const playlistDeleteModalSubtitle = document.getElementById("playlist-delete-modal-subtitle");
  const playlistDeleteModalMessage = document.getElementById("playlist-delete-modal-message");
  const btnClosePlaylistDelete = document.getElementById("btn-close-playlist-delete");
  const btnCancelPlaylistDelete = document.getElementById("btn-cancel-playlist-delete");
  const btnConfirmPlaylistDelete = document.getElementById("btn-confirm-playlist-delete");

  const playlistCustomizeModal = document.getElementById("playlist-customize-modal");
  const playlistCustomizeForm = document.getElementById("playlist-customize-form");
  const playlistCustomizeModalSubtitle = document.getElementById("playlist-customize-modal-subtitle");
  const playlistCustomizePreview = document.getElementById("playlist-customize-preview");
  const playlistCustomizePreviewFallback = document.getElementById(
    "playlist-customize-preview-fallback",
  );
  const btnCustomizeChangeCover = document.getElementById("btn-customize-change-cover");
  const btnCustomizeRemoveCover = document.getElementById("btn-customize-remove-cover");
  const playlistCustomizeNameInput = document.getElementById("playlist-customize-name-input");
  const playlistCustomizeError = document.getElementById("playlist-customize-error");
  const btnClosePlaylistCustomize = document.getElementById("btn-close-playlist-customize");
  const btnCancelPlaylistCustomize = document.getElementById("btn-cancel-playlist-customize");
  const btnSubmitPlaylistCustomize = document.getElementById("btn-submit-playlist-customize");

  const playlistContextMenu = document.getElementById("playlist-context-menu");

  const playlistAddSongsModal = document.getElementById("playlist-add-songs-modal");
  const playlistAddSongsSubtitle = document.getElementById("playlist-add-songs-subtitle");
  const playlistAddSongsSearch = document.getElementById("playlist-add-songs-search");
  const playlistAddSongsSelectedCount = document.getElementById(
    "playlist-add-songs-selected-count",
  );
  const playlistAddSongsError = document.getElementById("playlist-add-songs-error");
  const playlistAddSongsEmpty = document.getElementById("playlist-add-songs-empty");
  const playlistAddSongsEmptyText = document.getElementById("playlist-add-songs-empty-text");
  const playlistAddSongsList = document.getElementById("playlist-add-songs-list");
  const btnClosePlaylistAddSongs = document.getElementById("btn-close-playlist-add-songs");
  const btnCancelPlaylistAddSongs = document.getElementById("btn-cancel-playlist-add-songs");
  const btnSubmitPlaylistAddSongs = document.getElementById("btn-submit-playlist-add-songs");

  // Smart Collection page
  const btnCollectionBack = document.getElementById("btn-collection-back");
  const collectionEyebrow = document.querySelector("#view-collection .hero-eyebrow");
  const collectionCollage = document.getElementById("collection-collage");
  const collectionTitle = document.getElementById("collection-title");
  const collectionDesc = document.getElementById("collection-desc");
  const collectionCount = document.getElementById("collection-count");
  const btnPlayCollection = document.getElementById("btn-play-collection");
  const collectionTrackList = document.getElementById("collection-track-list");

  // Cinematic Playlist Detail page (Milestone 4, Phase 4.3)
  const playlistDetailBgMedia = document.getElementById("playlist-detail-bg-media");
  const playlistDetailVinyl = document.getElementById("playlist-detail-vinyl");
  const playlistDetailVinylLabel = document.getElementById("playlist-detail-vinyl-label");
  const playlistDetailVinylFallback = document.getElementById("playlist-detail-vinyl-fallback");
  const btnPlaylistDetailBack = document.getElementById("btn-playlist-detail-back");
  const playlistDetailType = document.getElementById("playlist-detail-type");
  const playlistDetailReadonlyPill = document.getElementById("playlist-detail-readonly-pill");
  const playlistDetailTitle = document.getElementById("playlist-detail-title");
  const playlistDetailCount = document.getElementById("playlist-detail-count");
  const playlistDetailDuration = document.getElementById("playlist-detail-duration");
  const playlistDetailDesc = document.getElementById("playlist-detail-desc");
  const btnPlaylistDetailPlay = document.getElementById("btn-playlist-detail-play");
  const btnPlaylistDetailShuffle = document.getElementById("btn-playlist-detail-shuffle");
  const btnPlaylistDetailAddSongs = document.getElementById("btn-playlist-detail-add-songs");
  const playlistDetailFeedback = document.getElementById("playlist-detail-feedback");
  const playlistDetailFeedbackText = document.getElementById("playlist-detail-feedback-text");
  const btnPlaylistDetailRetry = document.getElementById("btn-playlist-detail-retry");
  const playlistDetailLoading = document.getElementById("playlist-detail-loading");
  const playlistDetailEmpty = document.getElementById("playlist-detail-empty");
  const playlistDetailEmptyTitle = document.getElementById("playlist-detail-empty-title");
  const playlistDetailEmptyCopy = document.getElementById("playlist-detail-empty-copy");
  const playlistDetailTracksShell = document.getElementById("playlist-detail-tracks-shell");
  const playlistDetailTrackList = document.getElementById("playlist-detail-track-list");

  // Right Floating Dock
  const dockShell = document.getElementById("dock-shell");
  const dockViewport = document.getElementById("dock-viewport");
  const dockTrack = document.getElementById("dock-track");
  const dockScrollUp = document.getElementById("dock-scroll-up");
  const dockScrollDown = document.getElementById("dock-scroll-down");
  const dockIconButtons = Array.from(document.querySelectorAll(".dock-icon-btn"));
  const dockPanelTitle = document.getElementById("dock-panel-title");
  const dockPanelBadge = document.getElementById("dock-panel-badge");
  const dockPanelBody = document.getElementById("dock-panel-body");
  const dockBackBtn = document.getElementById("dock-back-btn");

  // Your Library Elements
  const trackCountEl = document.getElementById("track-count");
  const folderCountEl = document.getElementById("folder-count");
  const libraryFilterInput = document.getElementById("library-filter-input");
  const librarySortSelect = document.getElementById("library-sort-select");
  const btnLibraryRandomPlay = document.getElementById("btn-library-random-play");
  const btnLibraryDeleteMode = document.getElementById("btn-library-delete-mode");
  const btnToggleFolders = document.getElementById("btn-toggle-folders");
  const btnRescan = document.getElementById("btn-rescan");
  const btnAddMusic = document.getElementById("btn-add-music");
  const btnEmptyAddMusic = document.getElementById("btn-empty-add-music");
  const addMusicModal = document.getElementById("add-music-modal");
  const btnCloseAddMusic = document.getElementById("btn-close-add-music");
  const btnChooseFiles = document.getElementById("btn-choose-files");
  const btnChooseFolder = document.getElementById("btn-choose-folder");
  const foldersPanel = document.getElementById("folders-panel");
  const foldersList = document.getElementById("folders-list");
  const scanBanner = document.getElementById("scan-banner");
  const scanStatusTitle = document.getElementById("scan-status-title");
  const scanStatusDetail = document.getElementById("scan-status-detail");
  const btnCancelScan = document.getElementById("btn-cancel-scan");
  const feedbackBanner = document.getElementById("library-feedback");
  const librarySelectionBar = document.getElementById("library-selection-bar");
  const selectionCountEl = document.getElementById("selection-count");
  const btnSelectionAll = document.getElementById("btn-selection-all");
  const btnSelectionClear = document.getElementById("btn-selection-clear");
  const btnSelectionDelete = document.getElementById("btn-selection-delete");
  const loadingEl = document.getElementById("library-loading");
  const emptyEl = document.getElementById("library-empty");
  const tableWrapEl = document.getElementById("library-table-wrap");
  const trackListEl = document.getElementById("track-list");

  // Delete Confirmation Modal
  const deleteConfirmModal = document.getElementById("delete-confirm-modal");
  const deleteModalTitle = document.getElementById("delete-modal-title");
  const deleteModalSubtitle = document.getElementById("delete-modal-subtitle");
  const deleteModalMessage = document.getElementById("delete-modal-message");
  const btnCloseDeleteModal = document.getElementById("btn-close-delete-modal");
  const btnCancelDelete = document.getElementById("btn-cancel-delete");
  const btnConfirmDelete = document.getElementById("btn-confirm-delete");

  // Import Review Modal
  const importModal = document.getElementById("import-modal");
  const importSummaryEl = document.getElementById("import-modal-summary");
  const importListEl = document.getElementById("import-candidates-list");
  const btnCloseImport = document.getElementById("btn-close-import");
  const btnConfirmImport = document.getElementById("btn-confirm-import");

  // Playback Bar
  const pbArtEl = document.getElementById("pb-art");
  const pbTitleEl = document.getElementById("pb-title");
  const pbArtistEl = document.getElementById("pb-artist");
  const btnBottomFavourite = document.getElementById("btn-bottom-favourite");
  const btnShuffle = document.getElementById("btn-shuffle");
  const prevBtn = document.getElementById("btn-prev");
  const primaryBtn = document.getElementById("btn-primary-playback");
  const nextBtn = document.getElementById("btn-next");
  const repeatBtn = document.getElementById("btn-repeat");
  const repeatOneBadge = document.getElementById("repeat-one-badge");
  const muteBtn = document.getElementById("btn-mute");
  const timelineWrap = document.getElementById("timeline-wrap");
  const seekTooltip = document.getElementById("seek-tooltip");
  const seekSlider = document.getElementById("seek-slider");
  const volumeSlider = document.getElementById("volume-slider");
  const timeCurrentEl = document.getElementById("time-current");
  const timeDurationEl = document.getElementById("time-duration");
  const volumeValueEl = document.getElementById("volume-value");

  // State
  let tracks = [];
  let folders = [];
  let madeForYouTracks = [];
  let recentlyAddedTracks = [];
  let recentTracks = [];
  let popularTracks = [];
  const favoriteTrackIds = new Set();
  let favoriteTracksList = [];
  let artistsList = [];
  let albumsList = [];
  let activeArtistDetail = null;
  let activeAlbumDetail = null;
  let latestQueueState = null;
  let latestAudioEngineState = null;
  let dspSyncTimer = null;
  let searchResultButtons = [];
  let searchKeyboardIndex = -1;
  const HEART_ICON_SVG = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/></svg>`;
  const QUEUE_NEXT_ICON_SVG = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path d="M4 6h12M4 11h10M4 16h7M17 13v6M14 16h6" stroke-linecap="round"/></svg>`;
  const selectedTrackIds = new Set();
  let lastSelectedAnchorId = null;
  let isLibraryDeletionMode = false;
  const DELETE_TRASH_ICON_SVG = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3 6h18M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2M19 6l-1 14a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1L5 6M10 11v6M14 11v6" stroke-linecap="round" stroke-linejoin="round" /></svg>`;
  let currentHeroTrack = null;
  let pendingDeleteTracks = [];
  let isDeleteInFlight = false;
  let lastHeroRenderKey = "";
  let currentSnapshot = null;
  let activePlaybackOrigin = null;
  let lastPlaybackErrorMessage = null;
  let appSettings = null;
  let activeCollection = null;
  let collectionReturnView = "home";
  let playlistDetailReturnView = "playlists";
  let activePlaylistDetail = null;
  let playlistDetailLoadSeq = 0;
  let lastDetailBackdropKey = "";
  let lastDetailVinylKey = "";
  let selectedDetailTrackId = null;
  let detailFeedbackTimer = null;
  let customPlaylists = [];
  let mostPlayedPlaylist = null;
  let playlistsLoaded = false;
  let isPlaylistsLoading = false;
  let playlistsLoadError = null;
  let playlistRefreshSeq = 0;
  let playlistNameModalMode = null;
  let playlistNameTargetId = null;
  let isPlaylistNameSubmitting = false;
  let pendingDeletePlaylist = null;
  let isPlaylistDeleteInFlight = false;
  let customizeTargetPlaylist = null;
  let customizeCoverMode = "keep";
  let customizeSelectedSourcePath = null;
  let customizeSelectedPreviewUrl = null;
  let isCustomizeSubmitting = false;
  let isCustomizePickingCover = false;
  let addSongsTargetPlaylistId = null;
  let addSongsTargetPlaylistName = "";
  let addSongsLibraryTracks = [];
  let addSongsMembershipMap = new Map();
  const addSongsSelectedIds = new Set();
  let isAddSongsLoading = false;
  let isAddSongsSubmitting = false;
  let addSongsLoadSeq = 0;
  let draggedPlaylistId = null;
  let playlistDropTarget = null;
  let activeContextMenuAnchor = null;
  let lastObservedTrackId = null;
  let isSeeking = false;
  let isActionInFlight = false;
  let isAdjustingVolume = false;
  let isVolumeSyncInFlight = false;
  let pendingVolumeValue = null;
  let playbackCommandSeq = 0;
  let pollTimer = null;
  let dockScrollIndex = 0;
  let activeDockPanel = null;
  let dockVolumeRefs = null;
  let searchDebounce = null;
  const navHistory = ["home"];
  let navHistoryIdx = 0;
  const notifications = [];
  const DOCK_MAX_INDEX = 2; // 5 items visible in viewport of 3
  const DOCK_STEP_PX = 66; // 50px icon + 16px gap
  let isRecordingShortcut = false;
  let isShortcutDetectionActive = false;
  let airSessionGen = 0;
  let visualizerRafId = null;
  let visualizerMode = "waveform"; // "waveform" | "spectrum" | "bars"
  const artworkCache = new Map();
  const unlisteners = [];

  function initHeroWaveform() {
    if (!heroWaveform) return;
    heroWaveform.innerHTML = "";
    // 38 waveform bars matching natural audio spectrum profile
    const heights = [
      6, 10, 14, 18, 12, 16, 24, 28, 20, 26, 34, 30, 22, 28, 38, 42, 36, 32,
      40, 44, 38, 30, 36, 42, 34, 26, 32, 28, 22, 26, 20, 16, 22, 18, 14, 10, 8, 6
    ];
    for (let i = 0; i < heights.length; i++) {
      const bar = document.createElement("span");
      bar.style.height = `${heights[i]}px`;
      bar.style.animationDelay = `${(i * 0.04).toFixed(2)}s`;
      heroWaveform.appendChild(bar);
    }
  }

  function pushNotification(text) {
    notifications.unshift(text);
    if (notifications.length > 8) notifications.pop();
    renderNotifications();
  }

  function renderNotifications() {
    notificationsList.innerHTML = "";
    if (notifications.length === 0) {
      const li = document.createElement("li");
      li.textContent = "No recent library or playback notifications.";
      notificationsList.appendChild(li);
      return;
    }
    for (const msg of notifications) {
      const li = document.createElement("li");
      li.textContent = msg;
      notificationsList.appendChild(li);
    }
  }

  function showFeedback(message) {
    if (!message) {
      feedbackBanner.textContent = "";
      feedbackBanner.hidden = true;
    } else {
      feedbackBanner.textContent = message;
      feedbackBanner.hidden = false;
    }
  }

  async function resolveArtworkUrl(hash) {
    if (!hash) return null;
    if (artworkCache.has(hash)) return artworkCache.get(hash);
    try {
      const url = await libraryGetArtwork(hash);
      artworkCache.set(hash, url ?? null);
      return url ?? null;
    } catch {
      return null;
    }
  }

  function setArtImage(container, hash, fallback = "♪") {
    const key = hash ?? "";
    if (container.dataset.artHash === key && container.dataset.artLoaded === "1") {
      return;
    }
    container.dataset.artHash = key;
    if (!hash) {
      container.dataset.artLoaded = "1";
      container.textContent = fallback;
      return;
    }
    container.dataset.artLoaded = "0";
    resolveArtworkUrl(hash).then((url) => {
      if (container.dataset.artHash !== key) return;
      container.dataset.artLoaded = "1";
      if (!url) {
        container.textContent = fallback;
        return;
      }
      container.innerHTML = "";
      const img = document.createElement("img");
      img.alt = "";
      img.src = url;
      container.appendChild(img);
    });
  }

  // --- Navigation with Back / Forward History ---
  function navigateTo(viewName, recordHistory = true) {
    if (!views[viewName]) return;
    if (viewName === "playlistDetail" && !activePlaylistDetail) {
      viewName = "playlists";
    }
    if (viewName === "artistDetail" && !activeArtistDetail) {
      viewName = "artists";
    }
    if (viewName === "albumDetail" && !activeAlbumDetail) {
      viewName = "albums";
    }
    closePlaylistContextMenu();
    if (recordHistory && navHistory[navHistoryIdx] !== viewName) {
      navHistory.splice(navHistoryIdx + 1);
      navHistory.push(viewName);
      navHistoryIdx = navHistory.length - 1;
    }
    for (const [key, el] of Object.entries(views)) {
      el.hidden = key !== viewName;
    }
    mainContentEl?.classList.toggle("is-playlist-detail-active", viewName === "playlistDetail");
    for (const item of navItems) {
      const isMatch =
        item.dataset.view === viewName ||
        (viewName === "playlistDetail" && item.dataset.view === "playlists") ||
        (viewName === "artistDetail" && item.dataset.view === "artists") ||
        (viewName === "albumDetail" && item.dataset.view === "albums");
      item.classList.toggle("is-active", isMatch);
    }
    btnNavBack.disabled = navHistoryIdx <= 0;
    btnNavForward.disabled = navHistoryIdx >= navHistory.length - 1;

    if (viewName === "home") {
      refreshPlaylists({ showLoading: !playlistsLoaded });
    } else if (viewName === "playlists") {
      refreshPlaylists({ showLoading: !playlistsLoaded });
    } else if (viewName === "playlistDetail" && activePlaylistDetail) {
      syncPlayingIndicators();
    } else if (viewName === "favorites") {
      refreshFavorites();
    } else if (viewName === "artists") {
      refreshArtistsAndAlbums();
    } else if (viewName === "albums") {
      refreshArtistsAndAlbums();
    } else if (viewName === "settings") {
      renderSettingsAndAirUI();
    }
  }

  btnNavBack.addEventListener("click", () => {
    if (navHistoryIdx > 0) {
      navHistoryIdx -= 1;
      navigateTo(navHistory[navHistoryIdx], false);
    }
  });
  btnNavForward.addEventListener("click", () => {
    if (navHistoryIdx < navHistory.length - 1) {
      navHistoryIdx += 1;
      navigateTo(navHistory[navHistoryIdx], false);
    }
  });

  // --- Right Floating Dock ---
  function updateDockScroll() {
    dockTrack.style.transform = `translateY(-${dockScrollIndex * DOCK_STEP_PX}px)`;
    dockScrollUp.disabled = dockScrollIndex <= 0;
    dockScrollDown.disabled = dockScrollIndex >= DOCK_MAX_INDEX;
  }

  function stepDockScroll(delta) {
    const next = Math.max(0, Math.min(DOCK_MAX_INDEX, dockScrollIndex + delta));
    if (next !== dockScrollIndex) {
      dockScrollIndex = next;
      updateDockScroll();
    }
  }

  function renderDockPanel(panelId) {
    activeDockPanel = panelId;
    for (const btn of dockIconButtons) {
      btn.classList.toggle("is-active", btn.dataset.dockPanel === panelId);
    }

    if (!panelId) {
      dockVolumeRefs = null;
      if (visualizerRafId) {
        cancelAnimationFrame(visualizerRafId);
        visualizerRafId = null;
      }
      delete dockShell.dataset.activePanel;
      dockShell.classList.remove("is-panel-open");
      return;
    }

    dockVolumeRefs = null;
    if (visualizerRafId) {
      cancelAnimationFrame(visualizerRafId);
      visualizerRafId = null;
    }
    dockShell.dataset.activePanel = panelId;
    dockShell.classList.add("is-panel-open");
    dockPanelBody.innerHTML = "";

    const meta = {
      volume: { title: "Volume", live: true },
      equalizer: { title: "Equalizer", live: true },
      visualizer: { title: "Audio Visualizer", live: true },
      queue: { title: "Playback Queue", live: true },
      enhancements: { title: "Audio Enhancements", live: true },
      settings: { title: "Quick Settings", live: true },
    }[panelId];

    dockPanelTitle.textContent = meta.title;
    dockPanelBadge.textContent = meta.live ? "Active" : "Unavailable";
    dockPanelBadge.classList.toggle("dock-status-pill--live", meta.live);

    if (panelId === "volume") {
      const vol = Math.round((currentSnapshot?.volume ?? 0.85) * 100);
      const muted = Boolean(currentSnapshot?.muted);

      const row = document.createElement("div");
      row.className = "dock-setting-row";
      const label = document.createElement("span");
      label.textContent = "Master Volume";
      const val = document.createElement("span");
      val.className = "time-label";
      val.textContent = muted ? "Muted" : `${vol}%`;
      row.append(label, val);

      const slider = document.createElement("input");
      slider.type = "range";
      slider.className = "aurelis-slider";
      slider.min = "0";
      slider.max = "100";
      slider.value = String(vol);

      const muteToggle = document.createElement("button");
      muteToggle.type = "button";
      muteToggle.className = "btn btn--compact";
      muteToggle.textContent = muted ? "Unmute Audio" : "Mute Audio";

      dockVolumeRefs = { slider, val, muteToggle, isDragging: false };

      slider.addEventListener("pointerdown", () => {
        if (dockVolumeRefs) dockVolumeRefs.isDragging = true;
      });
      slider.addEventListener("input", () => {
        const nextVol = Number(slider.value) / 100;
        applyVolumeChange(nextVol);
      });
      slider.addEventListener("change", () => {
        if (dockVolumeRefs) dockVolumeRefs.isDragging = false;
      });
      slider.addEventListener("pointerup", () => {
        if (dockVolumeRefs) dockVolumeRefs.isDragging = false;
      });
      slider.addEventListener("pointercancel", () => {
        if (dockVolumeRefs) dockVolumeRefs.isDragging = false;
      });

      muteToggle.addEventListener("click", () => {
        applyMuteChange(!Boolean(currentSnapshot?.muted));
      });

      const note = document.createElement("p");
      note.className = "dock-unavailable-copy";
      note.textContent =
        latestAudioEngineState?.activeOutputDevice
          ? `Output: ${latestAudioEngineState.activeOutputDevice}`
          : "Using Windows default audio output device.";

      dockPanelBody.append(row, slider, muteToggle, note);
    } else if (panelId === "queue") {
      const loadingCopy = document.createElement("p");
      loadingCopy.className = "dock-unavailable-copy";
      loadingCopy.textContent = "Loading playback queue...";
      dockPanelBody.appendChild(loadingCopy);
      refreshQueueDockPanel();
    } else if (panelId === "equalizer") {
      const loadingCopy = document.createElement("p");
      loadingCopy.className = "dock-unavailable-copy";
      loadingCopy.textContent = "Loading equalizer DSP...";
      dockPanelBody.appendChild(loadingCopy);
      renderEqualizerDockPanel();
    } else if (panelId === "enhancements") {
      const loadingCopy = document.createElement("p");
      loadingCopy.className = "dock-unavailable-copy";
      loadingCopy.textContent = "Loading audio engine state...";
      dockPanelBody.appendChild(loadingCopy);
      renderEnhancementsDockPanel();
    } else if (panelId === "visualizer") {
      renderVisualizerDockPanel();
    } else if (panelId === "settings") {
      const rmRow = document.createElement("label");
      rmRow.className = "dock-setting-row";
      const rmText = document.createElement("span");
      rmText.textContent = "Reduced Motion";
      const rmCheck = document.createElement("input");
      rmCheck.type = "checkbox";
      rmCheck.checked = Boolean(appSettings?.reducedMotion);
      rmCheck.addEventListener("change", async () => {
        if (!appSettings) return;
        try {
          appSettings = await settingsUpdate({
            ...appSettings,
            reducedMotion: rmCheck.checked,
          });
          document.documentElement.dataset.reducedMotion = String(appSettings.reducedMotion);
        } catch (err) {
          showFeedback(formatError(err));
        }
      });
      rmRow.append(rmText, rmCheck);

      const openSettingsBtn = document.createElement("button");
      openSettingsBtn.type = "button";
      openSettingsBtn.id = "btn-dock-open-settings";
      openSettingsBtn.className = "btn btn--compact";
      openSettingsBtn.textContent = "Settings & AURELIS AIR";
      openSettingsBtn.addEventListener("click", () => {
        renderDockPanel(null);
        navigateTo("settings");
      });

      const note = document.createElement("p");
      note.className = "dock-unavailable-copy";
      note.textContent =
        "Preferences persist locally in SQLite (%LOCALAPPDATA%\\AURELIS\\data\\library.db).";

      dockPanelBody.append(rmRow, openSettingsBtn, note);
    } else {
      const copy = document.createElement("p");
      copy.className = "dock-unavailable-copy";
      copy.textContent =
        "Ambient audio-frame visualizer is unavailable in this build. Use the Equalizer, Queue, or Audio Enhancements panels for live controls.";
      dockPanelBody.appendChild(copy);
    }
  }

  function renderQueueDockState(queueState) {
    latestQueueState = queueState ?? null;
    if (activeDockPanel !== "queue") return;
    dockPanelBody.innerHTML = "";

    const scrollWrap = document.createElement("div");
    scrollWrap.className = "dock-panel-scroll";

    const currentLabelRow = document.createElement("div");
    currentLabelRow.className = "dock-queue-header-row";
    const curHeading = document.createElement("span");
    curHeading.textContent = "Now Playing";
    const modeTag = document.createElement("span");
    modeTag.textContent = queueState?.shuffle ? "Shuffled Order" : "Sequential";
    currentLabelRow.append(curHeading, modeTag);
    scrollWrap.appendChild(currentLabelRow);

    if (queueState?.currentTrack) {
      const cur = queueState.currentTrack;
      const curCard = document.createElement("div");
      curCard.className = "dock-queue-active";
      const artEl = document.createElement("div");
      artEl.className = "dock-queue-art";
      artEl.textContent = "♪";
      setArtImage(artEl, cur.artworkHash);
      const infoEl = document.createElement("div");
      infoEl.className = "dock-queue-info";
      const titleEl = document.createElement("div");
      titleEl.className = "dock-queue-title";
      titleEl.textContent = cur.title;
      const artistEl = document.createElement("div");
      artistEl.className = "dock-queue-artist";
      artistEl.textContent = cur.artist;
      infoEl.append(titleEl, artistEl);
      const durEl = document.createElement("span");
      durEl.className = "time-label";
      durEl.textContent = cur.durationMs != null ? formatTime(cur.durationMs) : "--:--";
      curCard.append(artEl, infoEl, durEl);
      scrollWrap.appendChild(curCard);
    } else {
      const noneCopy = document.createElement("p");
      noneCopy.className = "dock-unavailable-copy";
      noneCopy.textContent = "No track is currently active.";
      scrollWrap.appendChild(noneCopy);
    }

    const upcoming = Array.isArray(queueState?.upcomingTracks) ? queueState.upcomingTracks : [];
    const visibleUpcoming = upcoming.slice(0, 4);
    const upHeaderRow = document.createElement("div");
    upHeaderRow.className = "dock-queue-header-row";
    const upTitle = document.createElement("span");
    upTitle.textContent = upcoming.length > 4
      ? `Up Next (4 of ${upcoming.length})`
      : `Up Next (${upcoming.length})`;
    const clearBtn = document.createElement("button");
    clearBtn.type = "button";
    clearBtn.id = "btn-queue-clear-upcoming";
    clearBtn.className = "btn btn--compact";
    clearBtn.textContent = "Clear";
    clearBtn.disabled = upcoming.length === 0;
    clearBtn.addEventListener("click", async () => {
      try {
        const nextQ = await playbackClearUpcoming();
        renderQueueDockState(nextQ);
        pushNotification("Cleared upcoming playback queue.");
      } catch (err) {
        showFeedback(formatError(err));
      }
    });
    upHeaderRow.append(upTitle, clearBtn);
    scrollWrap.appendChild(upHeaderRow);

    if (upcoming.length === 0) {
      const emptyUp = document.createElement("p");
      emptyUp.className = "dock-unavailable-copy";
      emptyUp.textContent = "Queue is clear. Use + Play Next on any track to line it up next.";
      scrollWrap.appendChild(emptyUp);
    } else {
      const listEl = document.createElement("ul");
      listEl.id = "dock-queue-upcoming-list";
      listEl.className = "dock-queue-list";
      for (const track of visibleUpcoming) {
        const li = document.createElement("li");
        li.className = "dock-queue-item";
        li.dataset.trackId = track.id;

        const artEl = document.createElement("div");
        artEl.className = "dock-queue-art";
        artEl.textContent = "♪";
        setArtImage(artEl, track.artworkHash);

        const infoEl = document.createElement("div");
        infoEl.className = "dock-queue-info";
        const tEl = document.createElement("div");
        tEl.className = "dock-queue-title";
        tEl.textContent = track.title;
        const aEl = document.createElement("div");
        aEl.className = "dock-queue-artist";
        aEl.textContent = `${track.artist}${track.durationMs != null ? ` · ${formatTime(track.durationMs)}` : ""}`;
        infoEl.append(tEl, aEl);

        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "dock-queue-remove-btn";
        rmBtn.title = `Remove ${track.title} from queue`;
        rmBtn.setAttribute("aria-label", `Remove ${track.title} from queue`);
        rmBtn.textContent = "×";
        rmBtn.addEventListener("click", async (e) => {
          e.stopPropagation();
          try {
            const nextQ = await playbackRemoveFromQueue(track.id);
            renderQueueDockState(nextQ);
          } catch (err) {
            showFeedback(formatError(err));
          }
        });

        li.addEventListener("click", async () => {
          try {
            const snap = await playbackPlayQueuedTrack(track.id);
            renderPlaybackState(snap);
            refreshQueueDockPanel();
          } catch (err) {
            showFeedback(formatError(err));
          }
        });

        li.append(artEl, infoEl, rmBtn);
        listEl.appendChild(li);
      }
      scrollWrap.appendChild(listEl);
    }

    dockPanelBody.appendChild(scrollWrap);
  }

  async function refreshQueueDockPanel() {
    try {
      const q = await playbackGetQueue();
      renderQueueDockState(q);
    } catch (err) {
      if (activeDockPanel === "queue") {
        dockPanelBody.innerHTML = "";
        const errCopy = document.createElement("p");
        errCopy.className = "dock-unavailable-copy";
        errCopy.textContent = formatError(err);
        dockPanelBody.appendChild(errCopy);
      }
    }
  }

  function scheduleProcessingUpdate(nextProcessing) {
    if (latestAudioEngineState) {
      latestAudioEngineState = { ...latestAudioEngineState, settings: nextProcessing };
    }
    window.clearTimeout(dspSyncTimer);
    dspSyncTimer = window.setTimeout(async () => {
      try {
        const updated = await audioUpdateProcessing(nextProcessing);
        latestAudioEngineState = updated;
      } catch (err) {
        showFeedback(formatError(err));
      }
    }, 35);
  }

  function formatBandFreq(hz) {
    return hz >= 1000 ? `${(hz / 1000).toFixed(hz % 1000 === 0 ? 0 : 1)}k` : `${hz}`;
  }

  async function renderEqualizerDockPanel() {
    try {
      const state = await audioGetEngineState();
      latestAudioEngineState = state;
      if (activeDockPanel !== "equalizer") return;
      dockPanelBody.innerHTML = "";

      const scrollWrap = document.createElement("div");
      scrollWrap.className = "dock-panel-scroll";

      const settings = { ...state.settings, eqBandsDb: [...state.settings.eqBandsDb] };
      const bandsHz = state.bandFrequenciesHz ?? [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
      const presets = state.presets ?? [];

      const topRow = document.createElement("div");
      topRow.className = "dock-setting-row";
      const enableLabel = document.createElement("label");
      enableLabel.style.display = "inline-flex";
      enableLabel.style.alignItems = "center";
      enableLabel.style.gap = "8px";
      const enableCheck = document.createElement("input");
      enableCheck.type = "checkbox";
      enableCheck.id = "eq-enable-toggle";
      enableCheck.checked = Boolean(settings.eqEnabled);
      const enableText = document.createElement("span");
      enableText.textContent = settings.eqEnabled ? "EQ Active" : "EQ Bypassed";
      enableLabel.append(enableCheck, enableText);

      const resetBtn = document.createElement("button");
      resetBtn.type = "button";
      resetBtn.id = "btn-eq-reset";
      resetBtn.className = "btn btn--compact";
      resetBtn.textContent = "Reset Flat";
      topRow.append(enableLabel, resetBtn);

      const presetRow = document.createElement("div");
      presetRow.className = "eq-toolbar";
      const presetLabel = document.createElement("span");
      presetLabel.className = "dock-unavailable-copy";
      presetLabel.textContent = "Preset";
      const presetSelect = document.createElement("select");
      presetSelect.id = "eq-preset-select";
      presetSelect.className = "dock-select";
      for (const preset of presets) {
        const opt = document.createElement("option");
        opt.value = preset.name;
        opt.textContent = preset.name;
        presetSelect.appendChild(opt);
      }
      const customOpt = document.createElement("option");
      customOpt.value = "Custom";
      customOpt.textContent = "Custom";
      presetSelect.appendChild(customOpt);
      presetSelect.value = settings.eqPreset || "Flat";
      presetRow.append(presetLabel, presetSelect);

      const bandsGrid = document.createElement("div");
      bandsGrid.className = "eq-bands-grid";
      const bandSliderRefs = [];

      bandsHz.forEach((hz, idx) => {
        const col = document.createElement("div");
        col.className = "eq-band-col";
        const dbVal = Number(settings.eqBandsDb[idx] ?? 0);
        const dbSpan = document.createElement("span");
        dbSpan.className = "eq-band-db";
        dbSpan.textContent = `${dbVal >= 0 ? "+" : ""}${dbVal.toFixed(1)}`;

        const slider = document.createElement("input");
        slider.type = "range";
        slider.className = "aurelis-slider eq-band-slider";
        slider.min = "-12";
        slider.max = "12";
        slider.step = "0.5";
        slider.value = String(dbVal);
        slider.setAttribute("aria-label", `${hz} Hz gain`);

        const freqSpan = document.createElement("span");
        freqSpan.className = "eq-band-freq";
        freqSpan.textContent = formatBandFreq(hz);

        slider.addEventListener("input", () => {
          const val = Number(slider.value);
          settings.eqBandsDb[idx] = val;
          settings.eqPreset = "Custom";
          presetSelect.value = "Custom";
          dbSpan.textContent = `${val >= 0 ? "+" : ""}${val.toFixed(1)}`;
          scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
        });

        col.append(dbSpan, slider, freqSpan);
        bandsGrid.appendChild(col);
        bandSliderRefs.push({ slider, dbSpan });
      });

      enableCheck.addEventListener("change", () => {
        settings.eqEnabled = enableCheck.checked;
        enableText.textContent = settings.eqEnabled ? "EQ Active" : "EQ Bypassed";
        scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
      });

      presetSelect.addEventListener("change", () => {
        const chosen = presets.find((p) => p.name === presetSelect.value);
        if (!chosen) return;
        settings.eqPreset = chosen.name;
        settings.eqEnabled = true;
        enableCheck.checked = true;
        enableText.textContent = "EQ Active";
        settings.eqBandsDb = chosen.bandsDb.slice(0, bandsHz.length);
        bandSliderRefs.forEach((ref, i) => {
          const v = Number(settings.eqBandsDb[i] ?? 0);
          ref.slider.value = String(v);
          ref.dbSpan.textContent = `${v >= 0 ? "+" : ""}${v.toFixed(1)}`;
        });
        scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
      });

      resetBtn.addEventListener("click", async () => {
        try {
          const resetState = await audioResetEq();
          latestAudioEngineState = resetState;
          if (activeDockPanel === "equalizer") {
            renderEqualizerDockPanel();
          }
        } catch (err) {
          showFeedback(formatError(err));
        }
      });

      scrollWrap.append(topRow, presetRow, bandsGrid);
      dockPanelBody.appendChild(scrollWrap);
    } catch (err) {
      if (activeDockPanel === "equalizer") {
        dockPanelBody.innerHTML = "";
        const errCopy = document.createElement("p");
        errCopy.className = "dock-unavailable-copy";
        errCopy.textContent = formatError(err);
        dockPanelBody.appendChild(errCopy);
      }
    }
  }

  async function renderEnhancementsDockPanel() {
    try {
      const state = await audioGetEngineState();
      latestAudioEngineState = state;
      if (activeDockPanel !== "enhancements") return;
      dockPanelBody.innerHTML = "";

      const scrollWrap = document.createElement("div");
      scrollWrap.className = "dock-panel-scroll";

      const settings = { ...state.settings, eqBandsDb: [...state.settings.eqBandsDb] };

      // Bass Boost Card
      const bassCard = document.createElement("div");
      bassCard.className = "dock-enh-card";
      const bassRow = document.createElement("div");
      bassRow.className = "dock-setting-row";
      const bassLabel = document.createElement("span");
      bassLabel.textContent = "Bass Boost (100 Hz Shelf)";
      const bassVal = document.createElement("span");
      bassVal.className = "time-label";
      bassVal.textContent = `+${settings.bassBoostDb.toFixed(1)} dB`;
      bassRow.append(bassLabel, bassVal);
      const bassSlider = document.createElement("input");
      bassSlider.type = "range";
      bassSlider.id = "enh-bass-slider";
      bassSlider.className = "aurelis-slider";
      bassSlider.min = "0";
      bassSlider.max = "12";
      bassSlider.step = "0.5";
      bassSlider.value = String(settings.bassBoostDb);
      bassSlider.addEventListener("input", () => {
        settings.bassBoostDb = Number(bassSlider.value);
        bassVal.textContent = `+${settings.bassBoostDb.toFixed(1)} dB`;
        scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
      });
      bassCard.append(bassRow, bassSlider);

      // Preamp + Limiter Card
      const preampCard = document.createElement("div");
      preampCard.className = "dock-enh-card";
      const preampRow = document.createElement("div");
      preampRow.className = "dock-setting-row";
      const preampLabel = document.createElement("span");
      preampLabel.textContent = "Preamp Gain";
      const preampVal = document.createElement("span");
      preampVal.className = "time-label";
      preampVal.textContent = `${settings.preampDb >= 0 ? "+" : ""}${settings.preampDb.toFixed(1)} dB`;
      preampRow.append(preampLabel, preampVal);
      const preampSlider = document.createElement("input");
      preampSlider.type = "range";
      preampSlider.id = "enh-preamp-slider";
      preampSlider.className = "aurelis-slider";
      preampSlider.min = "-12";
      preampSlider.max = "12";
      preampSlider.step = "0.5";
      preampSlider.value = String(settings.preampDb);
      preampSlider.addEventListener("input", () => {
        settings.preampDb = Number(preampSlider.value);
        preampVal.textContent = `${settings.preampDb >= 0 ? "+" : ""}${settings.preampDb.toFixed(1)} dB`;
        scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
      });

      const limiterRow = document.createElement("label");
      limiterRow.className = "dock-setting-row";
      const limiterText = document.createElement("span");
      limiterText.textContent = "Anti-Clipping Soft Limiter";
      const limiterCheck = document.createElement("input");
      limiterCheck.type = "checkbox";
      limiterCheck.id = "enh-limiter-toggle";
      limiterCheck.checked = Boolean(settings.softLimiterEnabled);
      limiterCheck.addEventListener("change", () => {
        settings.softLimiterEnabled = limiterCheck.checked;
        scheduleProcessingUpdate({ ...settings, eqBandsDb: [...settings.eqBandsDb] });
      });
      limiterRow.append(limiterText, limiterCheck);
      preampCard.append(preampRow, preampSlider, limiterRow);

      // Output Device Card
      const devCard = document.createElement("div");
      devCard.className = "dock-enh-card";
      const devLabel = document.createElement("span");
      devLabel.className = "dock-setting-row";
      devLabel.textContent = "Audio Output Device";
      const devSelect = document.createElement("select");
      devSelect.id = "enh-output-device-select";
      devSelect.className = "dock-select";
      const defaultOpt = document.createElement("option");
      defaultOpt.value = "";
      defaultOpt.textContent = "System Default Output";
      devSelect.appendChild(defaultOpt);
      for (const dev of state.outputDevices ?? []) {
        const opt = document.createElement("option");
        opt.value = dev.name;
        opt.textContent = dev.isDefault ? `${dev.name} (Default)` : dev.name;
        devSelect.appendChild(opt);
      }
      devSelect.value = settings.outputDeviceName ?? "";
      devSelect.addEventListener("change", async () => {
        try {
          const nextState = await audioSetOutputDevice(devSelect.value || null);
          latestAudioEngineState = nextState;
          if (activeDockPanel === "enhancements") {
            renderEnhancementsDockPanel();
          }
        } catch (err) {
          showFeedback(formatError(err));
        }
      });
      devCard.append(devLabel, devSelect);

      if (state.outputFallbackNotice) {
        const noticeEl = document.createElement("div");
        noticeEl.className = "dock-notice-banner";
        noticeEl.textContent = state.outputFallbackNotice;
        devCard.appendChild(noticeEl);
      }

      // Honest Loudness Normalization status card
      const loudCard = document.createElement("div");
      loudCard.className = "dock-enh-card";
      const loudRow = document.createElement("div");
      loudRow.className = "dock-setting-row";
      const loudTitle = document.createElement("span");
      loudTitle.textContent = "Loudness Normalization";
      const loudPill = document.createElement("span");
      loudPill.className = "dock-status-pill";
      loudPill.textContent = "Unavailable";
      loudRow.append(loudTitle, loudPill);
      const loudCopy = document.createElement("p");
      loudCopy.className = "dock-unavailable-copy";
      loudCopy.textContent = state.loudnessNormalizationNote;
      loudCard.append(loudRow, loudCopy);

      // Reset Enhancements button
      const resetBtnWrap = document.createElement("div");
      resetBtnWrap.className = "dock-reset-btn-wrap";
      const resetBtn = document.createElement("button");
      resetBtn.type = "button";
      resetBtn.id = "btn-reset-enhancements";
      resetBtn.className = "btn btn--compact";
      resetBtn.textContent = "Reset to Defaults";
      resetBtn.addEventListener("click", async () => {
        try {
          const fresh = await audioResetEnhancements();
          latestAudioEngineState = fresh;
          renderEnhancementsDockPanel();
          pushNotification("Audio enhancements reset to Flat/0 dB defaults.");
        } catch (err) {
          showFeedback(formatError(err));
        }
      });
      resetBtnWrap.appendChild(resetBtn);

      scrollWrap.append(resetBtnWrap, bassCard, preampCard, devCard, loudCard);
      dockPanelBody.appendChild(scrollWrap);
    } catch (err) {
      if (activeDockPanel === "enhancements") {
        dockPanelBody.innerHTML = "";
        const errCopy = document.createElement("p");
        errCopy.className = "dock-unavailable-copy";
        errCopy.textContent = formatError(err);
        dockPanelBody.appendChild(errCopy);
      }
    }
  }

  dockViewport.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      stepDockScroll(e.deltaY > 0 ? 1 : -1);
    },
    { passive: false },
  );
  dockScrollUp.addEventListener("click", () => stepDockScroll(-1));
  dockScrollDown.addEventListener("click", () => stepDockScroll(1));
  for (const btn of dockIconButtons) {
    btn.addEventListener("click", () => renderDockPanel(btn.dataset.dockPanel));
  }
  dockBackBtn.addEventListener("click", () => renderDockPanel(null));
  updateDockScroll();

  function renderVisualizerDockPanel() {
    if (activeDockPanel !== "visualizer") return;
    dockPanelBody.innerHTML = "";

    const container = document.createElement("div");
    container.className = "dock-visualizer-container";

    const tabsWrap = document.createElement("div");
    tabsWrap.className = "dock-vis-tabs";

    const modes = [
      { id: "waveform", label: "Waveform" },
      { id: "spectrum", label: "Spectrum" },
      { id: "bars", label: "Bars" },
    ];

    for (const m of modes) {
      const tabBtn = document.createElement("button");
      tabBtn.type = "button";
      tabBtn.className = `dock-vis-tab${visualizerMode === m.id ? " is-active" : ""}`;
      tabBtn.textContent = m.label;
      tabBtn.addEventListener("click", () => {
        visualizerMode = m.id;
        for (const b of tabsWrap.children) {
          b.classList.remove("is-active");
        }
        tabBtn.classList.add("is-active");
      });
      tabsWrap.appendChild(tabBtn);
    }

    const canvasWrap = document.createElement("div");
    canvasWrap.className = "dock-vis-canvas-wrap";

    const canvas = document.createElement("canvas");
    canvas.className = "dock-vis-canvas";
    canvas.width = 320;
    canvas.height = 180;

    canvasWrap.append(canvas);
    container.append(tabsWrap, canvasWrap);
    dockPanelBody.appendChild(container);

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let lastFetchTime = 0;
    let cachedData = null;

    const renderLoop = async (now) => {
      if (activeDockPanel !== "visualizer") {
        visualizerRafId = null;
        return;
      }

      const reducedMotion = document.documentElement.dataset.reducedMotion === "true";

      // Fetch live visualizer data ~25-30 times/sec if playing
      if (!reducedMotion && now - lastFetchTime > 35) {
        lastFetchTime = now;
        try {
          cachedData = await audioGetVisualizerData();
        } catch {
          // Ignore IPC hiccup
        }
      }

      ctx.clearRect(0, 0, canvas.width, canvas.height);

      const isPlaying = Boolean(cachedData?.isPlaying);

      if (reducedMotion) {
        // Draw static minimalist bar
        ctx.fillStyle = "rgba(232, 176, 136, 0.4)";
        ctx.fillRect(20, canvas.height / 2 - 2, canvas.width - 40, 4);
      } else if (!isPlaying || !cachedData) {
        // Draw flat center line
        ctx.strokeStyle = "rgba(255, 255, 255, 0.15)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.moveTo(10, canvas.height / 2);
        ctx.lineTo(canvas.width - 10, canvas.height / 2);
        ctx.stroke();
      } else if (visualizerMode === "waveform") {
        const wave = cachedData.waveform || [];
        ctx.strokeStyle = "#e8b088";
        ctx.lineWidth = 2;
        ctx.shadowColor = "rgba(232, 176, 136, 0.5)";
        ctx.shadowBlur = 8;
        ctx.beginPath();

        const step = canvas.width / Math.max(1, wave.length - 1);
        const midY = canvas.height / 2;
        const amp = canvas.height * 0.42;

        for (let i = 0; i < wave.length; i++) {
          const x = i * step;
          const y = midY - wave[i] * amp;
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
        ctx.shadowBlur = 0;
      } else if (visualizerMode === "spectrum") {
        const spec = cachedData.spectrum || [];
        ctx.fillStyle = "rgba(232, 176, 136, 0.25)";
        ctx.strokeStyle = "#e8b088";
        ctx.lineWidth = 2;

        const step = canvas.width / Math.max(1, spec.length);
        ctx.beginPath();
        ctx.moveTo(0, canvas.height);

        for (let i = 0; i < spec.length; i++) {
          const x = i * step + step * 0.5;
          const h = spec[i] * (canvas.height - 20);
          const y = canvas.height - h;
          ctx.lineTo(x, y);
        }
        ctx.lineTo(canvas.width, canvas.height);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      } else if (visualizerMode === "bars") {
        const spec = cachedData.spectrum || [];
        const barCount = spec.length;
        const barWidth = (canvas.width - (barCount + 1) * 3) / barCount;
        for (let i = 0; i < barCount; i++) {
          const x = 3 + i * (barWidth + 3);
          const h = Math.max(3, spec[i] * (canvas.height - 24));
          const y = canvas.height - h - 12;

          const grad = ctx.createLinearGradient(0, y, 0, y + h);
          grad.addColorStop(0, "#f3cbb0");
          grad.addColorStop(1, "#c87848");
          ctx.fillStyle = grad;
          ctx.fillRect(x, y, barWidth, h);
        }
      }

      if (!reducedMotion) {
        visualizerRafId = requestAnimationFrame(renderLoop);
      }
    };

    visualizerRafId = requestAnimationFrame(renderLoop);
  }

  function getHeroDisplayedTrack() {
    if (tracks.length === 0) return null;
    return (
      currentSnapshot?.currentTrack ??
      (currentSnapshot?.currentTrackId ? tracks.find((t) => t.id === currentSnapshot.currentTrackId) : null) ??
      (currentSnapshot?.filePath ? tracks.find((t) => t.filePath === currentSnapshot.filePath) : null) ??
      recentTracks[0] ??
      tracks[0]
    );
  }

  function updateHeroPlaybackUI() {
    const activeTrack = getHeroDisplayedTrack();
    currentHeroTrack = activeTrack;

    if (!activeTrack) {
      lastHeroRenderKey = "";
      homeHeroPopulated.hidden = true;
      homeHeroOnboarding.hidden = false;
      if (btnHeroDelete) btnHeroDelete.disabled = true;
      return;
    }

    homeHeroOnboarding.hidden = true;
    homeHeroPopulated.hidden = false;
    if (btnHeroDelete) btnHeroDelete.disabled = false;

    const isActiveTrack =
      Boolean(currentSnapshot?.filePath) && currentSnapshot.filePath === activeTrack.filePath;
    const isActivePlaying = isActiveTrack && currentSnapshot?.status === "playing";

    homeHeroEyebrow.textContent = isActiveTrack
      ? `NOW PLAYING · ${currentSnapshot.status.toUpperCase()}`
      : "NOW PLAYING";

    const renderKey = `${activeTrack.id}:${activeTrack.title}:${activeTrack.artist}:${activeTrack.album}:${activeTrack.artworkHash ?? ""}`;
    if (lastHeroRenderKey !== renderKey) {
      lastHeroRenderKey = renderKey;
      homeHeroTitle.textContent = activeTrack.title;
      homeHeroArtist.textContent = `${activeTrack.artist}${activeTrack.album ? ` · ${activeTrack.album}` : ""}`;

      if (homeHeroMeta) {
        homeHeroMeta.innerHTML = "";
        const badges = [
          activeTrack.format ? activeTrack.format.toUpperCase() : "AUDIO",
          activeTrack.sampleRate ? `${(activeTrack.sampleRate / 1000).toFixed(1)} kHz` : null,
          activeTrack.durationMs != null ? formatTime(activeTrack.durationMs) : null,
        ].filter(Boolean);
        for (const b of badges) {
          const span = document.createElement("span");
          span.className = "hero-meta-pill";
          span.textContent = b;
          homeHeroMeta.appendChild(span);
        }
      }
      setArtImage(homeHeroArt, activeTrack.artworkHash);
    }

    if (btnHeroPlay) {
      btnHeroPlay.dataset.state = isActivePlaying ? "playing" : "paused";
      btnHeroPlay.setAttribute("aria-label", isActivePlaying ? "Pause" : "Play");
      btnHeroPlay.title = isActivePlaying ? "Pause (Space)" : "Play (Space)";
    }
    syncHeroAndBottomFavouriteState();
    heroWaveform.classList.toggle("is-animating", isActivePlaying);
    heroVinyl.classList.toggle("is-spinning", isActivePlaying);
  }

  function syncHeroAndBottomFavouriteState() {
    const heroId = currentHeroTrack?.id ?? null;
    const bottomId = currentSnapshot?.currentTrackId ?? heroId;
    const isHeroFav = Boolean(heroId && favoriteTrackIds.has(heroId));
    const isBottomFav = Boolean(bottomId && favoriteTrackIds.has(bottomId));
    if (btnHeroFavourite) {
      btnHeroFavourite.classList.toggle("is-favourite", isHeroFav);
      btnHeroFavourite.disabled = !heroId;
      btnHeroFavourite.title = isHeroFav ? "Remove from Favorites" : "Add to Favorites";
    }
    if (btnBottomFavourite) {
      btnBottomFavourite.classList.toggle("is-favourite", isBottomFav);
      btnBottomFavourite.disabled = !bottomId;
      btnBottomFavourite.title = isBottomFav ? "Remove from Favorites" : "Add to Favorites";
    }
  }

  function syncAllFavoriteButtons() {
    syncHeroAndBottomFavouriteState();
    for (const btn of document.querySelectorAll(".row-fav-btn[data-track-id]")) {
      const id = btn.dataset.trackId;
      const isFav = Boolean(id && favoriteTrackIds.has(id));
      btn.classList.toggle("is-favourite", isFav);
      btn.setAttribute("aria-pressed", String(isFav));
      btn.title = isFav ? "Remove from Favorites" : "Add to Favorites";
    }
  }

  async function handleToggleFavorite(trackId) {
    if (!trackId) return;
    try {
      const isNowFav = await favoritesToggle(trackId);
      if (isNowFav) {
        favoriteTrackIds.add(trackId);
      } else {
        favoriteTrackIds.delete(trackId);
      }
      syncAllFavoriteButtons();
      await refreshFavorites();
    } catch (err) {
      showFeedback(formatError(err));
    }
  }

  async function handlePlayNextTrack(track) {
    if (!track?.id) return;
    if (track.available === false) {
      showFeedback(`"${track.title}" is unavailable on disk.`);
      return;
    }
    try {
      const nextQueue = await playbackPlayNext(track.id);
      renderQueueDockState(nextQueue);
      pushNotification(`Queued "${track.title}" to play next.`);
    } catch (err) {
      showFeedback(formatError(err));
    }
  }

  function buildStandardTrackRow(track, contextIds, originSection) {
    const li = document.createElement("li");
    li.className = "track-row";
    li.dataset.trackId = track.id;
    li.dataset.filePath = track.filePath;
    if (
      (currentSnapshot?.currentTrackId && track.id === currentSnapshot.currentTrackId) ||
      (currentSnapshot?.filePath && track.filePath === currentSnapshot.filePath)
    ) {
      li.classList.add("is-playing");
    }
    if (track.available === false) li.classList.add("is-unavailable");

    const artCell = document.createElement("div");
    artCell.className = "track-art-cell";
    artCell.textContent = "♪";
    setArtImage(artCell, track.artworkHash);

    const titleWrap = document.createElement("div");
    titleWrap.className = "track-title-wrap";
    const titleSpan = document.createElement("span");
    titleSpan.className = "track-title";
    titleSpan.textContent = track.title;
    titleWrap.appendChild(titleSpan);

    const artistSpan = document.createElement("span");
    artistSpan.className = "track-cell-text";
    artistSpan.textContent = track.artist;

    const albumSpan = document.createElement("span");
    albumSpan.className = "track-cell-text";
    albumSpan.textContent = track.album;

    const durSpan = document.createElement("span");
    durSpan.className = "col-duration";
    durSpan.textContent = track.durationMs != null ? formatTime(track.durationMs) : "--:--";

    const actionsWrap = document.createElement("div");
    actionsWrap.className = "track-row-actions";

    const favBtn = document.createElement("button");
    favBtn.type = "button";
    favBtn.className = "row-fav-btn";
    favBtn.dataset.trackId = track.id;
    favBtn.innerHTML = HEART_ICON_SVG;
    const isFav = favoriteTrackIds.has(track.id);
    favBtn.classList.toggle("is-favourite", isFav);
    favBtn.setAttribute("aria-pressed", String(isFav));
    favBtn.title = isFav ? "Remove from Favorites" : "Add to Favorites";
    favBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      handleToggleFavorite(track.id);
    });

    const queueNextBtn = document.createElement("button");
    queueNextBtn.type = "button";
    queueNextBtn.className = "row-action-btn";
    queueNextBtn.disabled = track.available === false;
    queueNextBtn.title = `Play ${track.title} next`;
    queueNextBtn.setAttribute("aria-label", `Play ${track.title} next`);
    queueNextBtn.innerHTML = QUEUE_NEXT_ICON_SVG;
    queueNextBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      handlePlayNextTrack(track);
    });

    const playBtn = document.createElement("button");
    playBtn.type = "button";
    playBtn.className = "row-play-btn";
    playBtn.disabled = track.available === false;
    playBtn.title = `Play ${track.title}`;
    playBtn.setAttribute("aria-label", `Play ${track.title}`);
    playBtn.innerHTML = `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l10-6.5-10-6.5z"/></svg>`;
    playBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      playTrackById(track.id, contextIds, { section: originSection, trackId: track.id });
    });

    actionsWrap.append(favBtn, queueNextBtn, playBtn);

    li.addEventListener("click", (e) => {
      if (e.target.closest(".row-play-btn, .row-fav-btn, .row-action-btn")) return;
      if (track.available === false) return;
      playTrackById(track.id, contextIds, { section: originSection, trackId: track.id });
    });

    li.append(artCell, titleWrap, artistSpan, albumSpan, durSpan, actionsWrap);
    return li;
  }

  function getSortedFavorites() {
    const mode = favoritesSortSelect?.value ?? "added";
    const copy = [...favoriteTracksList];
    if (mode === "title") {
      copy.sort((a, b) => a.title.localeCompare(b.title));
    } else if (mode === "artist") {
      copy.sort((a, b) => a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title));
    } else if (mode === "duration") {
      copy.sort((a, b) => (a.durationMs ?? 0) - (b.durationMs ?? 0));
    }
    return copy;
  }

  function renderFavoritesView() {
    if (!favoritesTrackListEl || !favoritesEmptyEl || !favoritesCountEl) return;
    const sorted = getSortedFavorites();
    favoritesCountEl.textContent = `${sorted.length} ${sorted.length === 1 ? "track" : "tracks"}`;
    const playableIds = sorted.filter((t) => t.available !== false).map((t) => t.id);
    if (btnFavoritesPlayAll) btnFavoritesPlayAll.disabled = playableIds.length === 0;
    if (btnFavoritesShuffle) btnFavoritesShuffle.disabled = playableIds.length === 0;

    if (sorted.length === 0) {
      favoritesEmptyEl.hidden = false;
      favoritesTrackListEl.innerHTML = "";
      return;
    }

    favoritesEmptyEl.hidden = true;
    favoritesTrackListEl.innerHTML = "";
    for (const track of sorted) {
      favoritesTrackListEl.appendChild(
        buildStandardTrackRow(track, playableIds.length ? playableIds : [track.id], "favorites"),
      );
    }
  }

  async function refreshFavorites() {
    try {
      const [ids, list] = await Promise.all([favoritesListIds(), favoritesList()]);
      favoriteTrackIds.clear();
      for (const id of ids ?? []) {
        favoriteTrackIds.add(id);
      }
      favoriteTracksList = Array.isArray(list) ? list : [];
      syncAllFavoriteButtons();
      if (!views.favorites.hidden) {
        renderFavoritesView();
      }
    } catch {
      // Non-fatal on headless/init races.
    }
  }

  function buildArtistCard(artist) {
    const card = document.createElement("article");
    card.className = "media-entity-card";
    card.dataset.artistKey = artist.artistKey;
    card.tabIndex = 0;

    const art = document.createElement("div");
    art.className = "media-entity-art media-entity-art--round";
    art.textContent = (artist.name || "?").slice(0, 1).toUpperCase();
    setArtImage(art, artist.artworkHash, art.textContent);

    const title = document.createElement("div");
    title.className = "media-entity-title";
    title.textContent = artist.name;
    const meta = document.createElement("div");
    meta.className = "media-entity-meta";
    meta.textContent = `${artist.albumCount} ${artist.albumCount === 1 ? "album" : "albums"} · ${artist.trackCount} ${artist.trackCount === 1 ? "track" : "tracks"}`;

    card.append(art, title, meta);
    const open = () => openArtistDetailView(artist.artistKey);
    card.addEventListener("click", open);
    card.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        open();
      }
    });
    return card;
  }

  function buildAlbumCard(album) {
    const card = document.createElement("article");
    card.className = "media-entity-card";
    card.dataset.albumKey = album.albumKey;
    card.tabIndex = 0;

    const art = document.createElement("div");
    art.className = "media-entity-art";
    art.textContent = "♪";
    setArtImage(art, album.artworkHash);

    const title = document.createElement("div");
    title.className = "media-entity-title";
    title.textContent = album.title;
    const meta = document.createElement("div");
    meta.className = "media-entity-meta";
    const yearSuffix = album.releaseYear ? ` · ${album.releaseYear}` : "";
    meta.textContent = `${album.artist}${yearSuffix}`;

    card.append(art, title, meta);
    const open = () => openAlbumDetailView(album.albumKey);
    card.addEventListener("click", open);
    card.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        open();
      }
    });
    return card;
  }

  function renderArtistsAndAlbumsViews() {
    if (artistsGridEl && artistsCountEl && artistsEmptyEl) {
      artistsCountEl.textContent = `${artistsList.length} ${artistsList.length === 1 ? "artist" : "artists"}`;
      artistsGridEl.innerHTML = "";
      if (artistsList.length === 0) {
        artistsEmptyEl.hidden = false;
      } else {
        artistsEmptyEl.hidden = true;
        for (const artist of artistsList) {
          artistsGridEl.appendChild(buildArtistCard(artist));
        }
      }
    }

    if (albumsGridEl && albumsCountEl && albumsEmptyEl) {
      albumsCountEl.textContent = `${albumsList.length} ${albumsList.length === 1 ? "album" : "albums"}`;
      albumsGridEl.innerHTML = "";
      if (albumsList.length === 0) {
        albumsEmptyEl.hidden = false;
      } else {
        albumsEmptyEl.hidden = true;
        for (const album of albumsList) {
          albumsGridEl.appendChild(buildAlbumCard(album));
        }
      }
    }
  }

  async function refreshArtistsAndAlbums() {
    try {
      const [artists, albums] = await Promise.all([libraryListArtists(), libraryListAlbums()]);
      artistsList = Array.isArray(artists) ? artists : [];
      albumsList = Array.isArray(albums) ? albums : [];
      renderArtistsAndAlbumsViews();
    } catch {
      // Non-fatal.
    }
  }

  async function openArtistDetailView(artistKey) {
    try {
      const detail = await libraryGetArtistDetail(artistKey);
      activeArtistDetail = detail;
      const artist = detail.artist;
      artistDetailName.textContent = artist.name;
      artistDetailStats.textContent = `${artist.albumCount} ${artist.albumCount === 1 ? "album" : "albums"} · ${artist.trackCount} ${artist.trackCount === 1 ? "track" : "tracks"} · ${formatTime(artist.totalDurationMs)}`;
      setArtImage(artistDetailArt, artist.artworkHash, artist.name.slice(0, 1).toUpperCase());

      artistDetailAlbumsGrid.innerHTML = "";
      if (detail.albums.length > 0) {
        artistDetailAlbumsSection.hidden = false;
        for (const alb of detail.albums) {
          artistDetailAlbumsGrid.appendChild(buildAlbumCard(alb));
        }
      } else {
        artistDetailAlbumsSection.hidden = true;
      }

      const trackIds = detail.tracks.filter((t) => t.available !== false).map((t) => t.id);
      if (btnArtistPlayAll) btnArtistPlayAll.disabled = trackIds.length === 0;
      if (btnArtistShuffle) btnArtistShuffle.disabled = trackIds.length === 0;

      artistDetailTracksEl.innerHTML = "";
      for (const track of detail.tracks) {
        artistDetailTracksEl.appendChild(
          buildStandardTrackRow(track, trackIds.length ? trackIds : [track.id], "artist"),
        );
      }

      navigateTo("artistDetail");
    } catch (err) {
      showFeedback(formatError(err));
    }
  }

  async function openAlbumDetailView(albumKey) {
    try {
      const detail = await libraryGetAlbumDetail(albumKey);
      activeAlbumDetail = detail;
      const album = detail.album;
      albumDetailTitle.textContent = album.title;
      btnAlbumDetailArtist.textContent = album.artist;
      if (album.releaseYear) {
        albumDetailYear.textContent = String(album.releaseYear);
        albumDetailYear.hidden = false;
      } else {
        albumDetailYear.hidden = true;
      }
      albumDetailStats.textContent = `${album.trackCount} ${album.trackCount === 1 ? "track" : "tracks"} · ${formatTime(album.totalDurationMs)}`;
      setArtImage(albumDetailArt, album.artworkHash);

      const trackIds = detail.tracks.filter((t) => t.available !== false).map((t) => t.id);
      if (btnAlbumPlay) btnAlbumPlay.disabled = trackIds.length === 0;
      if (btnAlbumShuffle) btnAlbumShuffle.disabled = trackIds.length === 0;

      albumDetailTracksEl.innerHTML = "";
      for (const track of detail.tracks) {
        albumDetailTracksEl.appendChild(
          buildStandardTrackRow(track, trackIds.length ? trackIds : [track.id], "album"),
        );
      }

      navigateTo("albumDetail");
    } catch (err) {
      showFeedback(formatError(err));
    }
  }

  // --- Settings & AURELIS AIR Runtime, User Guide & Onboarding ---
  // Synchronized strictly with what is implemented and enabled in this build.
  const AIR_CAPABILITIES = {
    engineAvailable: true,
    webcamImplemented: true,
    phoneModeImplemented: true,
  };

  const AIR_GESTURE_DEFINITIONS = [
    {
      id: "pinch_volume",
      name: "Pinch + Move Up / Down",
      actionTitle: "Volume Control",
      implemented: true,
      enabled: true,
      optional: false,
      handPosition: "Hold your hand comfortably inside the frame with thumb tip and index fingertip touching in a light pinch.",
      movement: "Slide the pinched fingers smoothly upward to raise volume or downward to lower volume.",
      result: "Adjusts master playback volume continuously within your calibrated vertical range.",
      tip: "Open your pinch before relaxing or lowering your hand so resting movements do not nudge volume.",
      svg: `<svg viewBox="0 0 120 96" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <g class="air-anim-float">
          <path d="M52 24v-8M52 16l-4 4M52 16l4 4" />
          <path d="M52 72v8M52 80l-4-4M52 80l4-4" />
          <path d="M40 58V40a4 4 0 0 1 8 0v10" />
          <path d="M48 48l14-6a4 4 0 0 1 5 4 4 4 0 0 1-3 5l-12 4" />
          <circle cx="67" cy="43" r="4" fill="currentColor" opacity="0.7" />
          <path d="M36 56c0 12 7 18 17 18s16-6 16-16v-5" />
        </g>
      </svg>`,
    },
  ];

  const webcamTracker = new AirWebcamTracker();
  let airRuntimeStatus = null;
  let latestRawLandmarks = null;
  let activeWebcamId = "";
  let webcamActiveSession = false;
  let airWebcamTransition = Promise.resolve();
  let airWarmupPromise = null;

  async function warmAirWebcamSystem(preferredDeviceId = null) {
    if (airWarmupPromise) return airWarmupPromise;
    airWarmupPromise = (async () => {
      try {
        await airSetWebcamStatus("initializing", null);
        // Step 1: Warm & cache MediaPipe model
        await webcamTracker.ensureModelLoaded();
        // Step 2: Request permission & enumerate available devices
        const devices = await webcamTracker.checkPermissionAndDevices(preferredDeviceId);
        // Step 3: Populate device dropdown
        if (airWebcamDeviceSelect) {
          airWebcamDeviceSelect.innerHTML = "";
          const defOpt = document.createElement("option");
          defOpt.value = "";
          defOpt.textContent = "System Default Camera";
          airWebcamDeviceSelect.appendChild(defOpt);
          for (const dev of devices) {
            const opt = document.createElement("option");
            opt.value = dev.deviceId;
            opt.textContent = dev.label;
            if (dev.deviceId === preferredDeviceId) opt.selected = true;
            airWebcamDeviceSelect.appendChild(opt);
          }
        }
        const readyStatus = await airSetWebcamStatus("ready", null);
        applyAirRuntimeStatus(readyStatus, { skipLifecycle: true });
        return true;
      } catch (err) {
        airWarmupPromise = null;
        const statusKey =
          err?.name === "NotAllowedError" || err?.name === "PermissionDeniedError"
            ? "denied"
            : "error";
        const errStatus = await airSetWebcamStatus(statusKey, formatCameraError(err));
        applyAirRuntimeStatus(errStatus, { skipLifecycle: true });
        throw err;
      }
    })();
    return airWarmupPromise;
  }
  let phoneQrCountdownTimer = null;
  let phoneQrExpiresRemaining = 0;

  let airOnboardingStep = 1;
  const airTestedGestures = new Map();

  function getAirSettings() {
    const raw = airRuntimeStatus?.settings ?? appSettings?.air ?? {};
    return {
      enabled: Boolean(airRuntimeStatus ? airRuntimeStatus.active : raw.enabled),
      cameraMode: raw.cameraMode === "phone" ? "phone" : "webcam",
      onboardingCompleted: Boolean(raw.onboardingCompleted),
      onboardingSkipped: Boolean(raw.onboardingSkipped),
      sensitivity: Number.isFinite(raw.sensitivity) ? Number(raw.sensitivity) : 0.6,
      cooldownMs: Number.isFinite(raw.cooldownMs) ? Number(raw.cooldownMs) : 900,
      previewVisible: raw.previewVisible !== false,
      preferredWebcamId: raw.preferredWebcamId || null,
      neutralY: Number.isFinite(raw.neutralY) ? Number(raw.neutralY) : 0.52,
      volumeSpan: Number.isFinite(raw.volumeSpan) ? Number(raw.volumeSpan) : 0.32,
      calibrated: Boolean(raw.calibrated),
      activationShortcut: raw.activationShortcut || appSettings?.air?.activationShortcut || "Left Ctrl",
    };
  }

  function getDisplayedAirGestures() {
    return AIR_GESTURE_DEFINITIONS;
  }

  async function refreshWebcamDeviceList() {
    if (!airWebcamDeviceSelect) return;
    try {
      const devices = await webcamTracker.listVideoDevices();
      const savedId = getAirSettings().preferredWebcamId || "";
      airWebcamDeviceSelect.innerHTML = "";
      const defOpt = document.createElement("option");
      defOpt.value = "";
      defOpt.textContent = "System Default Camera";
      airWebcamDeviceSelect.appendChild(defOpt);
      for (const dev of devices) {
        const opt = document.createElement("option");
        opt.value = dev.deviceId;
        opt.textContent = dev.label;
        airWebcamDeviceSelect.appendChild(opt);
      }
      airWebcamDeviceSelect.value = devices.some((d) => d.deviceId === savedId) ? savedId : "";
    } catch {
      // Enumeration is optional if permissions are pending.
    }
  }

  function updateAirLiveIndicator(status) {
    const badgeEl = document.getElementById("air-live-indicator-badge");
    const textEl = document.getElementById("air-live-indicator-text");
    const subEl = document.getElementById("air-live-indicator-sub");
    if (!badgeEl || !textEl || !subEl) return;

    badgeEl.classList.remove(
      "air-live-badge--inactive",
      "air-live-badge--starting",
      "air-live-badge--active",
      "air-live-badge--error",
    );

    if (!status?.active) {
      badgeEl.classList.add("air-live-badge--inactive");
      badgeEl.textContent = "INACTIVE";
      textEl.textContent = "Inactive";
      subEl.textContent = "AIR is disabled.";
      return;
    }

    if (status.cameraStatus === "denied") {
      badgeEl.classList.add("air-live-badge--error");
      badgeEl.textContent = "DENIED";
      textEl.textContent = "Camera Permission Denied";
      subEl.textContent = status.cameraError || "Allow webcam access in Windows settings.";
      return;
    }

    if (status.cameraStatus === "error") {
      badgeEl.classList.add("air-live-badge--error");
      badgeEl.textContent = "UNAVAILABLE";
      textEl.textContent = "Camera Unavailable";
      subEl.textContent = status.cameraError || "Unable to open webcam stream.";
      return;
    }

    if (isShortcutDetectionActive) {
      if (status.activeMode === "phone") {
        badgeEl.classList.add("air-live-badge--active");
        badgeEl.textContent = "ACTIVE";
        textEl.textContent = "Active";
        subEl.textContent = "Phone detection session is running.";
        return;
      }
      const isStreamLive = Boolean(webcamTracker.running && airWebcamVideo && airWebcamVideo.readyState >= 2);
      if (isStreamLive) {
        badgeEl.classList.add("air-live-badge--active");
        badgeEl.textContent = "ACTIVE";
        textEl.textContent = "Active";
        subEl.textContent = "Detection session is running.";
      } else {
        badgeEl.classList.add("air-live-badge--starting");
        badgeEl.textContent = "STARTING";
        textEl.textContent = "Starting Camera";
        subEl.textContent = "Initializing camera stream...";
      }
      return;
    }

    const shortcutLabel = getAirSettings().activationShortcut;
    badgeEl.classList.add("air-live-badge--inactive");
    badgeEl.textContent = "INACTIVE";
    textEl.textContent = "Inactive";
    subEl.textContent = `Waiting for ${shortcutLabel}.`;
  }

  function renderAirTelemetry(status) {
    if (!status) return;
    updateAirLiveIndicator(status);
    const camMap = {
      disabled: "Disabled",
      idle: "Idle",
      initializing: "Initializing...",
      ready: "Ready — Hold shortcut to detect",
      detecting: "Detecting Hand (Camera Active)",
      requesting: "Initializing...",
      active: isShortcutDetectionActive ? "Detecting Hand (Camera Active)" : "Ready — Hold shortcut to detect",
      denied: "Permission Denied",
      error: "Unavailable / Error",
      phone_waiting: "Phone Mode (Waiting)",
      phone_connected: isShortcutDetectionActive ? "Phone Detecting (Key Held)" : "Ready — Hold shortcut to detect",
    };
    if (airTelCamera) {
      airTelCamera.textContent = camMap[status.cameraStatus] || status.cameraStatus || "Idle";
    }
    if (airTelDevice) {
      if (status.activeMode === "phone") {
        airTelDevice.textContent = status.phoneConnected ? "Paired Wireless Phone" : "Wireless Phone (Waiting)";
      } else {
        const selText = airWebcamDeviceSelect?.selectedOptions?.[0]?.text;
        airTelDevice.textContent = selText || "System Default Camera";
      }
    }
    if (airTelHand) {
      if (!status.active) {
        airTelHand.textContent = "Standby (AIR Disabled)";
      } else if (isShortcutDetectionActive || status.detectionActive) {
        airTelHand.textContent = status.handDetected
          ? `Detecting Hand (${Math.round(status.inferenceFps || 0)} fps) — Hold key`
          : "Detecting Hand — Waiting for hand in frame";
      } else {
        airTelHand.textContent = "Standby (Hold shortcut to detect)";
      }
    }
    if (airTelShortcut) {
      const shortcutKey = status.settings?.activationShortcut || appSettings?.air?.activationShortcut || "Left Ctrl";
      airTelShortcut.textContent = `${shortcutKey} (Hold to Detect)`;
    }
    if (airCalibrationStatus) {
      const s = status.settings || getAirSettings();
      airCalibrationStatus.textContent = s.calibrated
        ? `Calibrated (${Math.round((s.neutralY ?? 0.52) * 100)}%)`
        : "Default (52%)";
    }
    if (status.lastGesture && airOnboardingPanel && !airOnboardingPanel.hidden && airOnboardingStep === 3) {
      const prior = airTestedGestures.get(status.lastGesture);
      const nextLabel = `Detected live: ${status.lastGestureLabel || status.lastGesture}`;
      if (prior !== nextLabel) {
        airTestedGestures.set(status.lastGesture, nextLabel);
        const rowStatus = airOnboardingStepBody?.querySelector(
          `.air-test-row[data-gesture-test-id="${status.lastGesture}"] .air-test-status`,
        );
        if (rowStatus) {
          rowStatus.textContent = nextLabel;
          rowStatus.classList.add("is-verified");
        }
      }
    }
  }

  function updatePhoneQrTimer(session) {
    if (phoneQrCountdownTimer) {
      window.clearInterval(phoneQrCountdownTimer);
      phoneQrCountdownTimer = null;
    }
    if (!session) {
      phoneQrExpiresRemaining = 0;
      return;
    }
    phoneQrExpiresRemaining = Number(session.expiresInSecs || 180);
    const updateLabel = () => {
      if (!airQrMeta) return;
      airQrMeta.textContent =
        phoneQrExpiresRemaining > 0
          ? `Single-use pairing code ${session.pairingCodeHint} · expires in ${phoneQrExpiresRemaining}s · LAN ${session.lanIp}:${session.httpsPort}`
          : "Pairing code expired — click Generate Pairing QR to create a fresh code.";
    };
    updateLabel();
    phoneQrCountdownTimer = window.setInterval(() => {
      if (phoneQrExpiresRemaining <= 1) {
        phoneQrExpiresRemaining = 0;
        window.clearInterval(phoneQrCountdownTimer);
        phoneQrCountdownTimer = null;
      } else {
        phoneQrExpiresRemaining -= 1;
      }
      updateLabel();
    }, 1000);
  }

  function syncWebcamLifecycle(status, expectedSession = airSessionGen) {
    const isAirActive = Boolean(status?.active || airRuntimeStatus?.active);
    const mode = status?.activeMode || airRuntimeStatus?.activeMode || "webcam";
    const shouldRunWebcam = Boolean(
      isAirActive &&
      mode === "webcam" &&
      isShortcutDetectionActive &&
      expectedSession === airSessionGen
    );

    if (!shouldRunWebcam) {
      if (webcamActiveSession || webcamTracker.running) {
        webcamTracker.stop();
      }
      webcamActiveSession = false;
      activeWebcamId = "";
      latestRawLandmarks = null;
      airWebcamTransition = airWebcamTransition
        .catch(() => {})
        .then(async () => {
          if (isAirActive && mode === "webcam" && (status?.cameraStatus === "detecting" || airRuntimeStatus?.cameraStatus === "detecting")) {
            try {
              const readyStatus = await airSetWebcamStatus("ready", null);
              applyAirRuntimeStatus(readyStatus, { skipLifecycle: true });
            } catch { }
          }
        });
      return airWebcamTransition;
    }

    airWebcamTransition = airWebcamTransition
      .catch(() => { })
      .then(async () => {
        if (!isShortcutDetectionActive || expectedSession !== airSessionGen) {
          return;
        }

        const wantedDeviceId = status?.settings?.preferredWebcamId || airRuntimeStatus?.settings?.preferredWebcamId || "";
        if (webcamActiveSession && activeWebcamId === wantedDeviceId && webcamTracker.running) {
          return;
        }

        webcamActiveSession = true;
        activeWebcamId = wantedDeviceId;
        try {
          const detectingStatus = await airSetWebcamStatus("detecting", null);
          applyAirRuntimeStatus(detectingStatus, { skipLifecycle: true });

          if (!isShortcutDetectionActive || expectedSession !== airSessionGen) {
            webcamTracker.stop();
            webcamActiveSession = false;
            activeWebcamId = "";
            return;
          }

          await webcamTracker.start({
            videoEl: airWebcamVideo,
            canvasEl: airWebcamCanvas,
            deviceId: wantedDeviceId || null,
            sessionId: expectedSession,
            isSessionValid: () => isShortcutDetectionActive && expectedSession === airSessionGen,
            onFrameLandmarks: async ({ landmarks, confidence, timestampMs }) => {
              if (!airRuntimeStatus?.active || airRuntimeStatus?.activeMode !== "webcam") return;
              // Only process frames when push-to-detect shortcut session is actively held
              if (!isShortcutDetectionActive || expectedSession !== airSessionGen) return;
              latestRawLandmarks = landmarks;
              try {
                const updated = await airProcessWebcamLandmarks({
                  landmarks,
                  confidence,
                  timestampMs,
                  currentVolume: currentSnapshot?.volume ?? 0.85,
                });
                if (!isShortcutDetectionActive || expectedSession !== airSessionGen) return;
                airRuntimeStatus = updated;
                renderAirTelemetry(updated);
              } catch {
                // Transient frame IPC error or session ended; ignore cleanly.
              }
            },
            onCameraProblem: async (msg) => {
              webcamActiveSession = false;
              activeWebcamId = "";
              latestRawLandmarks = null;
              try {
                const next = await airSetWebcamStatus("error", msg);
                applyAirRuntimeStatus(next, { skipLifecycle: true });
              } catch {
                // Ignore teardown errors
              }
            },
            onDeviceChange: () => {
              refreshWebcamDeviceList();
            },
          });
          if (isShortcutDetectionActive && expectedSession === airSessionGen) {
            updateAirLiveIndicator(airRuntimeStatus);
          }
        } catch (err) {
          webcamActiveSession = false;
          activeWebcamId = "";
          latestRawLandmarks = null;
          const statusKey =
            err?.name === "NotAllowedError" || err?.name === "PermissionDeniedError"
              ? "denied"
              : "error";
          try {
            const next = await airSetWebcamStatus(statusKey, formatCameraError(err));
            applyAirRuntimeStatus(next, { skipLifecycle: true });
          } catch {
            // Ignore status persistence error
          }
        }
      });
    return airWebcamTransition;
  }

  function applyAirRuntimeStatus(status, { skipLifecycle = false } = {}) {
    if (!status) return;
    airRuntimeStatus = status;
    if (appSettings) {
      appSettings.air = { ...status.settings, enabled: Boolean(status.active) };
    }
    if (!skipLifecycle) {
      syncWebcamLifecycle(status);
    }
    renderSettingsAndAirUI();
    renderAirTelemetry(status);
  }

  async function saveAppSettingsPatch(patch) {
    if (patch?.air) {
      const nextAir = {
        ...getAirSettings(),
        ...patch.air,
      };
      const status = await airUpdateSettings(nextAir);
      applyAirRuntimeStatus(status);
      return status;
    }

    const current = appSettings ?? {
      schemaVersion: 1,
      defaultVolume: currentSnapshot?.volume ?? 0.85,
      muted: Boolean(currentSnapshot?.muted),
      resumeOnStartup: false,
      scanOnStartup: false,
      reducedMotion: false,
      audioProcessing: latestAudioEngineState?.settings ?? undefined,
      air: { ...getAirSettings(), enabled: false },
    };
    const nextPayload = {
      ...current,
      ...patch,
      air: { ...getAirSettings(), enabled: false },
    };
    appSettings = await settingsUpdate(nextPayload);
    document.documentElement.dataset.reducedMotion = String(Boolean(appSettings.reducedMotion));
    renderSettingsAndAirUI();
    return null;
  }

  function renderAirGestureCards() {
    if (!airGestureGrid || !airGuideSyncBanner) return;
    const air = getAirSettings();
    airGuideSyncBanner.textContent =
      `Live AIR Engine: ${airRuntimeStatus?.active ? "Active" : "Ready (currently Disabled)"} · ${air.cameraMode === "phone" ? "Phone Mode (Local HTTPS)" : "Webcam Mode (Local MediaPipe)"}. Pinch + Move Up / Down volume control is active.`;

    airGestureGrid.innerHTML = "";
    for (const g of getDisplayedAirGestures()) {
      const card = document.createElement("article");
      card.className = "air-gesture-card";
      card.dataset.gestureId = g.id;

      const head = document.createElement("div");
      head.className = "air-gesture-card-head";
      const title = document.createElement("h4");
      title.className = "air-gesture-title";
      title.textContent = g.name;
      const badge = document.createElement("span");
      const isLive = Boolean(airRuntimeStatus?.active) && (!g.optional || g.enabled);
      badge.className = isLive ? "dock-status-pill dock-status-pill--live" : "dock-status-pill";
      badge.textContent = airRuntimeStatus?.active ? "Active" : "Ready";
      head.append(title, badge);

      const visual = document.createElement("div");
      visual.className = "air-gesture-visual";
      visual.innerHTML = g.svg;

      const specs = document.createElement("div");
      specs.className = "air-gesture-specs";
      specs.innerHTML = `
        <div><strong>Hand position:</strong> ${g.handPosition}</div>
        <div><strong>Movement:</strong> ${g.movement}</div>
        <div><strong>Control:</strong> ${g.result}</div>
      `;

      const tip = document.createElement("div");
      tip.className = "air-gesture-tip";
      tip.textContent = `Tip: ${g.tip}`;

      card.append(head, visual, specs, tip);
      airGestureGrid.appendChild(card);
    }
  }

  function renderAirModeAndCalibrationDetails() {
    if (!airGuideModeDetails) return;
    const air = getAirSettings();
    const isPhone = air.cameraMode === "phone";
    const statusPillClass = airRuntimeStatus?.active ? "dock-status-pill dock-status-pill--live" : "dock-status-pill";
    const statusText = airRuntimeStatus?.active ? "Active" : "Ready";

    const modeBlock = document.createElement("div");
    modeBlock.className = "air-info-block";
    if (isPhone) {
      modeBlock.innerHTML = `
        <h4>Phone Mode — Wireless Camera Pairing <span class="${statusPillClass}">${statusText}</span></h4>
        <ol>
          <li>Tap <strong>Generate Pairing QR</strong> in Phone Mode above to start AURELIS's local HTTPS listener and generate a single-use pairing QR code (180s expiry).</li>
          <li>Scan the QR code on your phone (on the same Wi-Fi network). If prompted on first visit, open the listed CA setup link to trust the local certificate so the browser permits camera access.</li>
          <li>Hand tracking runs locally inside your phone browser — only tiny authenticated gesture payloads with anti-replay sequence numbers are sent to AURELIS.</li>
          <li><strong>Reconnecting later:</strong> Previously paired phones stay saved so you can tap <strong>Reconnect Listener</strong> without scanning a new QR code.</li>
        </ol>
      `;
    } else {
      modeBlock.innerHTML = `
        <h4>Webcam Mode — Local Computer Camera <span class="${statusPillClass}">${statusText}</span></h4>
        <ol>
          <li>Position your laptop or external USB webcam straight ahead at chest-to-shoulder height.</li>
          <li>MediaPipe Hand Landmarker runs 100% locally inside AURELIS from bundled offline assets — zero camera frames ever leave your computer.</li>
          <li>When you toggle AURELIS AIR off or switch to Phone Mode, the webcam stream is released immediately.</li>
        </ol>
      `;
    }

    const calBlock = document.createElement("div");
    calBlock.className = "air-info-block";
    calBlock.innerHTML = `
      <h4>Calibration &amp; Framing Checklist</h4>
      <ul>
        <li>Keep your hand roughly <strong>45–90 cm (1.5–3 ft)</strong> from the lens with full finger silhouettes visible.</li>
        <li>Hold your hand at a relaxed mid-chest neutral height and click <strong>Calibrate Neutral Pose</strong> so pinch volume centers cleanly around your posture.</li>
        <li>Keep your shoulders and keyboard area outside the upper gesture zone so normal typing does not trigger controls.</li>
      </ul>
    `;

    airGuideModeDetails.innerHTML = "";
    airGuideModeDetails.append(modeBlock, calBlock);
  }

  function openAirGuide(open = true) {
    if (!airGuidePanel || !btnAirLearnGestures) return;
    airGuidePanel.hidden = !open;
    btnAirLearnGestures.setAttribute("aria-expanded", String(open));
    if (open) {
      renderAirGestureCards();
      renderAirModeAndCalibrationDetails();
    }
  }

  function openAirOnboarding(step = 1) {
    if (!airOnboardingPanel || !btnAirStartOnboarding) return;
    airOnboardingStep = Math.max(1, Math.min(3, step));
    airOnboardingPanel.hidden = false;
    btnAirStartOnboarding.setAttribute("aria-expanded", "true");
    renderAirOnboardingStep();
  }

  function closeAirOnboarding() {
    if (!airOnboardingPanel || !btnAirStartOnboarding) return;
    airOnboardingPanel.hidden = true;
    btnAirStartOnboarding.setAttribute("aria-expanded", "false");
  }

  function renderAirOnboardingStep() {
    if (!airOnboardingStepBody) return;
    const air = getAirSettings();
    const isPhone = air.cameraMode === "phone";

    for (const pill of airStepPills) {
      pill.classList.toggle("is-active", Number(pill.dataset.airStep) === airOnboardingStep);
    }
    if (btnAirOnboardPrev) btnAirOnboardPrev.disabled = airOnboardingStep <= 1;
    if (btnAirOnboardNext) {
      btnAirOnboardNext.textContent = airOnboardingStep >= 3 ? "Finish Setup" : "Continue";
    }

    airOnboardingStepBody.innerHTML = "";

    if (airOnboardingStep === 1) {
      const box = document.createElement("div");
      box.className = "air-info-block";
      box.innerHTML = `
        <h4>Before Requesting Camera Permission</h4>
        <ul>
          <li><strong>Why AIR uses a camera:</strong> AURELIS AIR detects hand landmarks from your webcam or paired phone camera to adjust master volume smoothly without touching the keyboard.</li>
          <li><strong>Local-only processing:</strong> Both Webcam Mode and Phone Mode run MediaPipe Hand Landmarker locally on-device with zero cloud uploads or video recording.</li>
          <li><strong>Explicit control:</strong> AURELIS AIR always starts disabled on launch, and disables camera/HTTPS streams immediately when switched off.</li>
        </ul>
      `;
      airOnboardingStepBody.appendChild(box);
    } else if (airOnboardingStep === 2) {
      const modeBox = document.createElement("div");
      modeBox.className = "air-info-block";
      modeBox.innerHTML = `
        <h4>Step 2: Choose Camera Mode &amp; Calibrate (${isPhone ? "Phone Mode" : "Webcam Mode"})</h4>
        <p style="margin: 4px 0 8px;">${isPhone
          ? "Phone Mode opens an encrypted local HTTPS listener on your Wi-Fi network. Generate a QR code above to pair your phone."
          : "Webcam Mode tracks one hand locally from your laptop or USB webcam. Toggle AURELIS AIR On above to activate tracking."
        }</p>
        <ul>
          <li>Sit 45–90 cm from the lens with even light illuminating the palm side of your hand.</li>
          <li>Hold a relaxed neutral hand position and tap <strong>Calibrate Neutral Pose</strong> once your hand is visible.</li>
        </ul>
      `;

      const modeButtons = document.createElement("div");
      modeButtons.className = "air-mode-tabs";
      const wBtn = document.createElement("button");
      wBtn.type = "button";
      wBtn.className = `air-mode-tab${!isPhone ? " is-active" : ""}`;
      wBtn.textContent = "Webcam Mode";
      wBtn.addEventListener("click", () => saveAppSettingsPatch({ air: { cameraMode: "webcam" } }));
      const pBtn = document.createElement("button");
      pBtn.type = "button";
      pBtn.className = `air-mode-tab${isPhone ? " is-active" : ""}`;
      pBtn.textContent = "Phone Mode (Wi-Fi HTTPS)";
      pBtn.addEventListener("click", () => saveAppSettingsPatch({ air: { cameraMode: "phone" } }));

      const calBtn = document.createElement("button");
      calBtn.type = "button";
      calBtn.className = "btn btn--compact";
      calBtn.style.marginTop = "10px";
      calBtn.textContent = "Calibrate Neutral Pose Now";
      calBtn.addEventListener("click", () => btnAirCalibrate?.click());

      modeButtons.append(wBtn, pBtn);
      airOnboardingStepBody.append(modeButtons, modeBox, calBtn);
    } else {
      const intro = document.createElement("p");
      intro.className = "settings-card-subtitle";
      intro.textContent = airRuntimeStatus?.active
        ? "Perform each gesture in view of your camera — real recognizer detections update each row live below."
        : "Enable AURELIS AIR above (or pair Phone Mode) to test each gesture live with real camera tracking.";
      airOnboardingStepBody.appendChild(intro);

      for (const g of getDisplayedAirGestures()) {
        const row = document.createElement("div");
        row.className = "air-test-row";
        row.dataset.gestureTestId = g.id;

        const info = document.createElement("div");
        info.innerHTML = `<strong>${g.name}</strong><div class="settings-row-hint">${g.actionTitle}: ${g.movement}</div>`;

        const right = document.createElement("div");
        right.style.display = "flex";
        right.style.alignItems = "center";
        right.style.gap = "10px";

        const statusSpan = document.createElement("span");
        statusSpan.className = "air-test-status";
        const recorded = airTestedGestures.get(g.id);
        statusSpan.textContent = recorded ?? (airRuntimeStatus?.active ? "Perform gesture..." : "Waiting for AIR activation");
        if (recorded?.startsWith("Detected live:")) {
          statusSpan.classList.add("is-verified");
        }

        const testBtn = document.createElement("button");
        testBtn.type = "button";
        testBtn.className = "btn btn--compact";
        testBtn.textContent = "Reset & Listen";
        testBtn.addEventListener("click", async () => {
          if (!airRuntimeStatus?.active) {
            const msg = "Enable AURELIS AIR above first so camera tracking is active.";
            airTestedGestures.set(g.id, msg);
            statusSpan.classList.remove("is-verified");
            statusSpan.textContent = msg;
            return;
          }
          try {
            const next = await airResetGestureFeedback();
            applyAirRuntimeStatus(next, { skipLifecycle: true });
          } catch {
            // Ignore reset error
          }
          airTestedGestures.set(g.id, "Listening for live gesture...");
          statusSpan.classList.remove("is-verified");
          statusSpan.textContent = "Listening for live gesture...";
        });

        right.append(statusSpan, testBtn);
        row.append(info, right);
        airOnboardingStepBody.appendChild(row);
      }
    }
  }

  function renderSettingsAndAirUI() {
    if (settingsReducedMotionToggle) {
      settingsReducedMotionToggle.checked = Boolean(appSettings?.reducedMotion);
    }
    if (settingsScanStartupToggle) {
      settingsScanStartupToggle.checked = Boolean(appSettings?.scanOnStartup);
    }
    const air = getAirSettings();
    const status = airRuntimeStatus;
    const isActive = Boolean(status?.active);
    const isPhone = air.cameraMode === "phone";

    if (airEnableToggle) {
      airEnableToggle.checked = isActive;
    }
    if (airEnableLabel) {
      airEnableLabel.textContent = isActive
        ? isPhone
          ? "Enabled (Phone)"
          : "Enabled (Webcam)"
        : "Disabled";
    }
    if (airEngineStatusBadge) {
      let badgeLabel = "Disabled";
      let badgeLive = false;
      if (isActive) {
        if (isPhone) {
          badgeLabel = status?.phoneConnected
            ? (isShortcutDetectionActive ? "Detecting" : "Ready")
            : "Listening";
          badgeLive = Boolean(status?.phoneConnected);
        } else if (status?.cameraStatus === "denied") {
          badgeLabel = "Denied";
        } else if (status?.cameraStatus === "error") {
          badgeLabel = "Error";
        } else if (status?.cameraStatus === "initializing" || status?.cameraStatus === "requesting") {
          badgeLabel = "Initializing";
        } else if (status?.cameraStatus === "detecting" || isShortcutDetectionActive) {
          badgeLabel = "Detecting";
          badgeLive = true;
        } else {
          badgeLabel = "Ready";
          badgeLive = true;
        }
      }
      airEngineStatusBadge.textContent = badgeLabel;
      airEngineStatusBadge.classList.toggle("dock-status-pill--live", badgeLive);
    }
    if (airCameraNotice) {
      if (!isActive) {
        airCameraNotice.textContent =
          "Camera permission is not requested automatically. AURELIS AIR starts disabled and never accesses a camera until you explicitly enable it.";
      } else if (isPhone) {
        airCameraNotice.textContent = status?.phoneConnected
          ? `Phone connected (${status?.pairedDevice?.deviceName || "Paired Phone"}) over local HTTPS — hold your shortcut key to activate hand tracking.`
          : "Phone Mode listener active over local HTTPS. Generate a pairing QR code or reconnect your previously paired phone.";
      } else if (status?.cameraError) {
        airCameraNotice.textContent = status.cameraError;
      } else {
        airCameraNotice.textContent =
          "Webcam tracking ready. Camera stays off until you hold your configured activation shortcut (Left Ctrl).";
      }
    }
    if (airModeWebcamBtn) {
      const active = !isPhone;
      airModeWebcamBtn.classList.toggle("is-active", active);
      airModeWebcamBtn.setAttribute("aria-pressed", String(active));
    }
    if (airModePhoneBtn) {
      const active = isPhone;
      airModePhoneBtn.classList.toggle("is-active", active);
      airModePhoneBtn.setAttribute("aria-pressed", String(active));
    }
    if (airWebcamControls) {
      airWebcamControls.hidden = isPhone;
    }
    if (airPhoneControls) {
      airPhoneControls.hidden = !isPhone;
    }
    if (airSensitivitySlider) {
      airSensitivitySlider.value = String(air.sensitivity);
    }
    if (airSensitivityValue) {
      airSensitivityValue.textContent = `${Math.round(air.sensitivity * 100)}%`;
    }
    if (airShortcutDisplay) {
      airShortcutDisplay.textContent = air.activationShortcut || "Left Ctrl";
    }

    // Phone pairing & reconnection controls
    const paired = status?.pairedDevice ?? null;
    if (airPhonePairedCard && airPhonePairedInfo) {
      airPhonePairedCard.hidden = !paired;
      if (paired) {
        airPhonePairedInfo.textContent =
          `${paired.deviceName} · ${paired.isConnected ? "Connected now" : `Last seen: ${paired.lastSeenAt}`}`;
      }
    }
    if (btnAirPhoneReconnect) {
      btnAirPhoneReconnect.hidden = !(paired && !isActive);
    }
    if (btnAirPhoneDisconnect) {
      btnAirPhoneDisconnect.hidden = !(isActive && status?.phoneConnected);
    }
    if (btnAirPhoneForget) {
      btnAirPhoneForget.hidden = !paired;
    }
    const session = status?.pairingSession ?? null;
    if (airQrWrap && airQrContainer && airPairingUrlEl && airCaUrlEl) {
      airQrWrap.hidden = !session;
      if (session) {
        if (airQrContainer.dataset.lastCode !== session.pairingCodeHint) {
          airQrContainer.innerHTML = session.qrSvg;
          airQrContainer.dataset.lastCode = session.pairingCodeHint;
        }
        airPairingUrlEl.textContent = session.pairingUrl;
        airCaUrlEl.textContent = session.caCertUrl;
      } else {
        airQrContainer.innerHTML = "";
        delete airQrContainer.dataset.lastCode;
      }
      updatePhoneQrTimer(session);
    }

    if (airHowtoStatusSummary) {
      if (air.onboardingCompleted) {
        airHowtoStatusSummary.textContent =
          "Guided setup completed. Open Learn Gestures or re-run Guided Setup whenever you need a refresher.";
      } else if (air.onboardingSkipped) {
        airHowtoStatusSummary.textContent =
          "First-time setup was skipped. Open Learn Gestures or Guided Setup anytime without leaving Settings.";
      } else {
        airHowtoStatusSummary.textContent =
          "Learn the gesture language, camera positioning, and calibration steps right here inside Settings.";
      }
    }
    if (airGuidePanel && !airGuidePanel.hidden) {
      renderAirGestureCards();
      renderAirModeAndCalibrationDetails();
    }
    if (airOnboardingPanel && !airOnboardingPanel.hidden) {
      renderAirOnboardingStep();
    }
    renderAirTelemetry(status);

    // Sync Global Shortcuts & Application Settings Controls
    const gc = appSettings?.globalControls;
    const globalShortcutsToggle = document.getElementById("settings-global-shortcuts-toggle");
    if (globalShortcutsToggle && gc) {
      globalShortcutsToggle.checked = Boolean(gc.enabled);
    }
    const scPlay = document.getElementById("shortcut-display-play");
    const scNext = document.getElementById("shortcut-display-next");
    const scPrev = document.getElementById("shortcut-display-prev");
    const scVolUp = document.getElementById("shortcut-display-volup");
    const scVolDown = document.getElementById("shortcut-display-voldown");
    const scMute = document.getElementById("shortcut-display-mute");
    if (scPlay && gc) scPlay.textContent = gc.playPause || "MediaPlayPause";
    if (scNext && gc) scNext.textContent = gc.nextTrack || "MediaNextTrack";
    if (scPrev && gc) scPrev.textContent = gc.prevTrack || "MediaPrevTrack";
    if (scVolUp && gc) scVolUp.textContent = gc.volumeUp || "VolumeUp";
    if (scVolDown && gc) scVolDown.textContent = gc.volumeDown || "VolumeDown";
    if (scMute && gc) scMute.textContent = gc.mute || "VolumeMute";

    const displayNameInput = document.getElementById("settings-display-name-input");
    if (displayNameInput && appSettings?.displayName !== undefined && document.activeElement !== displayNameInput) {
      displayNameInput.value = appSettings.displayName || "";
    }
  }

  function syncPlayingIndicators() {
    const activePath = currentSnapshot?.filePath ?? null;
    const activeId = currentSnapshot?.currentTrackId ?? null;
    const originSection = activePlaybackOrigin?.section ?? null;

    for (const listEl of [trackListEl, favoritesTrackListEl, artistDetailTracksEl, albumDetailTracksEl]) {
      if (!listEl) continue;
      for (const row of listEl.querySelectorAll(".track-row")) {
        const isMatch =
          (activeId && row.dataset.trackId === activeId) ||
          (activePath && row.dataset.filePath === activePath);
        row.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (homeMadeForYou) {
      for (const card of homeMadeForYou.querySelectorAll(".media-card")) {
        const isMatch =
          originSection === "made-for-you" && activeId && card.dataset.trackId === activeId;
        card.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (homeRecentlyAdded) {
      for (const card of homeRecentlyAdded.querySelectorAll(".media-card")) {
        const isMatch =
          originSection === "recently-added" && activeId && card.dataset.trackId === activeId;
        card.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (homeRecentRow) {
      for (const card of homeRecentRow.querySelectorAll(".media-card")) {
        const isMatch =
          originSection === "recently-played" && activeId && card.dataset.trackId === activeId;
        card.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (homePopularList) {
      for (const row of homePopularList.querySelectorAll(".popular-row")) {
        const isMatch =
          originSection === "popular-tracks" && activeId && row.dataset.trackId === activeId;
        row.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (homeMyPlaylistsGrid) {
      for (const card of homeMyPlaylistsGrid.querySelectorAll(".home-grid-card[data-playlist-id]")) {
        const isMatch =
          originSection === "playlist" &&
          Boolean(currentSnapshot?.filePath) &&
          activePlaybackOrigin?.playlistId === card.dataset.playlistId;
        card.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    if (playlistDetailTrackList) {
      for (const row of playlistDetailTrackList.querySelectorAll(".playlist-track-row")) {
        const isMatch =
          (activeId && row.dataset.trackId === activeId) ||
          (activePath && row.dataset.filePath === activePath);
        row.classList.toggle("is-playing", Boolean(isMatch));
      }
    }

    syncPlaylistDetailPlaybackIndicators();
  }

  // --- Home Dashboard Rendering (100% Real Local Data) ---
  function renderHomeDashboard() {
    updateHeroPlaybackUI();

    // Section 2: Made for You (Exactly 6 discovery cards)
    homeMadeForYou.innerHTML = "";
    btnRefreshDiscovery.disabled = tracks.length <= 1;
    if (madeForYouTracks.length === 0) {
      const p = document.createElement("p");
      p.className = "empty-inline-note";
      p.textContent = "Add music to your library to unlock random track discovery.";
      homeMadeForYou.appendChild(p);
    } else {
      const discoveryIds = madeForYouTracks.map((t) => t.id);
      for (const track of madeForYouTracks.slice(0, 6)) {
        homeMadeForYou.appendChild(
          buildMediaCard({
            trackId: track.id,
            title: track.title,
            subtitle: track.artist,
            artworkHash: track.artworkHash,
            onPlay: () =>
              playTrackById(track.id, discoveryIds, { section: "made-for-you", trackId: track.id }),
            onOpen: () =>
              playTrackById(track.id, discoveryIds, { section: "made-for-you", trackId: track.id }),
          }),
        );
      }
    }

    // Section 3: Split Grid - Recently Added (Exactly 3 cards)
    homeRecentlyAdded.innerHTML = "";
    if (recentlyAddedTracks.length === 0) {
      const p = document.createElement("p");
      p.className = "empty-inline-note";
      p.textContent = "Newly imported tracks will appear here.";
      homeRecentlyAdded.appendChild(p);
    } else {
      const addedIds = recentlyAddedTracks.map((t) => t.id);
      for (const track of recentlyAddedTracks.slice(0, 3)) {
        homeRecentlyAdded.appendChild(
          buildMediaCard({
            trackId: track.id,
            title: track.title,
            subtitle: track.artist,
            artworkHash: track.artworkHash,
            onPlay: () =>
              playTrackById(track.id, addedIds, { section: "recently-added", trackId: track.id }),
            onOpen: () =>
              playTrackById(track.id, addedIds, { section: "recently-added", trackId: track.id }),
          }),
        );
      }
    }

    // Section 3: Split Grid - Recently Played (Exactly 3 cards)
    homeRecentRow.innerHTML = "";
    if (recentTracks.length === 0) {
      const p = document.createElement("p");
      p.className = "empty-inline-note";
      p.textContent = "No listening history yet. Play a track to begin.";
      homeRecentRow.appendChild(p);
    } else {
      for (const track of recentTracks.slice(0, 3)) {
        homeRecentRow.appendChild(
          buildMediaCard({
            trackId: track.id,
            title: track.title,
            subtitle: track.artist,
            artworkHash: track.artworkHash,
            onPlay: () =>
              playTrackById(track.id, null, { section: "recently-played", trackId: track.id }),
            onOpen: () =>
              playTrackById(track.id, null, { section: "recently-played", trackId: track.id }),
          }),
        );
      }
    }

    // Section 4 Left Column: My Playlists
    renderHomePlaylistSections();

    // Section 4 Right Column: Popular Tracks (Independently scrollable ranked rows)
    homePopularList.innerHTML = "";
    if (popularTracks.length === 0) {
      const li = document.createElement("li");
      li.className = "empty-inline-note";
      li.textContent = "Play counts will appear here as you listen.";
      homePopularList.appendChild(li);
    } else {
      popularTracks.forEach((entry, idx) => {
        const li = document.createElement("li");
        li.className = "popular-row";
        li.dataset.trackId = entry.track.id;

        const rank = document.createElement("span");
        rank.className = "popular-rank";
        rank.textContent = String(idx + 1);

        const art = document.createElement("div");
        art.className = "popular-art";
        setArtImage(art, entry.track.artworkHash);

        const meta = document.createElement("div");
        meta.className = "popular-meta";
        const t = document.createElement("div");
        t.className = "popular-title";
        t.textContent = entry.track.title;
        const sub = document.createElement("div");
        sub.className = "popular-sub";
        sub.textContent = `${entry.track.artist}${entry.track.album ? ` · ${entry.track.album}` : ""}`;
        meta.append(t, sub);

        const plays = document.createElement("span");
        plays.className = "popular-plays";
        plays.textContent = `${entry.playCount} ${entry.playCount === 1 ? "play" : "plays"}`;

        const dur = document.createElement("span");
        dur.className = "popular-duration";
        dur.textContent =
          entry.track.durationMs != null ? formatTime(entry.track.durationMs) : "--:--";

        const playBtn = document.createElement("button");
        playBtn.type = "button";
        playBtn.className = "popular-play-btn";
        playBtn.title = `Play ${entry.track.title}`;
        playBtn.innerHTML = `<svg viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13l10-6.5-10-6.5z"/></svg>`;
        playBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          playTrackById(entry.track.id, null, {
            section: "popular-tracks",
            trackId: entry.track.id,
          });
        });

        li.addEventListener("click", () =>
          playTrackById(entry.track.id, null, {
            section: "popular-tracks",
            trackId: entry.track.id,
          }),
        );
        li.append(rank, art, meta, plays, dur, playBtn);
        homePopularList.appendChild(li);
      });
    }

    // Recently Played dedicated page
    recentPageList.innerHTML = "";
    if (recentTracks.length === 0) {
      recentEmpty.hidden = false;
    } else {
      recentEmpty.hidden = true;
      recentTracks.forEach((track, idx) => {
        const li = document.createElement("li");
        li.className = "popular-row";
        const rank = document.createElement("span");
        rank.className = "popular-rank";
        rank.textContent = String(idx + 1);
        const art = document.createElement("div");
        art.className = "popular-art";
        setArtImage(art, track.artworkHash);
        const meta = document.createElement("div");
        meta.className = "popular-meta";
        const t = document.createElement("div");
        t.className = "popular-title";
        t.textContent = track.title;
        const sub = document.createElement("div");
        sub.className = "popular-sub";
        sub.textContent = `${track.artist} — ${track.album}`;
        meta.append(t, sub);
        const dur = document.createElement("span");
        dur.className = "col-duration";
        dur.textContent = track.durationMs != null ? formatTime(track.durationMs) : "--:--";
        li.addEventListener("click", () =>
          playTrackById(track.id, null, { section: "recent-page", trackId: track.id }),
        );
        li.append(rank, art, meta, dur);
        recentPageList.appendChild(li);
      });
    }
    syncPlayingIndicators();
  }

  function collectDistinctArtworkHashes(trackList, max = 4) {
    const seen = new Set();
    for (const track of trackList) {
      if (track?.artworkHash && !seen.has(track.artworkHash)) {
        seen.add(track.artworkHash);
        if (seen.size >= max) break;
      }
    }
    return Array.from(seen);
  }

  function mountArtworkCollage(
    targetEl,
    hashes,
    className = "landscape-collage",
    fallbackEl = null,
  ) {
    const normalized = Array.isArray(hashes) ? hashes.filter(Boolean).slice(0, 4) : [];
    const key = normalized.join("|");
    if (targetEl.dataset.collageKey === key) {
      const existingGrid = targetEl.querySelector(`:scope > .${className}`);
      if (normalized.length === 0 || existingGrid) {
        if (fallbackEl) fallbackEl.hidden = Boolean(existingGrid);
        return;
      }
    }

    targetEl.dataset.collageKey = key;
    for (const oldGrid of targetEl.querySelectorAll(`:scope > .${className}`)) {
      oldGrid.remove();
    }
    if (fallbackEl) fallbackEl.hidden = false;
    if (normalized.length === 0) return;

    Promise.all(normalized.map((h) => resolveArtworkUrl(h))).then((urls) => {
      if (targetEl.dataset.collageKey !== key) return;
      const valid = urls.filter(Boolean);
      if (valid.length === 0) return;
      const grid = document.createElement("div");
      grid.className = `${className} ${className}--${Math.min(valid.length, 4)}`;
      for (const url of valid.slice(0, 4)) {
        const img = document.createElement("img");
        img.alt = "";
        img.src = url;
        grid.appendChild(img);
      }
      if (fallbackEl) fallbackEl.hidden = true;
      targetEl.prepend(grid);
    });
  }

  function openSmartCollection(collection, switchView = true, returnView = collectionReturnView) {
    collectionReturnView = returnView;
    activeCollection = collection;
    if (btnCollectionBack) {
      btnCollectionBack.textContent =
        collectionReturnView === "playlists" ? "← Back to Playlists" : "← Back to Home";
    }
    if (collectionEyebrow) {
      collectionEyebrow.textContent = collection.eyebrow ?? "SMART COLLECTION";
    }
    collectionTitle.textContent = collection.title;
    collectionDesc.textContent = collection.description;
    collectionCount.textContent = `${collection.tracksList.length} ${collection.tracksList.length === 1 ? "track" : "tracks"
      }`;
    const hashes = collectDistinctArtworkHashes(collection.tracksList, 4);
    if (hashes.length === 0) {
      delete collectionCollage.dataset.collageKey;
      collectionCollage.textContent = "♪";
    } else {
      collectionCollage.textContent = "";
      mountArtworkCollage(collectionCollage, hashes);
    }

    const orderedIds = collection.tracksList.map((t) => t.id);
    btnPlayCollection.disabled = collection.tracksList.length === 0;
    btnPlayCollection.onclick = () => {
      if (collection.tracksList.length > 0) {
        playTrackById(collection.tracksList[0].id, orderedIds, {
          section: "collection",
          trackId: collection.tracksList[0].id,
        });
      }
    };

    collectionTrackList.innerHTML = "";
    if (collection.tracksList.length === 0) {
      const emptyLi = document.createElement("li");
      emptyLi.className = "empty-inline-note";
      emptyLi.textContent =
        collection.emptyMessage ?? "No tracks in this collection yet.";
      collectionTrackList.appendChild(emptyLi);
    }
    collection.tracksList.forEach((track, idx) => {
      const li = document.createElement("li");
      li.className = "popular-row";

      const rank = document.createElement("span");
      rank.className = "popular-rank";
      rank.textContent = String(idx + 1);

      const art = document.createElement("div");
      art.className = "popular-art";
      setArtImage(art, track.artworkHash);

      const meta = document.createElement("div");
      meta.className = "popular-meta";
      const t = document.createElement("div");
      t.className = "popular-title";
      t.textContent = track.title;
      const sub = document.createElement("div");
      sub.className = "popular-sub";
      const plays = collection.playCountMap?.get(track.id);
      sub.textContent =
        plays != null
          ? `${track.artist} — ${track.album} · ${plays} ${plays === 1 ? "play" : "plays"}`
          : `${track.artist} — ${track.album}`;
      meta.append(t, sub);

      const dur = document.createElement("span");
      dur.className = "col-duration";
      dur.textContent = track.durationMs != null ? formatTime(track.durationMs) : "--:--";

      li.addEventListener("click", () =>
        playTrackById(track.id, orderedIds, { section: "collection", trackId: track.id }),
      );
      li.append(rank, art, meta, dur);
      collectionTrackList.appendChild(li);
    });

    if (switchView) {
      navigateTo("collection");
    }
  }

  // --- Playlist Overview UI (Milestone 4, Phase 4.2) ---
  function formatTrackCountLabel(count) {
    return `${count} ${count === 1 ? "track" : "tracks"}`;
  }

  function formatPlaylistMeta(playlist) {
    const countText = formatTrackCountLabel(playlist.trackCount ?? 0);
    if ((playlist.trackCount ?? 0) > 0 && (playlist.totalDurationMs ?? 0) > 0) {
      return `${countText} · ${formatTime(playlist.totalDurationMs)}`;
    }
    return countText;
  }

  function showPlaylistsFeedback(message, allowRetry = false) {
    if (!playlistsFeedback || !playlistsFeedbackText) return;
    if (!message) {
      playlistsFeedbackText.textContent = "";
      playlistsFeedback.hidden = true;
      if (btnPlaylistsRetry) btnPlaylistsRetry.hidden = true;
      return;
    }
    playlistsFeedbackText.textContent = message;
    playlistsFeedback.hidden = false;
    if (btnPlaylistsRetry) btnPlaylistsRetry.hidden = !allowRetry;
  }

  function createPlaylistFallbackIcon() {
    const wrap = document.createElement("div");
    wrap.className = "playlist-art-fallback";
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm12-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
    return wrap;
  }

  function createThreeDotIcon() {
    return `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg>`;
  }

  function clearPlaylistDropIndicators() {
    playlistDropTarget = null;
    if (!playlistsCustomGrid) return;
    for (const card of playlistsCustomGrid.querySelectorAll(".playlist-card")) {
      card.classList.remove("is-drop-before", "is-drop-after");
    }
  }

  function closePlaylistContextMenu() {
    if (activeContextMenuAnchor) {
      activeContextMenuAnchor.setAttribute("aria-expanded", "false");
      activeContextMenuAnchor = null;
    }
    if (playlistContextMenu) {
      playlistContextMenu.hidden = true;
      playlistContextMenu.innerHTML = "";
    }
  }

  function openPlaylistContextMenu({ type, playlist, anchorEl, clientX, clientY }) {
    if (!playlistContextMenu) return;
    closePlaylistContextMenu();

    const addItem = (label, onSelect, { disabled = false, danger = false } = {}) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = danger
        ? "playlist-context-item playlist-context-item--danger"
        : "playlist-context-item";
      btn.setAttribute("role", "menuitem");
      btn.textContent = label;
      btn.disabled = disabled;
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        closePlaylistContextMenu();
        onSelect();
      });
      playlistContextMenu.appendChild(btn);
    };

    if (type === "custom") {
      addItem("Open Playlist", () => openCustomPlaylistDetails(playlist));
      addItem(
        "Play Playlist",
        () => playCustomPlaylist(playlist),
        { disabled: (playlist.trackCount ?? 0) === 0 },
      );
      addItem("Customize Playlist", () => openPlaylistCustomizeModal(playlist));
      addItem("Rename Playlist", () => openPlaylistNameModal("rename", playlist));
      const divider = document.createElement("div");
      divider.className = "playlist-context-divider";
      divider.setAttribute("role", "separator");
      playlistContextMenu.appendChild(divider);
      addItem("Delete Playlist", () => openPlaylistDeleteModal(playlist), { danger: true });
    } else {
      const smartTracks = mostPlayedPlaylist?.tracks ?? [];
      const hasCustomCover = Boolean(mostPlayedPlaylist?.artworkPath);
      addItem("Open Most Played", () => openMostPlayedDetails());
      addItem(
        "Play Most Played",
        () => playMostPlayedPlaylist(),
        { disabled: smartTracks.length === 0 },
      );
      const divider = document.createElement("div");
      divider.className = "playlist-context-divider";
      divider.setAttribute("role", "separator");
      playlistContextMenu.appendChild(divider);
      addItem("Change Cover", () => changeMostPlayedCover());
      addItem("Reset to Default", () => resetMostPlayedCover(), {
        disabled: !hasCustomCover,
      });
    }

    if (anchorEl) {
      anchorEl.setAttribute("aria-expanded", "true");
      activeContextMenuAnchor = anchorEl;
    }

    playlistContextMenu.hidden = false;
    const menuRect = playlistContextMenu.getBoundingClientRect();
    let x = clientX;
    let y = clientY;
    if (anchorEl && (x == null || y == null)) {
      const rect = anchorEl.getBoundingClientRect();
      x = rect.right - menuRect.width;
      y = rect.bottom + 6;
    }
    const maxLeft = Math.max(8, window.innerWidth - menuRect.width - 10);
    const maxTop = Math.max(8, window.innerHeight - menuRect.height - 10);
    playlistContextMenu.style.left = `${Math.max(8, Math.min(x ?? 12, maxLeft))}px`;
    playlistContextMenu.style.top = `${Math.max(8, Math.min(y ?? 12, maxTop))}px`;
  }

  function openPlaylistNameModal(mode, playlist = null) {
    if (!playlistNameModal) return;
    closePlaylistContextMenu();
    playlistNameModalMode = mode;
    playlistNameTargetId = playlist?.id ?? null;
    isPlaylistNameSubmitting = false;

    if (mode === "rename" && playlist) {
      playlistNameModalTitle.textContent = "Rename Playlist";
      playlistNameModalSubtitle.textContent = `Choose a new name for "${playlist.name}".`;
      playlistNameInput.value = playlist.name;
      btnSubmitPlaylistName.textContent = "Save Name";
    } else {
      playlistNameModalTitle.textContent = "Create Playlist";
      playlistNameModalSubtitle.textContent =
        "Give your custom playlist a clear, memorable title.";
      playlistNameInput.value = "";
      btnSubmitPlaylistName.textContent = "Create Playlist";
    }

    playlistNameError.textContent = "";
    playlistNameError.hidden = true;
    btnSubmitPlaylistName.disabled = false;
    btnCancelPlaylistName.disabled = false;
    btnClosePlaylistName.disabled = false;
    playlistNameInput.disabled = false;

    playlistNameModal.hidden = false;
    requestAnimationFrame(() => {
      playlistNameInput.focus();
      if (mode === "rename") playlistNameInput.select();
    });
  }

  function closePlaylistNameModal() {
    if (isPlaylistNameSubmitting || !playlistNameModal) return;
    playlistNameModal.hidden = true;
    playlistNameModalMode = null;
    playlistNameTargetId = null;
    playlistNameError.textContent = "";
    playlistNameError.hidden = true;
  }

  async function submitPlaylistNameForm(e) {
    e.preventDefault();
    if (isPlaylistNameSubmitting) return;
    const trimmed = playlistNameInput.value.trim();
    if (!trimmed) {
      playlistNameError.textContent = "Please enter a playlist name.";
      playlistNameError.hidden = false;
      playlistNameInput.focus();
      return;
    }

    isPlaylistNameSubmitting = true;
    playlistNameError.hidden = true;
    btnSubmitPlaylistName.disabled = true;
    btnCancelPlaylistName.disabled = true;
    btnClosePlaylistName.disabled = true;
    playlistNameInput.disabled = true;

    try {
      showPlaylistsFeedback(null);
      if (playlistNameModalMode === "rename" && playlistNameTargetId) {
        const updated = await playlistRename(playlistNameTargetId, trimmed);
        pushNotification(`Renamed playlist to "${updated.name}".`);
        if (activeCollection?.kind === "playlist" && activeCollection.playlistId === updated.id) {
          activeCollection = { ...activeCollection, title: updated.name };
          if (!views.collection.hidden) openSmartCollection(activeCollection, false, collectionReturnView);
        }
        if (activePlaylistDetail?.kind === "custom" && activePlaylistDetail.id === updated.id) {
          activePlaylistDetail = { ...activePlaylistDetail, title: updated.name };
          if (!views.playlistDetail.hidden) renderPlaylistDetailHeader();
        }
      } else {
        const created = await playlistCreate(trimmed, null);
        pushNotification(`Created playlist "${created.name}".`);
      }

      isPlaylistNameSubmitting = false;
      closePlaylistNameModal();
      await refreshPlaylists({ showLoading: false });
    } catch (err) {
      isPlaylistNameSubmitting = false;
      btnSubmitPlaylistName.disabled = false;
      btnCancelPlaylistName.disabled = false;
      btnClosePlaylistName.disabled = false;
      playlistNameInput.disabled = false;
      playlistNameError.textContent = formatError(err);
      playlistNameError.hidden = false;
      playlistNameInput.focus();
    }
  }

  function openPlaylistDeleteModal(playlist) {
    if (!playlist || !playlistDeleteModal) return;
    closePlaylistContextMenu();
    pendingDeletePlaylist = playlist;
    isPlaylistDeleteInFlight = false;
    playlistDeleteModalSubtitle.textContent = `${playlist.name} · ${formatTrackCountLabel(playlist.trackCount ?? 0)}`;
    playlistDeleteModalMessage.textContent = `Are you sure you want to delete "${playlist.name}"?`;
    btnConfirmPlaylistDelete.disabled = false;
    btnCancelPlaylistDelete.disabled = false;
    btnClosePlaylistDelete.disabled = false;
    playlistDeleteModal.hidden = false;
  }

  function closePlaylistDeleteModal() {
    if (isPlaylistDeleteInFlight || !playlistDeleteModal) return;
    playlistDeleteModal.hidden = true;
    pendingDeletePlaylist = null;
  }

  function getCustomPlaylistCoverHashes(playlist) {
    if (playlist?.artworkPath) return [playlist.artworkPath];
    return Array.isArray(playlist?.artworkHashes) ? playlist.artworkHashes : [];
  }

  function hasPendingOrExistingCustomizeCover() {
    if (customizeCoverMode === "replace") {
      return Boolean(customizeSelectedSourcePath && customizeSelectedPreviewUrl);
    }
    if (customizeCoverMode === "remove") return false;
    return Boolean(customizeTargetPlaylist?.artworkPath);
  }

  function isPlaylistCustomizeDirty() {
    if (!customizeTargetPlaylist || !playlistCustomizeNameInput) return false;
    const nameChanged =
      playlistCustomizeNameInput.value.trim() !== (customizeTargetPlaylist.name ?? "").trim();
    const coverChanged = customizeCoverMode !== "keep";
    return nameChanged || coverChanged;
  }

  function renderPlaylistCustomizePreview() {
    if (!playlistCustomizePreview) return;
    for (const oldImg of playlistCustomizePreview.querySelectorAll(
      ":scope > img.playlist-customize-preview-img",
    )) {
      oldImg.remove();
    }

    if (customizeCoverMode === "replace" && customizeSelectedPreviewUrl) {
      delete playlistCustomizePreview.dataset.collageKey;
      for (const oldGrid of playlistCustomizePreview.querySelectorAll(":scope > .landscape-collage")) {
        oldGrid.remove();
      }
      if (playlistCustomizePreviewFallback) playlistCustomizePreviewFallback.hidden = true;
      const img = document.createElement("img");
      img.className = "playlist-customize-preview-img";
      img.alt = "Selected custom cover artwork";
      img.src = customizeSelectedPreviewUrl;
      playlistCustomizePreview.prepend(img);
      return;
    }

    const hashes =
      customizeCoverMode === "remove"
        ? (customizeTargetPlaylist?.artworkHashes ?? [])
        : getCustomPlaylistCoverHashes(customizeTargetPlaylist);
    mountArtworkCollage(
      playlistCustomizePreview,
      hashes,
      "landscape-collage",
      playlistCustomizePreviewFallback,
    );
  }

  function updatePlaylistCustomizeControls() {
    const locked = isCustomizeSubmitting || isCustomizePickingCover;
    if (playlistCustomizeNameInput) playlistCustomizeNameInput.disabled = locked;
    if (btnCustomizeChangeCover) btnCustomizeChangeCover.disabled = locked;
    if (btnCustomizeRemoveCover) {
      btnCustomizeRemoveCover.disabled = locked || !hasPendingOrExistingCustomizeCover();
    }
    if (btnCancelPlaylistCustomize) btnCancelPlaylistCustomize.disabled = locked;
    if (btnClosePlaylistCustomize) btnClosePlaylistCustomize.disabled = locked;
    if (btnSubmitPlaylistCustomize) {
      btnSubmitPlaylistCustomize.disabled = locked || !isPlaylistCustomizeDirty();
    }
  }

  function openPlaylistCustomizeModal(playlist) {
    if (!playlist || !playlistCustomizeModal) return;
    closePlaylistContextMenu();
    customizeTargetPlaylist = playlist;
    customizeCoverMode = "keep";
    customizeSelectedSourcePath = null;
    customizeSelectedPreviewUrl = null;
    isCustomizeSubmitting = false;
    isCustomizePickingCover = false;

    if (playlistCustomizeModalSubtitle) {
      playlistCustomizeModalSubtitle.textContent = `Editing "${playlist.name}" · ${formatTrackCountLabel(playlist.trackCount ?? 0)}`;
    }
    if (playlistCustomizeNameInput) {
      playlistCustomizeNameInput.value = playlist.name ?? "";
    }
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }

    renderPlaylistCustomizePreview();
    updatePlaylistCustomizeControls();

    playlistCustomizeModal.hidden = false;
    requestAnimationFrame(() => {
      playlistCustomizeNameInput?.focus();
      playlistCustomizeNameInput?.select();
    });
  }

  function closePlaylistCustomizeModal(force = false) {
    if (!force && (isCustomizeSubmitting || isCustomizePickingCover)) return;
    if (!playlistCustomizeModal) return;
    playlistCustomizeModal.hidden = true;
    customizeTargetPlaylist = null;
    customizeCoverMode = "keep";
    customizeSelectedSourcePath = null;
    customizeSelectedPreviewUrl = null;
    isCustomizeSubmitting = false;
    isCustomizePickingCover = false;
    if (playlistCustomizePreview) {
      delete playlistCustomizePreview.dataset.collageKey;
      for (const el of playlistCustomizePreview.querySelectorAll(
        ":scope > img.playlist-customize-preview-img, :scope > .landscape-collage",
      )) {
        el.remove();
      }
    }
    if (playlistCustomizePreviewFallback) playlistCustomizePreviewFallback.hidden = false;
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }
  }

  async function pickPlaylistCustomizeCover() {
    if (isCustomizeSubmitting || isCustomizePickingCover || !customizeTargetPlaylist) return;
    isCustomizePickingCover = true;
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }
    updatePlaylistCustomizeControls();

    try {
      const selection = await playlistPickCoverImage();
      isCustomizePickingCover = false;
      if (selection?.sourcePath && selection?.previewDataUrl) {
        customizeCoverMode = "replace";
        customizeSelectedSourcePath = selection.sourcePath;
        customizeSelectedPreviewUrl = selection.previewDataUrl;
        renderPlaylistCustomizePreview();
      }
      updatePlaylistCustomizeControls();
    } catch (err) {
      isCustomizePickingCover = false;
      if (playlistCustomizeError) {
        playlistCustomizeError.textContent = formatError(err);
        playlistCustomizeError.hidden = false;
      }
      updatePlaylistCustomizeControls();
    }
  }

  function removePlaylistCustomizeCover() {
    if (isCustomizeSubmitting || isCustomizePickingCover || !customizeTargetPlaylist) return;
    customizeSelectedSourcePath = null;
    customizeSelectedPreviewUrl = null;
    customizeCoverMode = customizeTargetPlaylist.artworkPath ? "remove" : "keep";
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }
    renderPlaylistCustomizePreview();
    updatePlaylistCustomizeControls();
  }

  async function submitPlaylistCustomizeForm(e) {
    e.preventDefault();
    if (isCustomizeSubmitting || isCustomizePickingCover || !customizeTargetPlaylist) return;

    const trimmed = playlistCustomizeNameInput?.value.trim() ?? "";
    if (!trimmed) {
      if (playlistCustomizeError) {
        playlistCustomizeError.textContent = "Please enter a playlist name.";
        playlistCustomizeError.hidden = false;
      }
      playlistCustomizeNameInput?.focus();
      return;
    }

    if (!isPlaylistCustomizeDirty()) return;

    const targetId = customizeTargetPlaylist.id;
    const coverMode = customizeCoverMode;
    const sourcePath = coverMode === "replace" ? customizeSelectedSourcePath : null;

    isCustomizeSubmitting = true;
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }
    updatePlaylistCustomizeControls();

    try {
      showPlaylistsFeedback(null);
      const updated = await playlistCustomize(targetId, trimmed, coverMode, sourcePath);
      if (updated?.artworkPath) {
        artworkCache.delete(updated.artworkPath);
      }
      pushNotification(`Updated playlist "${updated.name}".`);

      if (activeCollection?.kind === "playlist" && activeCollection.playlistId === updated.id) {
        activeCollection = {
          ...activeCollection,
          title: updated.name,
          artworkPath: updated.artworkPath ?? null,
        };
        if (!views.collection.hidden) openSmartCollection(activeCollection, false, collectionReturnView);
      }

      if (activePlaylistDetail?.kind === "custom" && activePlaylistDetail.id === updated.id) {
        activePlaylistDetail = {
          ...activePlaylistDetail,
          title: updated.name,
          artworkPath: updated.artworkPath ?? null,
          artworkHashes: updated.artworkHashes ?? [],
        };
        lastDetailBackdropKey = "";
        lastDetailVinylKey = "";
        if (!views.playlistDetail.hidden) {
          renderPlaylistDetailHeader();
          renderPlaylistDetailArtwork(activePlaylistDetail);
        }
      }

      isCustomizeSubmitting = false;
      closePlaylistCustomizeModal(true);
      await refreshPlaylists({ showLoading: false });
    } catch (err) {
      isCustomizeSubmitting = false;
      if (playlistCustomizeError) {
        playlistCustomizeError.textContent = formatError(err);
        playlistCustomizeError.hidden = false;
      }
      updatePlaylistCustomizeControls();
      playlistCustomizeNameInput?.focus();
    }
  }

  function updateAddSongsControls() {
    const selectedCount = addSongsSelectedIds.size;
    if (playlistAddSongsSelectedCount) {
      playlistAddSongsSelectedCount.textContent = `${selectedCount} selected`;
    }
    const locked = isAddSongsLoading || isAddSongsSubmitting;
    if (playlistAddSongsSearch) playlistAddSongsSearch.disabled = locked;
    if (btnCancelPlaylistAddSongs) btnCancelPlaylistAddSongs.disabled = isAddSongsSubmitting;
    if (btnClosePlaylistAddSongs) btnClosePlaylistAddSongs.disabled = isAddSongsSubmitting;
    if (btnSubmitPlaylistAddSongs) {
      btnSubmitPlaylistAddSongs.disabled = locked || selectedCount === 0;
    }
  }

  function renderPlaylistAddSongsList() {
    if (!playlistAddSongsList || !playlistAddSongsEmpty) return;
    playlistAddSongsList.innerHTML = "";

    if (isAddSongsLoading) {
      playlistAddSongsList.hidden = true;
      if (playlistAddSongsEmptyText) {
        playlistAddSongsEmptyText.textContent = "Loading your local music library...";
      }
      playlistAddSongsEmpty.hidden = false;
      updateAddSongsControls();
      return;
    }

    const availableTracks = addSongsLibraryTracks.filter(
      (track) => !addSongsMembershipMap.has(track.id),
    );
    const availableIdSet = new Set(availableTracks.map((track) => track.id));
    for (const id of Array.from(addSongsSelectedIds)) {
      if (!availableIdSet.has(id)) addSongsSelectedIds.delete(id);
    }

    const query = (playlistAddSongsSearch?.value ?? "").trim().toLowerCase();
    const filtered = availableTracks.filter((track) => {
      if (!query) return true;
      const title = (track.title ?? "").toLowerCase();
      const artist = (track.artist ?? "").toLowerCase();
      const album = (track.album ?? "").toLowerCase();
      return title.includes(query) || artist.includes(query) || album.includes(query);
    });

    if (filtered.length === 0) {
      playlistAddSongsList.hidden = true;
      if (playlistAddSongsEmptyText) {
        if (addSongsLibraryTracks.length === 0) {
          playlistAddSongsEmptyText.textContent =
            "Your music library is empty. Add local audio files first.";
        } else if (availableTracks.length === 0) {
          playlistAddSongsEmptyText.textContent =
            "All your library tracks are already organized into playlists.";
        } else {
          playlistAddSongsEmptyText.textContent = "No matching tracks found.";
        }
      }
      playlistAddSongsEmpty.hidden = false;
      updateAddSongsControls();
      return;
    }

    playlistAddSongsEmpty.hidden = true;
    playlistAddSongsList.hidden = false;

    const fragment = document.createDocumentFragment();
    for (const track of filtered) {
      const isChecked = addSongsSelectedIds.has(track.id);

      const li = document.createElement("li");
      li.className = "playlist-add-song-row";
      if (isChecked) li.classList.add("is-selected");
      li.dataset.trackId = track.id;

      const checkbox = document.createElement("input");
      checkbox.type = "checkbox";
      checkbox.className = "playlist-add-song-check";
      checkbox.checked = isChecked;
      checkbox.disabled = isAddSongsSubmitting;
      checkbox.setAttribute("aria-label", `Select ${track.title}`);

      const artEl = document.createElement("div");
      artEl.className = "playlist-add-song-art";
      artEl.textContent = "♪";
      setArtImage(artEl, track.artworkHash);

      const meta = document.createElement("div");
      meta.className = "playlist-add-song-meta";
      const titleEl = document.createElement("span");
      titleEl.className = "playlist-add-song-title";
      titleEl.textContent = track.title;
      titleEl.title = track.title;
      const artistEl = document.createElement("span");
      artistEl.className = "playlist-add-song-artist";
      artistEl.textContent = track.artist || "Unknown Artist";
      artistEl.title = artistEl.textContent;
      meta.append(titleEl, artistEl);

      const durEl = document.createElement("span");
      durEl.className = "playlist-add-song-duration";
      durEl.textContent = track.durationMs != null ? formatTime(track.durationMs) : "--:--";

      li.append(checkbox, artEl, meta, durEl);

      const toggleSelection = () => {
        if (isAddSongsSubmitting) return;
        if (addSongsSelectedIds.has(track.id)) {
          addSongsSelectedIds.delete(track.id);
        } else {
          addSongsSelectedIds.add(track.id);
        }
        const nowChecked = addSongsSelectedIds.has(track.id);
        checkbox.checked = nowChecked;
        li.classList.toggle("is-selected", nowChecked);
        updateAddSongsControls();
      };

      checkbox.addEventListener("click", (e) => {
        e.stopPropagation();
        if (isAddSongsSubmitting) return;
        if (checkbox.checked) addSongsSelectedIds.add(track.id);
        else addSongsSelectedIds.delete(track.id);
        li.classList.toggle("is-selected", checkbox.checked);
        updateAddSongsControls();
      });

      li.addEventListener("click", toggleSelection);
      fragment.appendChild(li);
    }

    playlistAddSongsList.appendChild(fragment);
    updateAddSongsControls();
  }

  async function openPlaylistAddSongsModal() {
    if (
      !playlistAddSongsModal ||
      !activePlaylistDetail ||
      activePlaylistDetail.kind !== "custom" ||
      activePlaylistDetail.readOnly
    ) {
      return;
    }

    const seq = ++addSongsLoadSeq;
    addSongsTargetPlaylistId = activePlaylistDetail.id;
    addSongsTargetPlaylistName = activePlaylistDetail.title;
    addSongsSelectedIds.clear();
    addSongsMembershipMap = new Map();
    isAddSongsLoading = true;
    isAddSongsSubmitting = false;

    if (playlistAddSongsSubtitle) {
      playlistAddSongsSubtitle.textContent = `Add local library tracks to "${addSongsTargetPlaylistName}".`;
    }
    if (playlistAddSongsSearch) playlistAddSongsSearch.value = "";
    if (playlistAddSongsError) {
      playlistAddSongsError.textContent = "";
      playlistAddSongsError.hidden = true;
    }

    renderPlaylistAddSongsList();
    playlistAddSongsModal.hidden = false;

    try {
      const [loadedTracks, latestPlaylists] = await Promise.all([
        libraryListTracks().catch(() => tracks),
        playlistList().catch(() => customPlaylists),
      ]);
      if (seq !== addSongsLoadSeq || playlistAddSongsModal.hidden) return;

      addSongsLibraryTracks = Array.isArray(loadedTracks) ? loadedTracks : tracks;
      const playlistSource = Array.isArray(latestPlaylists) ? latestPlaylists : customPlaylists;

      const nextMap = new Map();
      await Promise.all(
        playlistSource.map(async (pl) => {
          try {
            const entries = await playlistGetTracks(pl.id);
            for (const entry of entries ?? []) {
              const tId = entry?.track?.id;
              if (tId) {
                nextMap.set(tId, {
                  trackId: tId,
                  playlistId: pl.id,
                  playlistName: pl.name,
                });
              }
            }
          } catch {
            // Ignore per-playlist read failure; individual membership check below still catches conflicts.
          }
        }),
      );

      await Promise.all(
        addSongsLibraryTracks.map(async (t) => {
          try {
            const mem = await playlistGetTrackMembership(t.id);
            if (mem && !Array.isArray(mem) && mem.playlistId) {
              nextMap.set(t.id, mem);
            }
          } catch {
            // Authoritative check remains in backend playlist_add_tracks transaction.
          }
        }),
      );

      if (seq !== addSongsLoadSeq || playlistAddSongsModal.hidden) return;
      addSongsMembershipMap = nextMap;
      isAddSongsLoading = false;
      renderPlaylistAddSongsList();
      requestAnimationFrame(() => playlistAddSongsSearch?.focus());
    } catch (err) {
      if (seq !== addSongsLoadSeq || playlistAddSongsModal.hidden) return;
      isAddSongsLoading = false;
      if (playlistAddSongsError) {
        playlistAddSongsError.textContent = `Could not load library tracks: ${formatError(err)}`;
        playlistAddSongsError.hidden = false;
      }
      renderPlaylistAddSongsList();
    }
  }

  function closePlaylistAddSongsModal(force = false) {
    if (!playlistAddSongsModal) return;
    if (!force && isAddSongsSubmitting) return;
    addSongsLoadSeq += 1;
    playlistAddSongsModal.hidden = true;
    addSongsTargetPlaylistId = null;
    addSongsTargetPlaylistName = "";
    addSongsSelectedIds.clear();
    isAddSongsLoading = false;
    isAddSongsSubmitting = false;
    if (playlistAddSongsList) playlistAddSongsList.innerHTML = "";
    if (playlistAddSongsError) {
      playlistAddSongsError.textContent = "";
      playlistAddSongsError.hidden = true;
    }
  }

  async function submitPlaylistAddSongs() {
    if (
      isAddSongsLoading ||
      isAddSongsSubmitting ||
      !addSongsTargetPlaylistId ||
      addSongsSelectedIds.size === 0
    ) {
      return;
    }

    const targetId = addSongsTargetPlaylistId;
    const targetName = addSongsTargetPlaylistName;
    const selectedIds = Array.from(addSongsSelectedIds);

    isAddSongsSubmitting = true;
    updateAddSongsControls();

    try {
      // Pre-flight membership check using existing backend membership API before atomic batch insert.
      const memberships = await Promise.all(
        selectedIds.map((trackId) => playlistGetTrackMembership(trackId).catch(() => null)),
      );
      const conflictIdx = memberships.findIndex(
        (m) => m && !Array.isArray(m) && m.playlistId,
      );
      if (conflictIdx !== -1) {
        const conflictMem = memberships[conflictIdx];
        const conflictTrack = addSongsLibraryTracks.find(
          (t) => t.id === selectedIds[conflictIdx],
        );
        addSongsMembershipMap.set(selectedIds[conflictIdx], conflictMem);
        isAddSongsSubmitting = false;
        renderPlaylistAddSongsList();
        if (playlistAddSongsError) {
          playlistAddSongsError.textContent =
            conflictMem.playlistId === targetId
              ? `"${conflictTrack?.title ?? selectedIds[conflictIdx]}" is already in "${conflictMem.playlistName}". No tracks were added.`
              : `"${conflictTrack?.title ?? selectedIds[conflictIdx]}" already belongs to playlist "${conflictMem.playlistName}". Deselect it before adding — no tracks were added.`;
          playlistAddSongsError.hidden = false;
        }
        return;
      }

      await playlistAddTracks(targetId, selectedIds);
      isAddSongsSubmitting = false;
      closePlaylistAddSongsModal(true);

      await refreshPlaylists({ showLoading: false });
      const msg = `Added ${selectedIds.length} ${selectedIds.length === 1 ? "track" : "tracks"} to "${targetName}".`;
      pushNotification(msg);
      if (activePlaylistDetail?.kind === "custom" && activePlaylistDetail.id === targetId && !views.playlistDetail.hidden) {
        showPlaylistDetailFeedback(msg, false, 4500);
      }
    } catch (err) {
      isAddSongsSubmitting = false;
      updateAddSongsControls();
      if (playlistAddSongsError) {
        playlistAddSongsError.textContent = formatError(err);
        playlistAddSongsError.hidden = false;
      }
    }
  }

  async function executePlaylistDelete() {
    if (isPlaylistDeleteInFlight || !pendingDeletePlaylist) return;
    const target = pendingDeletePlaylist;
    isPlaylistDeleteInFlight = true;
    btnConfirmPlaylistDelete.disabled = true;
    btnCancelPlaylistDelete.disabled = true;
    btnClosePlaylistDelete.disabled = true;

    try {
      showPlaylistsFeedback(null);
      await playlistDelete(target.id);
      isPlaylistDeleteInFlight = false;
      closePlaylistDeleteModal();
      pushNotification(`Deleted playlist "${target.name}".`);

      if (activeCollection?.kind === "playlist" && activeCollection.playlistId === target.id) {
        activeCollection = null;
        if (!views.collection.hidden) navigateTo("playlists");
      }
      if (activePlaylistDetail?.kind === "custom" && activePlaylistDetail.id === target.id) {
        activePlaylistDetail = null;
        if (!views.playlistDetail.hidden) navigateTo("playlists");
      }
      await refreshPlaylists({ showLoading: false });
    } catch (err) {
      isPlaylistDeleteInFlight = false;
      closePlaylistDeleteModal();
      showPlaylistsFeedback(formatError(err));
    }
  }

  // --- Cinematic Playlist Detail View (Milestone 4, Phase 4.3) ---
  function showPlaylistDetailFeedback(message, allowRetry = false, autoDismissMs = 0) {
    if (!playlistDetailFeedback || !playlistDetailFeedbackText) return;
    if (detailFeedbackTimer) {
      window.clearTimeout(detailFeedbackTimer);
      detailFeedbackTimer = null;
    }
    if (!message) {
      playlistDetailFeedbackText.textContent = "";
      playlistDetailFeedback.hidden = true;
      if (btnPlaylistDetailRetry) btnPlaylistDetailRetry.hidden = true;
      return;
    }
    playlistDetailFeedbackText.textContent = message;
    playlistDetailFeedback.hidden = false;
    if (btnPlaylistDetailRetry) btnPlaylistDetailRetry.hidden = !allowRetry;
    if (autoDismissMs > 0) {
      detailFeedbackTimer = window.setTimeout(() => {
        showPlaylistDetailFeedback(null);
      }, autoDismissMs);
    }
  }

  function resolveDetailVinylTrack(detail = activePlaylistDetail) {
    const list = detail?.tracksList ?? [];
    if (list.length === 0) return null;

    const activeId = currentSnapshot?.currentTrackId ?? null;
    const activePath = currentSnapshot?.filePath ?? null;
    if (activeId || activePath) {
      const playingMatch = list.find(
        (track) =>
          (activeId && track.id === activeId) ||
          (activePath && track.filePath === activePath),
      );
      if (playingMatch) return playingMatch;
    }

    if (selectedDetailTrackId) {
      const selectedMatch = list.find((track) => track.id === selectedDetailTrackId);
      if (selectedMatch) return selectedMatch;
    }

    return list[0];
  }

  function updatePlaylistDetailVinylArtwork(detail = activePlaylistDetail) {
    if (!playlistDetailVinylLabel || !detail) return;
    const vinylTrack = resolveDetailVinylTrack(detail);
    const vinylHashes = vinylTrack?.artworkHash ? [vinylTrack.artworkHash] : [];
    const nextKey = `${vinylTrack?.id ?? "none"}:${vinylHashes.join("|")}`;
    if (
      nextKey === lastDetailVinylKey &&
      playlistDetailVinylLabel.dataset.collageKey === vinylHashes.join("|")
    ) {
      return;
    }
    lastDetailVinylKey = nextKey;
    mountArtworkCollage(
      playlistDetailVinylLabel,
      vinylHashes,
      "landscape-collage",
      playlistDetailVinylFallback,
    );
  }

  function syncPlaylistDetailSelectionClasses() {
    if (!playlistDetailTrackList) return;
    for (const row of playlistDetailTrackList.querySelectorAll(".playlist-track-row")) {
      row.classList.toggle("is-selected", row.dataset.trackId === selectedDetailTrackId);
    }
  }

  function getPlayableDetailTrackIds() {
    if (!activePlaylistDetail?.tracksList?.length) return [];
    return activePlaylistDetail.tracksList
      .filter((track) => track.available !== false)
      .map((track) => track.id);
  }

  function syncPlaylistDetailPlaybackIndicators() {
    if (!playlistDetailVinyl) return;
    const activeId = currentSnapshot?.currentTrackId ?? null;
    const isPlaying = currentSnapshot?.status === "playing";
    const tracksInDetail = activePlaylistDetail?.tracksList ?? [];
    const detailMatchesActiveTrack = Boolean(
      activeId && tracksInDetail.some((track) => track.id === activeId),
    );
    const queue = Array.isArray(currentSnapshot?.queue) ? currentSnapshot.queue : [];
    const detailIds = new Set(tracksInDetail.map((t) => t.id));
    const isDetailContextActive =
      detailMatchesActiveTrack &&
      (queue.length === 0 || queue.every((id) => detailIds.has(id)));

    playlistDetailVinyl.classList.toggle("is-spinning", Boolean(isPlaying && isDetailContextActive));

    if (btnPlaylistDetailShuffle) {
      btnPlaylistDetailShuffle.classList.toggle(
        "is-active",
        Boolean(isDetailContextActive && currentSnapshot?.shuffle),
      );
    }

    if (activePlaylistDetail && !views.playlistDetail?.hidden) {
      updatePlaylistDetailVinylArtwork(activePlaylistDetail);
    }
  }

  function syncMostPlayedDetailAfterCoverChange(updatedSmart) {
    mostPlayedPlaylist = updatedSmart;
    renderSmartPlaylistsGrid();
    renderHomePlaylistSections();

    if (activePlaylistDetail?.kind === "smart" && !views.playlistDetail.hidden) {
      const tracksList = (updatedSmart?.tracks ?? []).map((entry) => entry.track);
      const playCountMap = new Map(
        (updatedSmart?.tracks ?? []).map((entry) => [entry.track.id, entry.playCount]),
      );
      renderPlaylistDetailView({
        ...activePlaylistDetail,
        title: updatedSmart?.name ?? activePlaylistDetail.title,
        description: updatedSmart?.description ?? activePlaylistDetail.description,
        totalDurationMs: tracksList.reduce((sum, t) => sum + (t.durationMs ?? 0), 0),
        artworkHashes: collectDistinctArtworkHashes(tracksList, 4),
        artworkPath: updatedSmart?.artworkPath ?? null,
        tracksList,
        playCountMap,
      });
    }
  }

  async function changeMostPlayedCover() {
    try {
      showPlaylistsFeedback(null);
      const selection = await playlistPickCoverImage();
      if (!selection?.sourcePath) return;
      const updated = await playlistSetMostPlayedCover("replace", selection.sourcePath, 50);
      syncMostPlayedDetailAfterCoverChange(updated);
      pushNotification("Updated Most Played custom cover artwork.");
    } catch (err) {
      showPlaylistsFeedback(`Failed to update Most Played cover: ${formatError(err)}`);
    }
  }

  async function resetMostPlayedCover() {
    if (!mostPlayedPlaylist?.artworkPath) return;
    try {
      showPlaylistsFeedback(null);
      const updated = await playlistSetMostPlayedCover("remove", null, 50);
      syncMostPlayedDetailAfterCoverChange(updated);
      pushNotification("Reset Most Played cover to automatic collage.");
    } catch (err) {
      showPlaylistsFeedback(`Failed to reset Most Played cover: ${formatError(err)}`);
    }
  }

  function mountPreferredArtworkOrCollage(
    targetEl,
    customHash,
    fallbackHashes,
    className = "landscape-collage",
    fallbackEl = null,
  ) {
    const normalizedFallback = Array.isArray(fallbackHashes)
      ? fallbackHashes.filter(Boolean).slice(0, 4)
      : [];
    const prefKey = `${customHash ?? ""}|${normalizedFallback.join(",")}`;
    if (!customHash) {
      delete targetEl.dataset.preferredArtKey;
      mountArtworkCollage(targetEl, normalizedFallback, className, fallbackEl);
      return;
    }

    targetEl.dataset.preferredArtKey = prefKey;
    mountArtworkCollage(targetEl, [customHash], className, fallbackEl);
    resolveArtworkUrl(customHash).then((url) => {
      if (targetEl.dataset.preferredArtKey !== prefKey) return;
      if (!url) {
        mountArtworkCollage(targetEl, normalizedFallback, className, fallbackEl);
      }
    });
  }

  function renderPlaylistDetailArtwork(detail) {
    updatePlaylistDetailVinylArtwork(detail);

    if (!playlistDetailBgMedia) return;
    const autoHashes =
      detail.artworkHashes?.length > 0
        ? detail.artworkHashes.slice(0, 4)
        : collectDistinctArtworkHashes(detail.tracksList, 4);
    const customHash = detail.artworkPath ?? null;
    const hashes = customHash ? [customHash] : autoHashes;

    const backdropKey = `${customHash ?? ""}|${autoHashes.join(",")}`;
    if (backdropKey === lastDetailBackdropKey) return;
    lastDetailBackdropKey = backdropKey;

    if (hashes.length === 0) {
      playlistDetailBgMedia.classList.remove("is-ready");
      delete playlistDetailBgMedia.dataset.collageKey;
      playlistDetailBgMedia.innerHTML = "";
      return;
    }

    const paintHashes = async (candidateHashes) => {
      const urls = await Promise.all(candidateHashes.map((h) => resolveArtworkUrl(h)));
      if (lastDetailBackdropKey !== backdropKey) return false;
      const valid = urls.filter(Boolean);
      if (valid.length === 0) return false;

      playlistDetailBgMedia.innerHTML = "";
      const grid = document.createElement("div");
      grid.className = `landscape-collage landscape-collage--${Math.min(valid.length, 4)}`;
      for (const url of valid.slice(0, 4)) {
        const img = document.createElement("img");
        img.alt = "";
        img.src = url;
        grid.appendChild(img);
      }
      playlistDetailBgMedia.appendChild(grid);
      requestAnimationFrame(() => {
        if (lastDetailBackdropKey === backdropKey) {
          playlistDetailBgMedia.classList.add("is-ready");
        }
      });
      return true;
    };

    playlistDetailBgMedia.classList.remove("is-ready");
    paintHashes(hashes).then(async (rendered) => {
      if (lastDetailBackdropKey !== backdropKey) return;
      if (!rendered && customHash && autoHashes.length > 0) {
        const fallbackRendered = await paintHashes(autoHashes);
        if (!fallbackRendered && lastDetailBackdropKey === backdropKey) {
          playlistDetailBgMedia.innerHTML = "";
        }
      } else if (!rendered) {
        playlistDetailBgMedia.innerHTML = "";
      }
    });
  }

  function renderPlaylistDetailHeader() {
    const detail = activePlaylistDetail;
    if (!detail) return;

    if (playlistDetailType) playlistDetailType.textContent = detail.typeLabel;
    if (playlistDetailReadonlyPill) playlistDetailReadonlyPill.hidden = !detail.readOnly;

    if (playlistDetailTitle) {
      playlistDetailTitle.textContent = detail.title;
      playlistDetailTitle.title = detail.title;
    }

    const totalCount = detail.tracksList.length;
    const totalMs =
      detail.totalDurationMs != null
        ? detail.totalDurationMs
        : detail.tracksList.reduce((sum, track) => sum + (track.durationMs ?? 0), 0);

    if (playlistDetailCount) {
      playlistDetailCount.textContent = formatTrackCountLabel(totalCount);
    }
    if (playlistDetailDuration) {
      playlistDetailDuration.textContent = totalMs > 0 ? formatTime(totalMs) : "0:00";
    }
    if (playlistDetailDesc) {
      if (detail.description) {
        playlistDetailDesc.textContent = `· ${detail.description}`;
        playlistDetailDesc.hidden = false;
      } else {
        playlistDetailDesc.textContent = "";
        playlistDetailDesc.hidden = true;
      }
    }

    const playableCount = getPlayableDetailTrackIds().length;
    if (btnPlaylistDetailPlay) btnPlaylistDetailPlay.disabled = playableCount === 0;
    if (btnPlaylistDetailShuffle) btnPlaylistDetailShuffle.disabled = playableCount === 0;
    if (btnPlaylistDetailAddSongs) {
      const canAddSongs = detail.kind === "custom" && !detail.readOnly;
      btnPlaylistDetailAddSongs.hidden = !canAddSongs;
      btnPlaylistDetailAddSongs.disabled = !canAddSongs;
    }
  }

  function buildPlaylistDetailTrackRow(track) {
    const li = document.createElement("li");
    li.className = "playlist-track-row";
    li.dataset.trackId = track.id;
    li.dataset.filePath = track.filePath;
    li.tabIndex = 0;

    const indexEl = document.createElement("span");
    indexEl.className = "playlist-track-index";

    const artEl = document.createElement("div");
    artEl.className = "playlist-track-art";
    artEl.textContent = "♪";

    const titleWrap = document.createElement("div");
    titleWrap.className = "playlist-track-title-wrap";
    const titleEl = document.createElement("span");
    titleEl.className = "playlist-track-title";
    const unavailableBadge = document.createElement("span");
    unavailableBadge.className = "track-badge";
    unavailableBadge.textContent = "Unavailable";
    unavailableBadge.hidden = true;
    titleWrap.append(titleEl, unavailableBadge);

    const artistEl = document.createElement("span");
    artistEl.className = "playlist-track-cell";

    const albumEl = document.createElement("span");
    albumEl.className = "playlist-track-cell playlist-track-cell--album";

    const playsEl = document.createElement("span");
    playsEl.className = "playlist-track-plays";

    const durEl = document.createElement("span");
    durEl.className = "playlist-track-duration";

    const actionsCell = document.createElement("div");
    actionsCell.className = "track-row-actions";

    const favBtn = document.createElement("button");
    favBtn.type = "button";
    favBtn.className = "row-fav-btn";
    favBtn.dataset.trackId = track.id;
    favBtn.innerHTML = HEART_ICON_SVG;

    const queueNextBtn = document.createElement("button");
    queueNextBtn.type = "button";
    queueNextBtn.className = "row-action-btn";
    queueNextBtn.innerHTML = QUEUE_NEXT_ICON_SVG;

    const playBtn = document.createElement("button");
    playBtn.type = "button";
    playBtn.className = "playlist-track-play-btn";
    playBtn.innerHTML = `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l10-6.5-10-6.5z"/></svg>`;

    actionsCell.append(favBtn, queueNextBtn, playBtn);

    const menuBtn = document.createElement("button");
    menuBtn.type = "button";
    menuBtn.className = "playlist-track-menu-btn";
    menuBtn.title = `Actions for ${track.title}`;
    menuBtn.setAttribute("aria-label", `Actions for ${track.title}`);
    menuBtn.setAttribute("aria-haspopup", "menu");
    menuBtn.setAttribute("aria-expanded", "false");
    menuBtn.innerHTML = createThreeDotIcon();

    li.append(indexEl, artEl, titleWrap, artistEl, albumEl, playsEl, durEl, actionsCell, menuBtn);
    li._refs = {
      indexEl,
      artEl,
      titleEl,
      unavailableBadge,
      artistEl,
      albumEl,
      playsEl,
      durEl,
      favBtn,
      queueNextBtn,
      playBtn,
      menuBtn,
    };

    favBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      handleToggleFavorite(li.dataset.trackId);
    });

    queueNextBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const targetTrack = activePlaylistDetail?.tracksList?.find(
        (t) => t.id === li.dataset.trackId,
      );
      if (targetTrack) handlePlayNextTrack(targetTrack);
    });

    menuBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      if (!activePlaylistDetail || activePlaylistDetail.kind !== "custom" || activePlaylistDetail.readOnly) {
        return;
      }
      if (activeContextMenuAnchor === menuBtn && !playlistContextMenu.hidden) {
        closePlaylistContextMenu();
        return;
      }
      const targetTrack = activePlaylistDetail.tracksList?.find(
        (t) => t.id === li.dataset.trackId,
      );
      if (!targetTrack) return;
      openPlaylistTrackActionMenu({ track: targetTrack, anchorEl: menuBtn });
    });

    playBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      selectedDetailTrackId = li.dataset.trackId;
      syncPlaylistDetailSelectionClasses();
      updatePlaylistDetailVinylArtwork();
      playPlaylistTrack(li.dataset.trackId);
    });

    li.addEventListener("click", () => {
      selectedDetailTrackId = li.dataset.trackId;
      syncPlaylistDetailSelectionClasses();
      updatePlaylistDetailVinylArtwork();
    });

    li.addEventListener("dblclick", () => {
      selectedDetailTrackId = li.dataset.trackId;
      syncPlaylistDetailSelectionClasses();
      updatePlaylistDetailVinylArtwork();
      playPlaylistTrack(li.dataset.trackId);
    });

    li.addEventListener("keydown", (e) => {
      if (e.target !== li) return;
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        playPlaylistTrack(li.dataset.trackId);
      }
    });

    li.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      e.stopPropagation();
      const targetTrack = activePlaylistDetail?.tracksList?.find(
        (t) => t.id === li.dataset.trackId,
      );
      if (!targetTrack) return;
      openPlaylistTrackContextMenu(targetTrack, e.clientX, e.clientY);
    });

    return li;
  }

  function syncPlaylistDetailTrackRow(row, track, index, playCountMap) {
    const {
      indexEl,
      artEl,
      titleEl,
      unavailableBadge,
      artistEl,
      albumEl,
      playsEl,
      durEl,
      favBtn,
      queueNextBtn,
      playBtn,
      menuBtn,
    } = row._refs;

    const isCustomPlaylist =
      activePlaylistDetail?.kind === "custom" && !activePlaylistDetail?.readOnly;
    row.classList.toggle("playlist-track-row--custom", isCustomPlaylist);
    row.dataset.filePath = track.filePath;
    const isUnavailable = track.available === false;
    row.classList.toggle("is-unavailable", isUnavailable);

    const indexText = String(index + 1);
    if (indexEl.textContent !== indexText) indexEl.textContent = indexText;
    if (titleEl.textContent !== track.title) {
      titleEl.textContent = track.title;
      titleEl.title = track.title;
    }
    unavailableBadge.hidden = !isUnavailable;

    const artistText = track.artist || "Unknown Artist";
    if (artistEl.textContent !== artistText) {
      artistEl.textContent = artistText;
      artistEl.title = artistText;
    }

    const albumText = track.album || "";
    if (albumEl.textContent !== albumText) {
      albumEl.textContent = albumText;
      albumEl.title = albumText;
    }

    const playCount = playCountMap?.get(track.id);
    const playsText =
      playCount != null ? `${playCount} ${playCount === 1 ? "play" : "plays"}` : "";
    if (playsEl.textContent !== playsText) playsEl.textContent = playsText;

    const durText = track.durationMs != null ? formatTime(track.durationMs) : "--:--";
    if (durEl.textContent !== durText) durEl.textContent = durText;

    playBtn.disabled = isUnavailable;
    playBtn.title = isUnavailable ? "Track file unavailable" : `Play ${track.title}`;
    playBtn.setAttribute("aria-label", playBtn.title);

    if (favBtn) {
      favBtn.dataset.trackId = track.id;
      const isFav = favoriteTrackIds.has(track.id);
      favBtn.classList.toggle("is-favourite", isFav);
      favBtn.setAttribute("aria-pressed", String(isFav));
      favBtn.title = isFav ? "Remove from Favorites" : "Add to Favorites";
    }
    if (queueNextBtn) {
      queueNextBtn.disabled = isUnavailable;
      queueNextBtn.title = isUnavailable ? "Track file unavailable" : `Play ${track.title} next`;
      queueNextBtn.setAttribute("aria-label", queueNextBtn.title);
    }

    if (menuBtn) {
      menuBtn.hidden = !isCustomPlaylist;
      menuBtn.title = `Actions for ${track.title}`;
      menuBtn.setAttribute("aria-label", `Actions for ${track.title}`);
    }

    setArtImage(artEl, track.artworkHash);
  }

  function renderPlaylistDetailTracks() {
    const detail = activePlaylistDetail;
    if (!detail || !playlistDetailTrackList || !playlistDetailTracksShell) return;

    if (playlistDetailLoading) playlistDetailLoading.hidden = true;

    if (detail.tracksList.length === 0) {
      playlistDetailTracksShell.hidden = true;
      playlistDetailTrackList.innerHTML = "";
      if (playlistDetailEmpty) {
        if (playlistDetailEmptyTitle) {
          playlistDetailEmptyTitle.textContent =
            detail.kind === "smart" ? "No listening history yet" : "No tracks in this playlist";
        }
        if (playlistDetailEmptyCopy) {
          playlistDetailEmptyCopy.textContent = detail.emptyMessage;
        }
        playlistDetailEmpty.hidden = false;
      }
      return;
    }

    if (playlistDetailEmpty) playlistDetailEmpty.hidden = true;
    playlistDetailTracksShell.hidden = false;

    const existingRows = new Map();
    for (const child of Array.from(playlistDetailTrackList.children)) {
      if (child.dataset?.trackId) {
        existingRows.set(child.dataset.trackId, child);
      }
    }

    const activeTrackIds = new Set(detail.tracksList.map((t) => t.id));
    for (const [id, row] of existingRows.entries()) {
      if (!activeTrackIds.has(id)) {
        row.remove();
        existingRows.delete(id);
      }
    }

    detail.tracksList.forEach((track, idx) => {
      let row = existingRows.get(track.id);
      if (!row) {
        row = buildPlaylistDetailTrackRow(track);
      }
      syncPlaylistDetailTrackRow(row, track, idx, detail.playCountMap);
      row.classList.toggle("is-selected", track.id === selectedDetailTrackId);
      const currentAtIdx = playlistDetailTrackList.children[idx];
      if (currentAtIdx !== row) {
        playlistDetailTrackList.insertBefore(row, currentAtIdx ?? null);
      }
    });
  }

  function renderPlaylistDetailView(detail) {
    activePlaylistDetail = detail;
    renderPlaylistDetailHeader();
    renderPlaylistDetailArtwork(detail);
    renderPlaylistDetailTracks();
    syncPlayingIndicators();
  }

  async function removeTrackFromCurrentPlaylist(track) {
    if (
      !track?.id ||
      !activePlaylistDetail ||
      activePlaylistDetail.kind !== "custom" ||
      activePlaylistDetail.readOnly
    ) {
      return;
    }

    const playlistId = activePlaylistDetail.id;
    const playlistTitle = activePlaylistDetail.title;

    try {
      closePlaylistContextMenu();
      showPlaylistDetailFeedback(null);
      await playlistRemoveTrack(playlistId, track.id);
      if (selectedDetailTrackId === track.id) {
        selectedDetailTrackId = null;
      }

      // Refresh playlist state across Overview, Home, and the active Detail page without interrupting playback.
      await refreshPlaylists({ showLoading: false });
      const msg = `Removed "${track.title}" from "${playlistTitle}".`;
      pushNotification(msg);
      if (
        activePlaylistDetail?.kind === "custom" &&
        activePlaylistDetail.id === playlistId &&
        !views.playlistDetail.hidden
      ) {
        showPlaylistDetailFeedback(msg, false, 4500);
      }
    } catch (err) {
      showPlaylistDetailFeedback(`Failed to remove track: ${formatError(err)}`);
    }
  }

  function openPlaylistTrackActionMenu({ track, anchorEl }) {
    if (
      !playlistContextMenu ||
      !track ||
      !activePlaylistDetail ||
      activePlaylistDetail.kind !== "custom" ||
      activePlaylistDetail.readOnly
    ) {
      return;
    }
    closePlaylistContextMenu();

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "playlist-context-item playlist-context-item--danger";
    btn.setAttribute("role", "menuitem");
    btn.textContent = "Remove from Playlist";
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      closePlaylistContextMenu();
      removeTrackFromCurrentPlaylist(track);
    });
    playlistContextMenu.appendChild(btn);

    if (anchorEl) {
      anchorEl.setAttribute("aria-expanded", "true");
      activeContextMenuAnchor = anchorEl;
    }

    playlistContextMenu.hidden = false;
    const menuRect = playlistContextMenu.getBoundingClientRect();
    const anchorRect = anchorEl.getBoundingClientRect();
    const x = anchorRect.right - menuRect.width;
    const y = anchorRect.bottom + 6;
    const maxLeft = Math.max(8, window.innerWidth - menuRect.width - 10);
    const maxTop = Math.max(8, window.innerHeight - menuRect.height - 10);
    playlistContextMenu.style.left = `${Math.max(8, Math.min(x, maxLeft))}px`;
    playlistContextMenu.style.top = `${Math.max(8, Math.min(y, maxTop))}px`;
  }

  function openPlaylistTrackContextMenu(track, clientX, clientY) {
    if (!playlistContextMenu) return;
    closePlaylistContextMenu();

    const addItem = (label, onSelect, { disabled = false, danger = false } = {}) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = danger
        ? "playlist-context-item playlist-context-item--danger"
        : "playlist-context-item";
      btn.setAttribute("role", "menuitem");
      btn.textContent = label;
      btn.disabled = disabled;
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        closePlaylistContextMenu();
        onSelect();
      });
      playlistContextMenu.appendChild(btn);
    };

    addItem("Play Track", () => playPlaylistTrack(track.id), {
      disabled: track.available === false,
    });
    addItem("Play Next in Queue", () => handlePlayNextTrack(track), {
      disabled: track.available === false,
    });
    addItem(
      favoriteTrackIds.has(track.id) ? "Remove from Favorites" : "Add to Favorites",
      () => handleToggleFavorite(track.id),
    );
    addItem("Open in Library", () => {
      libraryFilterInput.value = track.title;
      renderTracks();
      navigateTo("library");
    });

    if (activePlaylistDetail?.kind === "custom" && !activePlaylistDetail?.readOnly) {
      const divider = document.createElement("div");
      divider.className = "playlist-context-divider";
      divider.setAttribute("role", "separator");
      playlistContextMenu.appendChild(divider);
      addItem("Remove from Playlist", () => removeTrackFromCurrentPlaylist(track), {
        danger: true,
      });
    }

    playlistContextMenu.hidden = false;
    const menuRect = playlistContextMenu.getBoundingClientRect();
    const maxLeft = Math.max(8, window.innerWidth - menuRect.width - 10);
    const maxTop = Math.max(8, window.innerHeight - menuRect.height - 10);
    playlistContextMenu.style.left = `${Math.max(8, Math.min(clientX, maxLeft))}px`;
    playlistContextMenu.style.top = `${Math.max(8, Math.min(clientY, maxTop))}px`;
  }

  async function playPlaylistSequential() {
    const playableIds = getPlayableDetailTrackIds();
    if (playableIds.length === 0) {
      showPlaylistDetailFeedback("No playable tracks available in this playlist.");
      return;
    }

    await runPlaybackAction(async () => {
      showPlaylistDetailFeedback(null);
      activePlaybackOrigin = {
        section: activePlaylistDetail?.kind === "smart" ? "smart-playlist" : "playlist",
        playlistId: activePlaylistDetail?.id ?? null,
        trackId: playableIds[0],
      };
      let snap = await libraryPlayTrack(playableIds[0], playableIds);
      if (snap.shuffle) {
        snap = await playbackToggleShuffle();
      }
      const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
        libraryGetRecentlyPlayed(12),
        libraryGetPopularTracks(15),
        playlistGetMostPlayed(50).catch(() => null),
      ]);
      recentTracks = loadedRecent;
      popularTracks = loadedPopular;
      if (loadedSmart) {
        mostPlayedPlaylist = loadedSmart;
        renderSmartPlaylistsGrid();
        renderHomePlaylistSections();
        if (
          activePlaylistDetail?.kind === "smart" &&
          !views.playlistDetail.hidden
        ) {
          const smartTracks = loadedSmart.tracks.map((entry) => entry.track);
          const playCountMap = new Map(
            loadedSmart.tracks.map((entry) => [entry.track.id, entry.playCount]),
          );
          renderPlaylistDetailView({
            ...activePlaylistDetail,
            title: loadedSmart.name,
            description: loadedSmart.description,
            totalDurationMs: smartTracks.reduce((sum, t) => sum + (t.durationMs ?? 0), 0),
            artworkHashes: collectDistinctArtworkHashes(smartTracks, 4),
            artworkPath: loadedSmart.artworkPath ?? null,
            tracksList: smartTracks,
            playCountMap,
          });
        }
      }
      renderHomeDashboard();
      return snap;
    });
  }

  async function playPlaylistShuffled() {
    const playableIds = getPlayableDetailTrackIds();
    if (playableIds.length === 0) {
      showPlaylistDetailFeedback("No playable tracks available in this playlist.");
      return;
    }

    const randomIndex = Math.floor(Math.random() * playableIds.length);
    const randomTrackId = playableIds[randomIndex];

    await runPlaybackAction(async () => {
      showPlaylistDetailFeedback(null);
      activePlaybackOrigin = {
        section: activePlaylistDetail?.kind === "smart" ? "smart-playlist" : "playlist",
        playlistId: activePlaylistDetail?.id ?? null,
        trackId: randomTrackId,
      };
      let snap = await libraryPlayTrack(randomTrackId, playableIds);
      if (!snap.shuffle) {
        snap = await playbackToggleShuffle();
      }
      const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
        libraryGetRecentlyPlayed(12),
        libraryGetPopularTracks(15),
        playlistGetMostPlayed(50).catch(() => null),
      ]);
      recentTracks = loadedRecent;
      popularTracks = loadedPopular;
      if (loadedSmart) {
        mostPlayedPlaylist = loadedSmart;
        renderSmartPlaylistsGrid();
        renderHomePlaylistSections();
        if (
          activePlaylistDetail?.kind === "smart" &&
          !views.playlistDetail.hidden
        ) {
          const smartTracks = loadedSmart.tracks.map((entry) => entry.track);
          const playCountMap = new Map(
            loadedSmart.tracks.map((entry) => [entry.track.id, entry.playCount]),
          );
          renderPlaylistDetailView({
            ...activePlaylistDetail,
            title: loadedSmart.name,
            description: loadedSmart.description,
            totalDurationMs: smartTracks.reduce((sum, t) => sum + (t.durationMs ?? 0), 0),
            artworkHashes: collectDistinctArtworkHashes(smartTracks, 4),
            artworkPath: loadedSmart.artworkPath ?? null,
            tracksList: smartTracks,
            playCountMap,
          });
        }
      }
      renderHomeDashboard();
      return snap;
    });
  }

  async function playPlaylistTrack(trackId) {
    if (!trackId) return;
    const playableIds = getPlayableDetailTrackIds();
    const target = activePlaylistDetail?.tracksList?.find((t) => t.id === trackId);
    if (target && target.available === false) {
      showPlaylistDetailFeedback(`"${target.title}" is unavailable on disk.`);
      return;
    }
    const contextIds = playableIds.length > 0 ? playableIds : [trackId];
    await playTrackById(trackId, contextIds, {
      section: activePlaylistDetail?.kind === "smart" ? "smart-playlist" : "playlist",
      playlistId: activePlaylistDetail?.id ?? null,
      trackId,
    });
  }

  async function openCustomPlaylistDetails(
    playlist,
    switchView = true,
    returnView = playlistDetailReturnView,
  ) {
    const seq = ++playlistDetailLoadSeq;
    try {
      showPlaylistsFeedback(null);
      showPlaylistDetailFeedback(null);
      const isSwitchingToNew =
        !activePlaylistDetail ||
        activePlaylistDetail.kind !== "custom" ||
        activePlaylistDetail.id !== playlist.id;

      if (switchView) {
        playlistDetailReturnView = returnView;
        if (btnPlaylistDetailBack) {
          btnPlaylistDetailBack.textContent =
            playlistDetailReturnView === "home" ? "← Back to Home" : "← Back to Playlists";
        }
        if (isSwitchingToNew) {
          selectedDetailTrackId = null;
          lastDetailVinylKey = "";
          activePlaylistDetail = {
            kind: "custom",
            id: playlist.id,
            title: playlist.name,
            typeLabel: "CUSTOM PLAYLIST",
            readOnly: false,
            description: "",
            totalDurationMs: playlist.totalDurationMs ?? 0,
            artworkHashes: playlist.artworkHashes ?? [],
            artworkPath: playlist.artworkPath ?? null,
            emptyMessage: "This playlist does not contain any tracks yet.",
            tracksList: [],
            playCountMap: null,
          };
          renderPlaylistDetailHeader();
          renderPlaylistDetailArtwork(activePlaylistDetail);
          if (playlistDetailTracksShell) playlistDetailTracksShell.hidden = true;
          if (playlistDetailEmpty) playlistDetailEmpty.hidden = true;
          if (playlistDetailLoading) playlistDetailLoading.hidden = false;
        }
        navigateTo("playlistDetail");
      }

      const entries = await playlistGetTracks(playlist.id);
      if (seq !== playlistDetailLoadSeq) return;

      const tracksList = entries.map((entry) => entry.track);
      const totalDurationMs = tracksList.reduce(
        (sum, track) => sum + (track.durationMs ?? 0),
        0,
      );
      const artworkHashes =
        playlist.artworkHashes?.length > 0
          ? playlist.artworkHashes
          : collectDistinctArtworkHashes(tracksList, 4);

      renderPlaylistDetailView({
        kind: "custom",
        id: playlist.id,
        title: playlist.name,
        typeLabel: "CUSTOM PLAYLIST",
        readOnly: false,
        description: "",
        totalDurationMs,
        artworkHashes,
        artworkPath: playlist.artworkPath ?? null,
        emptyMessage: "This playlist does not contain any tracks yet.",
        tracksList,
        playCountMap: null,
      });
    } catch (err) {
      if (seq !== playlistDetailLoadSeq) return;
      if (playlistDetailLoading) playlistDetailLoading.hidden = true;
      if (!views.playlistDetail.hidden) {
        showPlaylistDetailFeedback(`Failed to load playlist: ${formatError(err)}`, true);
      } else {
        showPlaylistsFeedback(formatError(err));
      }
    }
  }

  async function playCustomPlaylist(playlist) {
    try {
      showPlaylistsFeedback(null);
      const entries = await playlistGetTracks(playlist.id);
      const playableIds = entries
        .map((entry) => entry.track)
        .filter((track) => track.available !== false)
        .map((track) => track.id);
      if (playableIds.length === 0) {
        showPlaylistsFeedback(`"${playlist.name}" has no playable tracks yet.`);
        return;
      }
      await runPlaybackAction(async () => {
        activePlaybackOrigin = {
          section: "playlist",
          playlistId: playlist.id,
          trackId: playableIds[0],
        };
        let snap = await libraryPlayTrack(playableIds[0], playableIds);
        if (snap.shuffle) {
          snap = await playbackToggleShuffle();
        }
        const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
          libraryGetRecentlyPlayed(12),
          libraryGetPopularTracks(15),
          playlistGetMostPlayed(50).catch(() => null),
        ]);
        recentTracks = loadedRecent;
        popularTracks = loadedPopular;
        if (loadedSmart) {
          mostPlayedPlaylist = loadedSmart;
          renderSmartPlaylistsGrid();
        }
        renderHomeDashboard();
        return snap;
      });
    } catch (err) {
      showPlaylistsFeedback(formatError(err));
    }
  }

  async function openMostPlayedDetails(
    switchView = true,
    returnView = playlistDetailReturnView,
  ) {
    const seq = ++playlistDetailLoadSeq;
    try {
      showPlaylistsFeedback(null);
      showPlaylistDetailFeedback(null);

      if (switchView) {
        if (!activePlaylistDetail || activePlaylistDetail.kind !== "smart") {
          selectedDetailTrackId = null;
          lastDetailVinylKey = "";
        }
        playlistDetailReturnView = returnView;
        if (btnPlaylistDetailBack) {
          btnPlaylistDetailBack.textContent =
            playlistDetailReturnView === "home" ? "← Back to Home" : "← Back to Playlists";
        }
        const cached = mostPlayedPlaylist;
        const cachedTracks = cached?.tracks?.map((e) => e.track) ?? [];
        const cachedCounts = cached?.tracks
          ? new Map(cached.tracks.map((e) => [e.track.id, e.playCount]))
          : new Map();
        activePlaylistDetail = {
          kind: "smart",
          id: "most-played",
          title: cached?.name ?? "Most Played",
          typeLabel: "SMART PLAYLIST",
          readOnly: true,
          description:
            cached?.description ?? "Dynamic collection generated from your local plays.",
          totalDurationMs: cachedTracks.reduce((sum, t) => sum + (t.durationMs ?? 0), 0),
          artworkHashes: collectDistinctArtworkHashes(cachedTracks, 4),
          artworkPath: cached?.artworkPath ?? null,
          emptyMessage: "Play tracks in your library to populate Most Played.",
          tracksList: cachedTracks,
          playCountMap: cachedCounts,
        };
        if (cached) {
          renderPlaylistDetailView(activePlaylistDetail);
        } else {
          renderPlaylistDetailHeader();
          renderPlaylistDetailArtwork(activePlaylistDetail);
          if (playlistDetailTracksShell) playlistDetailTracksShell.hidden = true;
          if (playlistDetailEmpty) playlistDetailEmpty.hidden = true;
          if (playlistDetailLoading) playlistDetailLoading.hidden = false;
        }
        navigateTo("playlistDetail");
      }

      const summary = await playlistGetMostPlayed(50);
      if (seq !== playlistDetailLoadSeq) return;
      mostPlayedPlaylist = summary;
      renderSmartPlaylistsGrid();

      const tracksList = summary.tracks.map((entry) => entry.track);
      const playCountMap = new Map(
        summary.tracks.map((entry) => [entry.track.id, entry.playCount]),
      );
      const totalDurationMs = tracksList.reduce(
        (sum, track) => sum + (track.durationMs ?? 0),
        0,
      );

      renderPlaylistDetailView({
        kind: "smart",
        id: summary.id,
        title: summary.name,
        typeLabel: "SMART PLAYLIST",
        readOnly: true,
        description: summary.description,
        totalDurationMs,
        artworkHashes: collectDistinctArtworkHashes(tracksList, 4),
        artworkPath: summary.artworkPath ?? null,
        emptyMessage: "Play tracks in your library to populate Most Played.",
        tracksList,
        playCountMap,
      });
    } catch (err) {
      if (seq !== playlistDetailLoadSeq) return;
      if (playlistDetailLoading) playlistDetailLoading.hidden = true;
      if (!views.playlistDetail.hidden) {
        showPlaylistDetailFeedback(`Failed to load Most Played: ${formatError(err)}`, true);
      } else {
        showPlaylistsFeedback(formatError(err));
      }
    }
  }

  async function playMostPlayedPlaylist() {
    try {
      showPlaylistsFeedback(null);
      const summary = mostPlayedPlaylist ?? (await playlistGetMostPlayed(50));
      mostPlayedPlaylist = summary;
      const playableIds = (summary.tracks ?? [])
        .map((entry) => entry.track)
        .filter((track) => track.available !== false)
        .map((track) => track.id);
      if (playableIds.length === 0) {
        showPlaylistsFeedback("Play tracks in your library to populate Most Played.");
        return;
      }
      await runPlaybackAction(async () => {
        activePlaybackOrigin = {
          section: "playlist",
          playlistId: playlist.id,
          trackId: playableIds[0],
        };
        let snap = await libraryPlayTrack(playableIds[0], playableIds);
        if (snap.shuffle) {
          snap = await playbackToggleShuffle();
        }
        const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
          libraryGetRecentlyPlayed(12),
          libraryGetPopularTracks(15),
          playlistGetMostPlayed(50).catch(() => null),
        ]);
        recentTracks = loadedRecent;
        popularTracks = loadedPopular;
        if (loadedSmart) {
          mostPlayedPlaylist = loadedSmart;
          renderSmartPlaylistsGrid();
        }
        renderHomeDashboard();
        return snap;
      });
    } catch (err) {
      showPlaylistsFeedback(formatError(err));
    }
  }

  function buildCustomPlaylistCard(playlist) {
    const card = document.createElement("article");
    card.className = "playlist-card";
    card.dataset.playlistId = playlist.id;
    card.tabIndex = 0;
    card.draggable = true;

    const art = document.createElement("div");
    art.className = "playlist-card-art";
    const fallback = createPlaylistFallbackIcon();
    const scrim = document.createElement("div");
    scrim.className = "playlist-card-scrim";

    const dragHint = document.createElement("span");
    dragHint.className = "playlist-card-drag-hint";
    dragHint.setAttribute("aria-hidden", "true");
    dragHint.textContent = "⋮⋮";

    const menuBtn = document.createElement("button");
    menuBtn.type = "button";
    menuBtn.className = "playlist-card-menu-btn";
    menuBtn.title = "Playlist actions";
    menuBtn.setAttribute("aria-label", `Actions for ${playlist.name}`);
    menuBtn.setAttribute("aria-haspopup", "menu");
    menuBtn.setAttribute("aria-expanded", "false");
    menuBtn.draggable = false;
    menuBtn.innerHTML = createThreeDotIcon();

    const playBtn = document.createElement("button");
    playBtn.type = "button";
    playBtn.className = "playlist-card-play";
    playBtn.draggable = false;
    playBtn.textContent = "▶";

    art.append(fallback, scrim, dragHint, menuBtn, playBtn);

    const body = document.createElement("div");
    body.className = "playlist-card-body";
    const titleEl = document.createElement("div");
    titleEl.className = "playlist-card-title";
    const metaEl = document.createElement("div");
    metaEl.className = "playlist-card-meta";
    body.append(titleEl, metaEl);

    card.append(art, body);

    card._refs = { art, fallback, menuBtn, playBtn, titleEl, metaEl };

    menuBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (!latest) return;
      if (activeContextMenuAnchor === menuBtn && !playlistContextMenu.hidden) {
        closePlaylistContextMenu();
        return;
      }
      openPlaylistContextMenu({ type: "custom", playlist: latest, anchorEl: menuBtn });
    });

    playBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (latest) playCustomPlaylist(latest);
    });

    card.addEventListener("click", () => {
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (latest) openCustomPlaylistDetails(latest);
    });

    card.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      e.stopPropagation();
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (!latest) return;
      openPlaylistContextMenu({
        type: "custom",
        playlist: latest,
        clientX: e.clientX,
        clientY: e.clientY,
      });
    });

    card.addEventListener("keydown", (e) => {
      if (e.target !== card) return;
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
        if (latest) openCustomPlaylistDetails(latest);
      }
    });

    card.addEventListener("dragstart", (e) => {
      if (e.target.closest("button")) {
        e.preventDefault();
        return;
      }
      closePlaylistContextMenu();
      draggedPlaylistId = card.dataset.playlistId;
      if (e.dataTransfer) {
        e.dataTransfer.effectAllowed = "move";
        e.dataTransfer.setData("text/plain", draggedPlaylistId);
      }
      requestAnimationFrame(() => {
        if (draggedPlaylistId === card.dataset.playlistId) {
          card.classList.add("is-dragging");
        }
      });
    });

    card.addEventListener("dragend", () => {
      draggedPlaylistId = null;
      card.classList.remove("is-dragging");
      clearPlaylistDropIndicators();
    });

    return card;
  }

  function syncCustomPlaylistCard(card, playlist) {
    const { art, fallback, menuBtn, playBtn, titleEl, metaEl } = card._refs;
    if (titleEl.textContent !== playlist.name) {
      titleEl.textContent = playlist.name;
      titleEl.title = playlist.name;
      menuBtn.setAttribute("aria-label", `Actions for ${playlist.name}`);
      playBtn.title = `Play ${playlist.name}`;
      playBtn.setAttribute("aria-label", `Play ${playlist.name}`);
    }
    const nextMeta = formatPlaylistMeta(playlist);
    if (metaEl.textContent !== nextMeta) {
      metaEl.textContent = nextMeta;
    }
    playBtn.disabled = (playlist.trackCount ?? 0) === 0;
    mountArtworkCollage(art, getCustomPlaylistCoverHashes(playlist), "landscape-collage", fallback);
  }

  function renderCustomPlaylistsGrid() {
    if (!playlistsCustomGrid || !playlistsEmpty) return;

    const customCount = customPlaylists.length;
    if (playlistsMyCountEl) {
      playlistsMyCountEl.textContent = `${customCount} ${customCount === 1 ? "playlist" : "playlists"}`;
    }
    if (playlistsCountEl) {
      playlistsCountEl.textContent = `${customCount} custom · 1 smart`;
    }

    if (!playlistsLoaded && isPlaylistsLoading) {
      if (playlistsLoading) playlistsLoading.hidden = false;
      if (playlistsMySection) playlistsMySection.hidden = true;
      if (playlistsSmartSection) playlistsSmartSection.hidden = true;
      return;
    }

    if (playlistsLoading) playlistsLoading.hidden = true;
    if (playlistsMySection) playlistsMySection.hidden = false;
    if (playlistsSmartSection) playlistsSmartSection.hidden = false;

    if (customCount === 0) {
      playlistsEmpty.hidden = false;
      playlistsCustomGrid.hidden = true;
      playlistsCustomGrid.innerHTML = "";
      return;
    }

    playlistsEmpty.hidden = true;
    playlistsCustomGrid.hidden = false;

    const existingCards = new Map();
    for (const child of Array.from(playlistsCustomGrid.children)) {
      if (child.dataset?.playlistId) {
        existingCards.set(child.dataset.playlistId, child);
      }
    }

    const activeIds = new Set(customPlaylists.map((p) => p.id));
    for (const [id, el] of existingCards.entries()) {
      if (!activeIds.has(id)) {
        el.remove();
        existingCards.delete(id);
      }
    }

    customPlaylists.forEach((playlist, idx) => {
      let card = existingCards.get(playlist.id);
      if (!card) {
        card = buildCustomPlaylistCard(playlist);
      }
      syncCustomPlaylistCard(card, playlist);

      const currentAtIdx = playlistsCustomGrid.children[idx];
      if (currentAtIdx !== card) {
        playlistsCustomGrid.insertBefore(card, currentAtIdx ?? null);
      }
    });
  }

  function buildSmartPlaylistCard() {
    const card = document.createElement("article");
    card.className = "playlist-card playlist-card--smart";
    card.dataset.smartId = "most-played";
    card.tabIndex = 0;

    const art = document.createElement("div");
    art.className = "playlist-card-art";
    const fallback = createPlaylistFallbackIcon();
    const scrim = document.createElement("div");
    scrim.className = "playlist-card-scrim";

    const badge = document.createElement("span");
    badge.className = "playlist-card-badge";
    badge.textContent = "Smart";

    const menuBtn = document.createElement("button");
    menuBtn.type = "button";
    menuBtn.className = "playlist-card-menu-btn";
    menuBtn.title = "Smart playlist actions";
    menuBtn.setAttribute("aria-label", "Actions for Most Played");
    menuBtn.setAttribute("aria-haspopup", "menu");
    menuBtn.setAttribute("aria-expanded", "false");
    menuBtn.innerHTML = createThreeDotIcon();

    const playBtn = document.createElement("button");
    playBtn.type = "button";
    playBtn.className = "playlist-card-play";
    playBtn.title = "Play Most Played";
    playBtn.setAttribute("aria-label", "Play Most Played");
    playBtn.textContent = "▶";

    art.append(fallback, scrim, badge, menuBtn, playBtn);

    const body = document.createElement("div");
    body.className = "playlist-card-body";
    const titleEl = document.createElement("div");
    titleEl.className = "playlist-card-title";
    const metaEl = document.createElement("div");
    metaEl.className = "playlist-card-meta";
    body.append(titleEl, metaEl);

    card.append(art, body);
    card._refs = { art, fallback, menuBtn, playBtn, titleEl, metaEl };

    menuBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      if (activeContextMenuAnchor === menuBtn && !playlistContextMenu.hidden) {
        closePlaylistContextMenu();
        return;
      }
      openPlaylistContextMenu({ type: "smart", playlist: mostPlayedPlaylist, anchorEl: menuBtn });
    });

    playBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      playMostPlayedPlaylist();
    });

    card.addEventListener("click", () => {
      openMostPlayedDetails();
    });

    card.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      e.stopPropagation();
      openPlaylistContextMenu({
        type: "smart",
        playlist: mostPlayedPlaylist,
        clientX: e.clientX,
        clientY: e.clientY,
      });
    });

    card.addEventListener("keydown", (e) => {
      if (e.target !== card) return;
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openMostPlayedDetails();
      }
    });

    return card;
  }

  function renderSmartPlaylistsGrid() {
    if (!playlistsSmartGrid) return;
    const summary = mostPlayedPlaylist ?? {
      id: "most-played",
      name: "Most Played",
      description: "Your most-played tracks from local listening history.",
      tracks: [],
    };
    const smartTracks = Array.isArray(summary.tracks) ? summary.tracks : [];
    let card = playlistsSmartGrid.querySelector('.playlist-card[data-smart-id="most-played"]');
    if (!card) {
      playlistsSmartGrid.innerHTML = "";
      card = buildSmartPlaylistCard();
      playlistsSmartGrid.appendChild(card);
    }

    const { art, fallback, playBtn, titleEl, metaEl } = card._refs;
    if (titleEl.textContent !== summary.name) {
      titleEl.textContent = summary.name;
      titleEl.title = summary.name;
    }
    const metaText = `${formatTrackCountLabel(smartTracks.length)} · Dynamic history`;
    if (metaEl.textContent !== metaText) {
      metaEl.textContent = metaText;
    }
    playBtn.disabled = smartTracks.length === 0;
    const hashes = collectDistinctArtworkHashes(
      smartTracks.map((entry) => entry.track),
      4,
    );
    mountPreferredArtworkOrCollage(
      art,
      summary.artworkPath ?? null,
      hashes,
      "landscape-collage",
      fallback,
    );
  }

  function renderPlaylistsOverview() {
    renderCustomPlaylistsGrid();
    renderSmartPlaylistsGrid();
  }

  // --- Home Dashboard Playlist Integration (Milestone 4, Phase 4.4) ---
  function renderHomeStateCard(container, { title, copy, actionLabel = null, onAction = null }) {
    if (!container) return;
    container.innerHTML = "";
    const left = document.createElement("div");
    left.className = "home-playlist-state-left";

    const icon = document.createElement("div");
    icon.className = "landscape-empty-icon";
    icon.setAttribute("aria-hidden", "true");
    icon.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm12-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

    const textWrap = document.createElement("div");
    const titleEl = document.createElement("div");
    titleEl.className = "home-playlist-state-title";
    titleEl.textContent = title;
    const copyEl = document.createElement("div");
    copyEl.className = "home-playlist-state-copy";
    copyEl.textContent = copy;
    textWrap.append(titleEl, copyEl);

    left.append(icon, textWrap);
    container.appendChild(left);

    if (actionLabel && typeof onAction === "function") {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn--compact";
      btn.textContent = actionLabel;
      btn.addEventListener("click", onAction);
      container.appendChild(btn);
    }
    container.hidden = false;
  }

  function createHomeGridFallback() {
    const wrap = document.createElement("div");
    wrap.className = "home-grid-card-fallback";
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm12-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
    return wrap;
  }

  function buildHomeCustomPlaylistCard(playlist) {
    const card = document.createElement("article");
    card.className = "home-grid-card home-grid-card--playlist";
    card.dataset.playlistId = playlist.id;
    card.tabIndex = 0;

    const art = document.createElement("div");
    art.className = "home-grid-card-art";
    const fallback = createHomeGridFallback();
    art.appendChild(fallback);

    const body = document.createElement("div");
    body.className = "home-grid-card-body";
    const titleEl = document.createElement("div");
    titleEl.className = "home-grid-card-title";
    const subEl = document.createElement("div");
    subEl.className = "home-grid-card-sub";
    body.append(titleEl, subEl);

    const playBtn = document.createElement("button");
    playBtn.type = "button";
    playBtn.className = "home-grid-card-play";
    playBtn.textContent = "▶";

    card.append(art, body, playBtn);
    card._refs = { art, fallback, titleEl, subEl, playBtn };

    playBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (latest) playCustomPlaylist(latest);
    });

    card.addEventListener("click", () => {
      const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
      if (latest) openCustomPlaylistDetails(latest, true, "home");
    });

    card.addEventListener("keydown", (e) => {
      if (e.target !== card) return;
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        const latest = customPlaylists.find((p) => p.id === card.dataset.playlistId);
        if (latest) openCustomPlaylistDetails(latest, true, "home");
      }
    });

    return card;
  }

  function syncHomeCustomPlaylistCard(card, playlist) {
    const { art, fallback, titleEl, subEl, playBtn } = card._refs;
    if (titleEl.textContent !== playlist.name) {
      titleEl.textContent = playlist.name;
      titleEl.title = playlist.name;
      playBtn.title = `Play ${playlist.name}`;
      playBtn.setAttribute("aria-label", `Play ${playlist.name}`);
    }
    const countText = formatTrackCountLabel(playlist.trackCount ?? 0);
    if (subEl.textContent !== countText) {
      subEl.textContent = countText;
    }
    playBtn.disabled = (playlist.trackCount ?? 0) === 0;
    mountArtworkCollage(art, getCustomPlaylistCoverHashes(playlist), "landscape-collage", fallback);
  }

  function renderHomeMyPlaylistsSection() {
    if (!homeMyPlaylistsGrid || !homeMyPlaylistsState) return;

    if (!playlistsLoaded && isPlaylistsLoading) {
      homeMyPlaylistsGrid.hidden = true;
      renderHomeStateCard(homeMyPlaylistsState, {
        title: "Loading Playlists...",
        copy: "Fetching your custom collections from the local database.",
      });
      return;
    }

    if (playlistsLoadError) {
      homeMyPlaylistsGrid.hidden = true;
      renderHomeStateCard(homeMyPlaylistsState, {
        title: "Could not load My Playlists",
        copy: playlistsLoadError,
        actionLabel: "Retry",
        onAction: () => refreshPlaylists({ showLoading: true }),
      });
      return;
    }

    if (customPlaylists.length === 0) {
      homeMyPlaylistsGrid.hidden = true;
      homeMyPlaylistsGrid.innerHTML = "";
      renderHomeStateCard(homeMyPlaylistsState, {
        title: "No Custom Playlists Yet",
        copy: "Create playlists in the Playlists view to curate your favorite local tracks.",
        actionLabel: "Open Playlists",
        onAction: () => navigateTo("playlists"),
      });
      return;
    }

    homeMyPlaylistsState.hidden = true;
    homeMyPlaylistsGrid.hidden = false;

    const existingCards = new Map();
    for (const child of Array.from(homeMyPlaylistsGrid.children)) {
      if (child.dataset?.playlistId) existingCards.set(child.dataset.playlistId, child);
    }

    const activeIds = new Set(customPlaylists.map((p) => p.id));
    for (const [id, el] of existingCards.entries()) {
      if (!activeIds.has(id)) {
        el.remove();
        existingCards.delete(id);
      }
    }

    customPlaylists.forEach((playlist, idx) => {
      let card = existingCards.get(playlist.id);
      if (!card) {
        card = buildHomeCustomPlaylistCard(playlist);
      }
      syncHomeCustomPlaylistCard(card, playlist);
      const currentAtIdx = homeMyPlaylistsGrid.children[idx];
      if (currentAtIdx !== card) {
        homeMyPlaylistsGrid.insertBefore(card, currentAtIdx ?? null);
      }
    });
  }

  function renderHomePlaylistSections() {
    renderHomeMyPlaylistsSection();
    syncPlayingIndicators();
  }

  async function refreshPlaylists({ showLoading = false } = {}) {
    const seq = ++playlistRefreshSeq;
    isPlaylistsLoading = true;
    playlistsLoadError = null;
    if (showLoading && !playlistsLoaded) {
      renderPlaylistsOverview();
      renderHomePlaylistSections();
    }

    try {
      const [loadedCustom, loadedSmart] = await Promise.all([
        playlistList(),
        playlistGetMostPlayed(50),
      ]);
      if (seq !== playlistRefreshSeq) return;

      customPlaylists = Array.isArray(loadedCustom) ? loadedCustom : [];
      mostPlayedPlaylist = loadedSmart ?? null;
      playlistsLoaded = true;
      isPlaylistsLoading = false;
      playlistsLoadError = null;
      showPlaylistsFeedback(null);
      renderPlaylistsOverview();
      renderHomePlaylistSections();

      if (activeCollection && !views.collection.hidden) {
        if (activeCollection.kind === "playlist") {
          const updatedPlaylist = customPlaylists.find(
            (p) => p.id === activeCollection.playlistId,
          );
          if (!updatedPlaylist) {
            activeCollection = null;
            navigateTo("playlists");
          } else {
            const entries = await playlistGetTracks(updatedPlaylist.id);
            if (seq !== playlistRefreshSeq) return;
            openSmartCollection(
              {
                ...activeCollection,
                title: updatedPlaylist.name,
                description:
                  entries.length > 0
                    ? `${formatPlaylistMeta(updatedPlaylist)} in your custom collection.`
                    : "Custom playlist · No tracks added yet.",
                tracksList: entries.map((entry) => entry.track),
              },
              false,
              collectionReturnView,
            );
          }
        } else if (activeCollection.kind === "smart" && mostPlayedPlaylist) {
          const smartTracks = mostPlayedPlaylist.tracks.map((entry) => entry.track);
          openSmartCollection(
            {
              ...activeCollection,
              title: mostPlayedPlaylist.name,
              description: mostPlayedPlaylist.description,
              tracksList: smartTracks,
              playCountMap: new Map(
                mostPlayedPlaylist.tracks.map((entry) => [entry.track.id, entry.playCount]),
              ),
            },
            false,
            collectionReturnView,
          );
        }
      }

      if (activePlaylistDetail && !views.playlistDetail.hidden) {
        if (activePlaylistDetail.kind === "custom") {
          const updatedPlaylist = customPlaylists.find(
            (p) => p.id === activePlaylistDetail.id,
          );
          if (!updatedPlaylist) {
            activePlaylistDetail = null;
            navigateTo("playlists");
          } else {
            await openCustomPlaylistDetails(updatedPlaylist, false);
          }
        } else if (activePlaylistDetail.kind === "smart") {
          await openMostPlayedDetails(false);
        }
      }
    } catch (err) {
      if (seq !== playlistRefreshSeq) return;
      isPlaylistsLoading = false;
      playlistsLoaded = true;
      playlistsLoadError = formatError(err);
      renderPlaylistsOverview();
      renderHomePlaylistSections();
      showPlaylistsFeedback(`Failed to load playlists: ${playlistsLoadError}`, true);
    }
  }

  async function commitPlaylistReorder(orderedIds) {
    const previousOrder = [...customPlaylists];
    const byId = new Map(previousOrder.map((p) => [p.id, p]));
    const reordered = orderedIds.map((id) => byId.get(id)).filter(Boolean);
    if (reordered.length !== previousOrder.length) return;

    const unchanged = previousOrder.every((p, idx) => p.id === reordered[idx].id);
    if (unchanged) return;

    customPlaylists = reordered;
    renderCustomPlaylistsGrid();

    try {
      showPlaylistsFeedback(null);
      const saved = await playlistReorderPlaylists(orderedIds);
      customPlaylists = Array.isArray(saved) ? saved : reordered;
      renderCustomPlaylistsGrid();
    } catch (err) {
      customPlaylists = previousOrder;
      renderCustomPlaylistsGrid();
      showPlaylistsFeedback(`Failed to save playlist order: ${formatError(err)}`);
    }
  }

  function findDropTargetForPoint(clientX, clientY) {
    if (!playlistsCustomGrid) return null;
    const cards = Array.from(
      playlistsCustomGrid.querySelectorAll(".playlist-card[data-playlist-id]"),
    );
    if (cards.length === 0) return null;

    const directCard = document.elementFromPoint(clientX, clientY)?.closest?.(
      ".playlist-card[data-playlist-id]",
    );
    let targetCard = directCard && playlistsCustomGrid.contains(directCard) ? directCard : null;

    if (!targetCard) {
      let bestDist = Number.POSITIVE_INFINITY;
      for (const card of cards) {
        const rect = card.getBoundingClientRect();
        const cx = rect.left + rect.width / 2;
        const cy = rect.top + rect.height / 2;
        const dist = Math.hypot(clientX - cx, clientY - cy);
        if (dist < bestDist) {
          bestDist = dist;
          targetCard = card;
        }
      }
    }

    if (!targetCard || targetCard.dataset.playlistId === draggedPlaylistId) {
      return null;
    }

    const rect = targetCard.getBoundingClientRect();
    const position = clientX - rect.left >= rect.width / 2 ? "after" : "before";
    return { card: targetCard, playlistId: targetCard.dataset.playlistId, position };
  }

  playlistsCustomGrid?.addEventListener("dragover", (e) => {
    if (!draggedPlaylistId) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";

    const nextTarget = findDropTargetForPoint(e.clientX, e.clientY);
    if (
      playlistDropTarget?.playlistId === nextTarget?.playlistId &&
      playlistDropTarget?.position === nextTarget?.position
    ) {
      return;
    }
    clearPlaylistDropIndicators();
    if (nextTarget) {
      playlistDropTarget = {
        playlistId: nextTarget.playlistId,
        position: nextTarget.position,
      };
      nextTarget.card.classList.add(
        nextTarget.position === "after" ? "is-drop-after" : "is-drop-before",
      );
    }
  });

  playlistsCustomGrid?.addEventListener("drop", async (e) => {
    if (!draggedPlaylistId) return;
    e.preventDefault();
    const sourceId = draggedPlaylistId;
    const target = playlistDropTarget ?? findDropTargetForPoint(e.clientX, e.clientY);
    clearPlaylistDropIndicators();

    if (!target || target.playlistId === sourceId) return;

    const ids = customPlaylists.map((p) => p.id).filter((id) => id !== sourceId);
    const targetIdx = ids.indexOf(target.playlistId);
    if (targetIdx === -1) return;
    const insertIdx = target.position === "after" ? targetIdx + 1 : targetIdx;
    ids.splice(insertIdx, 0, sourceId);

    await commitPlaylistReorder(ids);
  });

  function buildLandscapeCard({ title, description, countLabel, artworkHashes, onPlay, onOpen }) {
    const card = document.createElement("div");
    card.className = "landscape-card";
    card.tabIndex = 0;

    mountArtworkCollage(card, artworkHashes);

    const scrim = document.createElement("div");
    scrim.className = "landscape-card-scrim";

    const content = document.createElement("div");
    content.className = "landscape-card-content";

    const badge = document.createElement("span");
    badge.className = "landscape-card-count";
    badge.textContent = countLabel;

    const bottom = document.createElement("div");
    bottom.className = "landscape-card-bottom";

    const text = document.createElement("div");
    text.className = "landscape-card-text";
    const t = document.createElement("div");
    t.className = "landscape-card-title";
    t.textContent = title;
    const d = document.createElement("div");
    d.className = "landscape-card-desc";
    d.textContent = description;
    text.append(t, d);

    const play = document.createElement("button");
    play.type = "button";
    play.className = "landscape-card-play";
    play.title = `Play ${title}`;
    play.textContent = "▶";
    play.addEventListener("click", (e) => {
      e.stopPropagation();
      onPlay();
    });

    bottom.append(text, play);
    content.append(badge, bottom);
    card.append(scrim, content);
    card.addEventListener("click", onOpen);
    return card;
  }

  function buildMediaCard({ trackId, title, subtitle, artworkHash, onPlay, onOpen }) {
    const card = document.createElement("div");
    card.className = "media-card";
    if (trackId) card.dataset.trackId = trackId;
    card.tabIndex = 0;

    const art = document.createElement("div");
    art.className = "media-card-art";
    setArtImage(art, artworkHash);

    const play = document.createElement("button");
    play.type = "button";
    play.className = "media-card-play";
    play.title = `Play ${title}`;
    play.textContent = "▶";
    play.addEventListener("click", (e) => {
      e.stopPropagation();
      onPlay();
    });
    art.appendChild(play);

    const t = document.createElement("div");
    t.className = "media-card-title";
    t.textContent = title;

    const s = document.createElement("div");
    s.className = "media-card-sub";
    s.textContent = subtitle;

    card.addEventListener("click", onOpen);
    card.append(art, t, s);
    return card;
  }

  // --- Folders & Your Library ---
  function renderFolders() {
    folderCountEl.textContent = String(folders.length);
    btnRescan.disabled = folders.length === 0;
    foldersList.innerHTML = "";

    if (folders.length === 0) {
      const li = document.createElement("li");
      li.className = "folders-note";
      li.textContent = "No music folders registered yet.";
      foldersList.appendChild(li);
      return;
    }

    for (const folder of folders) {
      const li = document.createElement("li");
      li.className = "folder-row";

      const pathSpan = document.createElement("span");
      pathSpan.className = "folder-path";
      pathSpan.textContent = folder.path;
      pathSpan.title = folder.path;

      const removeBtn = document.createElement("button");
      removeBtn.type = "button";
      removeBtn.className = "btn btn--compact";
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        try {
          showFeedback(null);
          await libraryRemoveFolder(folder.id);
          await refreshLibrary();
        } catch (err) {
          showFeedback(formatError(err));
        }
      });

      li.append(pathSpan, removeBtn);
      foldersList.appendChild(li);
    }
  }

  function getFilteredAndSortedTracks() {
    const q = libraryFilterInput.value.trim().toLowerCase();
    const sortBy = librarySortSelect.value;

    const filtered = q
      ? tracks.filter(
        (t) =>
          t.title.toLowerCase().includes(q) ||
          t.artist.toLowerCase().includes(q) ||
          t.album.toLowerCase().includes(q),
      )
      : [...tracks];

    filtered.sort((a, b) => {
      if (sortBy === "artist") return a.artist.localeCompare(b.artist);
      if (sortBy === "album") return a.album.localeCompare(b.album);
      if (sortBy === "recent") return b.dateAdded.localeCompare(a.dateAdded);
      return a.title.localeCompare(b.title);
    });

    return filtered;
  }

  function updateLibrarySelectionUI() {
    const visibleTracks = getFilteredAndSortedTracks();
    const visibleIds = new Set(visibleTracks.map((t) => t.id));
    let visibleSelectedCount = 0;
    for (const id of visibleIds) {
      if (selectedTrackIds.has(id)) visibleSelectedCount += 1;
    }

    const playableCount = tracks.filter((t) => t.available).length;
    if (btnLibraryRandomPlay) {
      btnLibraryRandomPlay.disabled = playableCount === 0;
    }

    if (btnLibraryDeleteMode) {
      btnLibraryDeleteMode.disabled = tracks.length === 0 && !isLibraryDeletionMode;
      if (isLibraryDeletionMode) {
        btnLibraryDeleteMode.classList.add("is-cancel-mode");
        btnLibraryDeleteMode.textContent = "Cancel";
        btnLibraryDeleteMode.title = "Cancel track deletion";
        btnLibraryDeleteMode.setAttribute("aria-label", "Cancel track deletion");
        btnLibraryDeleteMode.setAttribute("aria-pressed", "true");
      } else {
        btnLibraryDeleteMode.classList.remove("is-cancel-mode");
        btnLibraryDeleteMode.innerHTML = DELETE_TRASH_ICON_SVG;
        btnLibraryDeleteMode.title = "Delete tracks";
        btnLibraryDeleteMode.setAttribute("aria-label", "Enter track deletion mode");
        btnLibraryDeleteMode.setAttribute("aria-pressed", "false");
      }
    }

    const totalSelected = isLibraryDeletionMode ? selectedTrackIds.size : 0;
    if (librarySelectionBar) {
      librarySelectionBar.hidden = !isLibraryDeletionMode;
    }
    if (selectionCountEl) {
      selectionCountEl.textContent = `${totalSelected} ${totalSelected === 1 ? "track" : "tracks"} selected`;
    }

    const allVisibleSelected =
      visibleTracks.length > 0 && visibleSelectedCount === visibleTracks.length;
    if (btnSelectionAll) {
      btnSelectionAll.disabled = visibleTracks.length === 0;
      btnSelectionAll.textContent = allVisibleSelected ? "Deselect All" : "Select All";
    }
    if (btnSelectionClear) {
      btnSelectionClear.disabled = totalSelected === 0;
    }
    if (btnSelectionDelete) {
      btnSelectionDelete.hidden = totalSelected === 0;
    }

    if (tableWrapEl) {
      tableWrapEl.classList.toggle("is-deletion-mode", isLibraryDeletionMode);
    }
    trackListEl.setAttribute("role", isLibraryDeletionMode ? "listbox" : "list");
    trackListEl.setAttribute("aria-multiselectable", String(isLibraryDeletionMode));

    for (const row of trackListEl.querySelectorAll(".track-row")) {
      const isSelected = isLibraryDeletionMode && selectedTrackIds.has(row.dataset.trackId);
      row.classList.toggle("is-selected", isSelected);
      row.setAttribute("role", isLibraryDeletionMode ? "option" : "listitem");
      row.setAttribute("aria-selected", String(isSelected));
    }
  }

  function enterLibraryDeletionMode() {
    if (tracks.length === 0) return;
    isLibraryDeletionMode = true;
    selectedTrackIds.clear();
    lastSelectedAnchorId = null;
    updateLibrarySelectionUI();
  }

  function exitLibraryDeletionMode() {
    isLibraryDeletionMode = false;
    selectedTrackIds.clear();
    lastSelectedAnchorId = null;
    updateLibrarySelectionUI();
  }

  function clearTrackSelection() {
    selectedTrackIds.clear();
    lastSelectedAnchorId = null;
    updateLibrarySelectionUI();
  }

  function toggleSelectAllVisibleTracks() {
    if (!isLibraryDeletionMode) return;
    const visibleTracks = getFilteredAndSortedTracks();
    if (visibleTracks.length === 0) return;
    const allSelected = visibleTracks.every((t) => selectedTrackIds.has(t.id));
    if (allSelected) {
      for (const t of visibleTracks) selectedTrackIds.delete(t.id);
    } else {
      for (const t of visibleTracks) selectedTrackIds.add(t.id);
      lastSelectedAnchorId = visibleTracks[visibleTracks.length - 1].id;
    }
    updateLibrarySelectionUI();
  }

  async function playRandomLibraryTrack() {
    const playable = tracks.filter((t) => t.available);
    if (playable.length === 0) {
      showFeedback("No playable tracks available in your library.");
      return;
    }
    const activeId = currentSnapshot?.currentTrackId ?? null;
    const candidates =
      playable.length > 1 && activeId
        ? playable.filter((t) => t.id !== activeId)
        : playable;
    const chosen = candidates[Math.floor(Math.random() * candidates.length)];
    const allPlayableIds = playable.map((t) => t.id);

    await runPlaybackAction(async () => {
      activePlaybackOrigin = { section: "library", trackId: chosen.id };
      let snap = await libraryPlayTrack(chosen.id, allPlayableIds);
      if (!snap.shuffle) {
        snap = await playbackToggleShuffle();
      }
      const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
        libraryGetRecentlyPlayed(12),
        libraryGetPopularTracks(15),
        playlistGetMostPlayed(50).catch(() => null),
      ]);
      recentTracks = loadedRecent;
      popularTracks = loadedPopular;
      if (loadedSmart) {
        mostPlayedPlaylist = loadedSmart;
        renderSmartPlaylistsGrid();
      }
      renderHomeDashboard();
      return snap;
    });
  }

  function openDeleteConfirmationModal(tracksToDelete) {
    const unique = [];
    const seen = new Set();
    for (const t of tracksToDelete) {
      if (t && !seen.has(t.id)) {
        seen.add(t.id);
        unique.push(t);
      }
    }
    if (unique.length === 0) return;

    pendingDeleteTracks = unique;
    if (unique.length === 1) {
      const target = unique[0];
      deleteModalTitle.textContent = "Delete Track Permanently";
      deleteModalSubtitle.textContent = `${target.title} — ${target.artist}`;
      deleteModalMessage.textContent = `Are you sure you want to delete "${target.title}" from AURELIS and permanently delete its file from your computer?`;
    } else {
      deleteModalTitle.textContent = "Delete Selected Tracks";
      deleteModalSubtitle.textContent = `${unique.length} tracks selected`;
      deleteModalMessage.textContent = `Are you sure you want to remove ${unique.length} tracks from AURELIS and permanently delete their original audio files from your computer?`;
    }

    btnConfirmDelete.disabled = false;
    btnCancelDelete.disabled = false;
    btnCloseDeleteModal.disabled = false;
    deleteConfirmModal.hidden = false;
  }

  function closeDeleteConfirmationModal() {
    if (isDeleteInFlight) return;
    deleteConfirmModal.hidden = true;
    pendingDeleteTracks = [];
  }

  async function executeConfirmedDeletion() {
    if (isDeleteInFlight || pendingDeleteTracks.length === 0) return;
    const ids = pendingDeleteTracks.map((t) => t.id);
    isDeleteInFlight = true;
    btnConfirmDelete.disabled = true;
    btnCancelDelete.disabled = true;
    btnCloseDeleteModal.disabled = true;

    try {
      showFeedback(null);
      const res = await libraryDeleteTracks(ids);
      for (const deletedId of res.deletedIds ?? []) {
        selectedTrackIds.delete(deletedId);
      }
      if (lastSelectedAnchorId && !selectedTrackIds.has(lastSelectedAnchorId)) {
        lastSelectedAnchorId = null;
      }

      isDeleteInFlight = false;
      closeDeleteConfirmationModal();
      if ((res.deletedIds?.length ?? 0) > 0) {
        exitLibraryDeletionMode();
      }

      await refreshLibrary(false);
      const activeQuery = homeSearchInput.value.trim();
      if (activeQuery && (!homeSearchResults.hidden || homeSearchResults.children.length > 0)) {
        await executeHomeSearch(activeQuery, !homeSearchResults.hidden);
      }

      const deletedCount = res.deletedIds?.length ?? 0;
      if (deletedCount > 0) {
        pushNotification(
          `Deleted ${deletedCount} ${deletedCount === 1 ? "track" : "tracks"} from AURELIS and disk.`,
        );
      }
      if (res.failed && res.failed.length > 0) {
        const failureText = res.failed
          .map((f) => `${f.title} (${f.error})`)
          .join("; ");
        showFeedback(
          `Could not delete ${res.failed.length} file(s); database entries were kept intact: ${failureText}`,
        );
      }
    } catch (err) {
      isDeleteInFlight = false;
      closeDeleteConfirmationModal();
      showFeedback(formatError(err));
    }
  }

  function renderTracks() {
    const visibleTracks = getFilteredAndSortedTracks();
    trackCountEl.textContent = `${tracks.length} ${tracks.length === 1 ? "track" : "tracks"}`;
    loadingEl.hidden = true;

    if (tracks.length === 0) {
      if (isLibraryDeletionMode) isLibraryDeletionMode = false;
      selectedTrackIds.clear();
      lastSelectedAnchorId = null;
      emptyEl.hidden = false;
      tableWrapEl.hidden = true;
      trackListEl.innerHTML = "";
      updateLibrarySelectionUI();
      return;
    }

    emptyEl.hidden = true;
    tableWrapEl.hidden = false;
    trackListEl.innerHTML = "";

    const activePath = currentSnapshot?.filePath ?? null;
    const activeId = currentSnapshot?.currentTrackId ?? null;
    const contextIds = visibleTracks.filter((t) => t.available).map((t) => t.id);

    for (const track of visibleTracks) {
      const li = document.createElement("li");
      li.className = "track-row";
      li.dataset.trackId = track.id;
      li.dataset.filePath = track.filePath;
      li.setAttribute("role", isLibraryDeletionMode ? "option" : "listitem");
      const isSelected = isLibraryDeletionMode && selectedTrackIds.has(track.id);
      li.setAttribute("aria-selected", String(isSelected));
      if (isSelected) li.classList.add("is-selected");
      if ((activeId && track.id === activeId) || (activePath && track.filePath === activePath)) {
        li.classList.add("is-playing");
      }
      if (!track.available) li.classList.add("is-unavailable");

      const artCell = document.createElement("div");
      artCell.className = "track-art-cell";
      artCell.textContent = "♪";

      if (track.artworkHash) {
        const expectedHash = track.artworkHash;
        resolveArtworkUrl(expectedHash).then((url) => {
          if (!url || !li.isConnected) return;
          const img = document.createElement("img");
          img.className = "track-art-img";
          img.alt = "";
          img.src = url;
          artCell.textContent = "";
          artCell.appendChild(img);
        });
      }

      const titleWrap = document.createElement("div");
      titleWrap.className = "track-title-wrap";
      const titleSpan = document.createElement("span");
      titleSpan.className = "track-title";
      titleSpan.textContent = track.title;
      titleSpan.title = track.title;
      titleWrap.appendChild(titleSpan);
      if (!track.available) {
        const badge = document.createElement("span");
        badge.className = "track-badge";
        badge.textContent = "Unavailable";
        titleWrap.appendChild(badge);
      }

      const artistSpan = document.createElement("span");
      artistSpan.className = "track-cell-text";
      artistSpan.textContent = track.artist;

      const albumSpan = document.createElement("span");
      albumSpan.className = "track-cell-text";
      albumSpan.textContent = track.album;

      const durSpan = document.createElement("span");
      durSpan.className = "col-duration";
      durSpan.textContent = track.durationMs != null ? formatTime(track.durationMs) : "--:--";

      const actionsCell = document.createElement("div");
      actionsCell.className = "track-row-actions";

      const favBtn = document.createElement("button");
      favBtn.type = "button";
      favBtn.className = "row-fav-btn";
      favBtn.dataset.trackId = track.id;
      favBtn.innerHTML = HEART_ICON_SVG;
      const isFav = favoriteTrackIds.has(track.id);
      favBtn.classList.toggle("is-favourite", isFav);
      favBtn.setAttribute("aria-pressed", String(isFav));
      favBtn.title = isFav ? "Remove from Favorites" : "Add to Favorites";
      favBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        handleToggleFavorite(track.id);
      });

      const queueNextBtn = document.createElement("button");
      queueNextBtn.type = "button";
      queueNextBtn.className = "row-action-btn";
      queueNextBtn.disabled = !track.available;
      queueNextBtn.title = track.available ? `Play ${track.title} next` : "Track file unavailable";
      queueNextBtn.setAttribute("aria-label", queueNextBtn.title);
      queueNextBtn.innerHTML = QUEUE_NEXT_ICON_SVG;
      queueNextBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        handlePlayNextTrack(track);
      });

      const playBtn = document.createElement("button");
      playBtn.type = "button";
      playBtn.className = "row-play-btn";
      playBtn.disabled = !track.available;
      playBtn.title = track.available ? `Play ${track.title}` : "Track file unavailable";
      playBtn.setAttribute("aria-label", playBtn.title);
      playBtn.innerHTML = `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l10-6.5-10-6.5z"/></svg>`;
      playBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        if (!track.available) return;
        playTrackById(track.id, contextIds.length > 0 ? contextIds : [track.id], {
          section: "library",
          trackId: track.id,
        });
      });

      actionsCell.append(favBtn, queueNextBtn, playBtn);

      li.addEventListener("click", (e) => {
        if (e.target.closest(".row-play-btn, .row-fav-btn, .row-action-btn")) return;

        if (!isLibraryDeletionMode) {
          if (!track.available) {
            showFeedback(`"${track.title}" is unavailable on disk.`);
            return;
          }
          playTrackById(track.id, contextIds.length > 0 ? contextIds : [track.id], {
            section: "library",
            trackId: track.id,
          });
          return;
        }

        const currentVisible = getFilteredAndSortedTracks();
        if (e.shiftKey && currentVisible.length > 0) {
          const anchorId = lastSelectedAnchorId ?? track.id;
          const anchorIdx = currentVisible.findIndex((t) => t.id === anchorId);
          const targetIdx = currentVisible.findIndex((t) => t.id === track.id);
          if (anchorIdx !== -1 && targetIdx !== -1) {
            if (!e.ctrlKey && !e.metaKey) selectedTrackIds.clear();
            const [start, end] =
              anchorIdx <= targetIdx ? [anchorIdx, targetIdx] : [targetIdx, anchorIdx];
            for (let i = start; i <= end; i++) {
              selectedTrackIds.add(currentVisible[i].id);
            }
          } else {
            selectedTrackIds.add(track.id);
            lastSelectedAnchorId = track.id;
          }
        } else {
          if (selectedTrackIds.has(track.id)) {
            selectedTrackIds.delete(track.id);
          } else {
            selectedTrackIds.add(track.id);
          }
          lastSelectedAnchorId = track.id;
        }
        updateLibrarySelectionUI();
      });

      li.append(artCell, titleWrap, artistSpan, albumSpan, durSpan, actionsCell);
      trackListEl.appendChild(li);
    }

    updateLibrarySelectionUI();
  }

  function openImportModal(candidates) {
    importSummaryEl.textContent = `${candidates.length} new ${candidates.length === 1 ? "track" : "tracks"
      } discovered. Confirm to add them to Your Library.`;
    importListEl.innerHTML = "";

    for (const cand of candidates) {
      const row = document.createElement("div");
      row.className = "import-row";
      row.dataset.candidateId = cand.candidateId;

      const fields = document.createElement("div");
      fields.className = "import-fields";

      const titleInput = document.createElement("input");
      titleInput.type = "text";
      titleInput.className = "import-title-input";
      titleInput.value = cand.title;
      titleInput.setAttribute("aria-label", `Title for ${cand.fileName}`);

      const meta = document.createElement("div");
      meta.className = "import-meta";
      meta.textContent = `${cand.artist} — ${cand.album} · ${cand.format} (${cand.durationMs != null ? formatTime(cand.durationMs) : "--:--"
        })`;

      fields.append(titleInput, meta);

      if (cand.possibleDuplicateOf) {
        const dup = document.createElement("div");
        dup.className = "import-dup";
        dup.textContent = `Possible duplicate: ${cand.duplicateReason ?? "Similar track exists"}`;
        fields.appendChild(dup);
      }

      const select = document.createElement("select");
      select.className = "import-select";
      select.add(
        new Option(cand.possibleDuplicateOf ? "Import as copy" : "Import", "import"),
      );
      select.add(new Option("Skip", "skip"));
      if (cand.possibleDuplicateOf) {
        select.add(new Option("Replace existing", "replaceExisting"));
      }

      row.append(fields, select);
      importListEl.appendChild(row);
    }

    importModal.hidden = false;
  }

  function closeImportModal() {
    importModal.hidden = true;
    importListEl.innerHTML = "";
  }

  async function refreshDiscoverySelection() {
    try {
      madeForYouTracks = await libraryGetRandomTracks(10);
      renderHomeDashboard();
    } catch {
      // Non-fatal.
    }
  }

  async function refreshLibrary(refreshRandom = true) {
    try {
      const [
        loadedFolders,
        loadedTracks,
        loadedRecentlyAdded,
        loadedRecent,
        loadedPopular,
      ] = await Promise.all([
        libraryListFolders(),
        libraryListTracks(),
        libraryGetRecentlyAdded(25),
        libraryGetRecentlyPlayed(12),
        libraryGetPopularTracks(15),
      ]);
      folders = loadedFolders;
      tracks = loadedTracks;
      recentlyAddedTracks = loadedRecentlyAdded;
      recentTracks = loadedRecent;
      popularTracks = loadedPopular;

      const availableIds = new Set(loadedTracks.map((t) => t.id));
      for (const id of Array.from(selectedTrackIds)) {
        if (!availableIds.has(id)) {
          selectedTrackIds.delete(id);
        }
      }
      if (lastSelectedAnchorId && !availableIds.has(lastSelectedAnchorId)) {
        lastSelectedAnchorId = null;
      }

      const madeForYouStale =
        madeForYouTracks.some((t) => !availableIds.has(t.id)) ||
        (madeForYouTracks.length < 6 && loadedTracks.length > madeForYouTracks.length);
      if (refreshRandom || madeForYouTracks.length === 0 || madeForYouStale) {
        madeForYouTracks = await libraryGetRandomTracks(10);
      }

      if (activeCollection && !views.collection.hidden && !activeCollection.kind) {
        const trackMap = new Map(loadedTracks.map((t) => [t.id, t]));
        activeCollection = {
          ...activeCollection,
          tracksList: activeCollection.tracksList
            .map((t) => trackMap.get(t.id))
            .filter(Boolean),
        };
        openSmartCollection(activeCollection, false);
      }

      renderFolders();
      renderTracks();
      renderHomeDashboard();
      await Promise.all([
        refreshPlaylists({ showLoading: false }),
        refreshFavorites(),
        refreshArtistsAndAlbums(),
      ]);
    } catch (err) {
      loadingEl.hidden = true;
      showFeedback(formatError(err));
    }
  }

  async function handleAddFiles() {
    addMusicModal.hidden = true;
    try {
      showFeedback(null);
      const paths = await libraryPickFiles();
      if (!paths || paths.length === 0) return;
      scanStatusTitle.textContent = "Inspecting selected audio files...";
      scanStatusDetail.textContent = `${paths.length} file(s) selected`;
      scanBanner.hidden = false;
      await libraryScanFiles(paths);
    } catch (err) {
      scanBanner.hidden = true;
      showFeedback(formatError(err));
    }
  }

  async function handleAddFolder() {
    addMusicModal.hidden = true;
    try {
      showFeedback(null);
      const path = await libraryPickFolder();
      if (!path) return;
      scanStatusTitle.textContent = "Scanning selected folder...";
      scanStatusDetail.textContent = path;
      scanBanner.hidden = false;
      await libraryAddAndScanFolder(path);
      folders = await libraryListFolders();
      renderFolders();
    } catch (err) {
      scanBanner.hidden = true;
      showFeedback(formatError(err));
    }
  }

  function primaryLabelForStatus(status) {
    if (status === "playing") return "Pause";
    if (status === "paused") return "Resume";
    return "Play";
  }

  function syncPolling(status) {
    if (status === "playing") {
      if (pollTimer === null) {
        pollTimer = window.setInterval(async () => {
          const seqAtStart = playbackCommandSeq;
          try {
            const snap = await playbackGetState();
            if (seqAtStart === playbackCommandSeq) {
              renderPlaybackState(snap);
            }
          } catch {
            // Ignore transient poll errors.
          }
        }, 250);
      }
    } else if (pollTimer !== null) {
      window.clearInterval(pollTimer);
      pollTimer = null;
    }
  }

  function updateSeekVisual(posMs, durationMs) {
    const maxMs = Math.max(durationMs, 1);
    const clamped = Math.max(0, Math.min(Math.round(posMs), maxMs));
    const pct = durationMs > 0 ? (clamped / maxMs) * 100 : 0;
    const progressStr = `${pct.toFixed(2)}%`;
    const formattedCurrent = formatTime(clamped);
    const formattedDuration = durationMs > 0 ? formatTime(durationMs) : "--:--";
    const maxStr = String(maxMs);
    const clampedStr = String(clamped);

    if (seekSlider.max !== maxStr) seekSlider.max = maxStr;
    if (seekSlider.value !== clampedStr) seekSlider.value = clampedStr;
    if (seekSlider.style.getPropertyValue("--progress") !== progressStr) {
      seekSlider.style.setProperty("--progress", progressStr);
    }
    if (timeCurrentEl.textContent !== formattedCurrent) timeCurrentEl.textContent = formattedCurrent;
    if (timeDurationEl.textContent !== formattedDuration) timeDurationEl.textContent = formattedDuration;

    if (heroSeekSlider) {
      if (heroSeekSlider.max !== maxStr) heroSeekSlider.max = maxStr;
      if (heroSeekSlider.value !== clampedStr) heroSeekSlider.value = clampedStr;
      if (heroSeekSlider.style.getPropertyValue("--progress") !== progressStr) {
        heroSeekSlider.style.setProperty("--progress", progressStr);
      }
    }
    if (heroTimeCurrent && heroTimeCurrent.textContent !== formattedCurrent) {
      heroTimeCurrent.textContent = formattedCurrent;
    }
    if (heroTimeDuration && heroTimeDuration.textContent !== formattedDuration) {
      heroTimeDuration.textContent = formattedDuration;
    }
  }

  function renderVolumeControls(snap) {
    if (!snap) return;
    const vol =
      typeof snap.volume === "number" ? snap.volume : currentSnapshot?.volume ?? 0.85;
    const muted = Boolean(snap.muted);
    const volPercent = Math.round(Math.max(0, Math.min(1, vol)) * 100);

    if (!isAdjustingVolume && volumeSlider && volumeSlider.value !== String(volPercent)) {
      volumeSlider.value = String(volPercent);
    }

    const labelText = muted ? "Muted" : `${volPercent}%`;
    if (volumeValueEl && volumeValueEl.textContent !== labelText) {
      volumeValueEl.textContent = labelText;
    }

    if (muteBtn) {
      const muteText = muted ? "Unmute" : "Mute";
      if (muteBtn.textContent !== muteText) muteBtn.textContent = muteText;
      const pressedStr = String(muted);
      if (muteBtn.getAttribute("aria-pressed") !== pressedStr) {
        muteBtn.setAttribute("aria-pressed", pressedStr);
      }
    }

    if (activeDockPanel === "volume" && dockVolumeRefs) {
      if (!dockVolumeRefs.isDragging && dockVolumeRefs.slider.value !== String(volPercent)) {
        dockVolumeRefs.slider.value = String(volPercent);
      }
      if (dockVolumeRefs.val.textContent !== labelText) {
        dockVolumeRefs.val.textContent = labelText;
      }
      const dockMuteText = muted ? "Unmute Audio" : "Mute Audio";
      if (dockVolumeRefs.muteToggle.textContent !== dockMuteText) {
        dockVolumeRefs.muteToggle.textContent = dockMuteText;
      }
    }
  }

  function isVolumeOnlySnapshotChange(prevSnap, nextSnap) {
    if (!prevSnap || !nextSnap) return false;
    if (
      prevSnap.status !== nextSnap.status ||
      (prevSnap.currentTrackId ?? null) !== (nextSnap.currentTrackId ?? null) ||
      (prevSnap.filePath ?? null) !== (nextSnap.filePath ?? null) ||
      (prevSnap.fileName ?? null) !== (nextSnap.fileName ?? null) ||
      (prevSnap.durationMs ?? null) !== (nextSnap.durationMs ?? null) ||
      Boolean(prevSnap.shuffle) !== Boolean(nextSnap.shuffle) ||
      (prevSnap.repeatMode ?? "off") !== (nextSnap.repeatMode ?? "off") ||
      (prevSnap.errorMessage ?? null) !== (nextSnap.errorMessage ?? null) ||
      (prevSnap.queueIndex ?? null) !== (nextSnap.queueIndex ?? null)
    ) {
      return false;
    }
    const prevQueue = Array.isArray(prevSnap.queue) ? prevSnap.queue : [];
    const nextQueue = Array.isArray(nextSnap.queue) ? nextSnap.queue : [];
    if (prevQueue.length !== nextQueue.length) return false;
    for (let i = 0; i < prevQueue.length; i++) {
      if (prevQueue[i] !== nextQueue[i]) return false;
    }
    const volumeChanged = Math.abs((prevSnap.volume ?? 0.85) - (nextSnap.volume ?? 0.85)) > 1e-4;
    const mutedChanged = Boolean(prevSnap.muted) !== Boolean(nextSnap.muted);
    return volumeChanged || mutedChanged || isVolumeSyncInFlight || isAdjustingVolume;
  }

  function handlePlaybackStateEvent(snap) {
    if (!snap) return;
    if (isVolumeOnlySnapshotChange(currentSnapshot, snap)) {
      currentSnapshot = {
        ...currentSnapshot,
        volume: snap.volume,
        muted: snap.muted,
      };
      if (!isVolumeSyncInFlight && !isAdjustingVolume) {
        renderVolumeControls(currentSnapshot);
      }
      return;
    }
    renderPlaybackState(snap);
  }

  function renderPlaybackState(snap) {
    if (!snap) return;
    currentSnapshot = snap;

    if (snap.currentTrackId !== lastObservedTrackId) {
      lastObservedTrackId = snap.currentTrackId ?? null;
      if (activePlaybackOrigin) {
        if (lastObservedTrackId && (!snap.queue?.length || snap.queue.includes(lastObservedTrackId))) {
          activePlaybackOrigin = { ...activePlaybackOrigin, trackId: lastObservedTrackId };
        } else if (!snap.filePath) {
          activePlaybackOrigin = null;
        }
      }
      if (
        lastObservedTrackId &&
        (!views.home.hidden ||
          !views.playlists.hidden ||
          activeCollection?.kind === "smart" ||
          (!views.playlistDetail.hidden && activePlaylistDetail?.kind === "smart"))
      ) {
        refreshPlaylists({ showLoading: false });
      }
    }
    if (!snap.filePath && snap.status === "stopped") {
      activePlaybackOrigin = null;
    }

    const hasTrack = Boolean(snap.filePath);
    const isPlaying = snap.status === "playing";
    const durationMs = snap.durationMs ?? 0;
    const matchedTrack =
      snap.currentTrack ??
      tracks.find((t) => t.id === snap.currentTrackId) ??
      tracks.find((t) => t.filePath === snap.filePath) ??
      (tracks.length > 0 ? tracks[0] : null);

    // Bottom Playback Bar (only mutate DOM when values actually change)
    const nextTitle = matchedTrack?.title ?? snap.fileName ?? "No track playing";
    if (pbTitleEl.textContent !== nextTitle) pbTitleEl.textContent = nextTitle;
    const nextArtist = matchedTrack
      ? `${matchedTrack.artist}${matchedTrack.album ? ` · ${matchedTrack.album}` : ""}`
      : hasTrack
        ? snap.status
        : "Select a song from Home or Your Library";
    if (pbArtistEl.textContent !== nextArtist) pbArtistEl.textContent = nextArtist;

    setArtImage(pbArtEl, matchedTrack?.artworkHash ?? null);

    if (!isSeeking) {
      updateSeekVisual(snap.positionMs, durationMs);
    }
    const seekDisabled = !hasTrack || durationMs <= 0;
    if (seekSlider.disabled !== seekDisabled) seekSlider.disabled = seekDisabled;
    if (heroSeekSlider && heroSeekSlider.disabled !== seekDisabled) {
      heroSeekSlider.disabled = seekDisabled;
    }

    const nextPlayState = isPlaying ? "playing" : "paused";
    if (primaryBtn.dataset.state !== nextPlayState) primaryBtn.dataset.state = nextPlayState;
    appFrame?.classList.toggle("is-playback-active", isPlaying);
    primaryBtn.classList.toggle("is-playing", isPlaying);
    const nextPrimaryLabel = isPlaying ? "Pause" : "Play";
    if (primaryBtn.getAttribute("aria-label") !== nextPrimaryLabel) {
      primaryBtn.setAttribute("aria-label", nextPrimaryLabel);
    }
    const nextPrimaryTitle = isPlaying ? "Pause (Space)" : "Play (Space)";
    if (primaryBtn.title !== nextPrimaryTitle) primaryBtn.title = nextPrimaryTitle;
    const transportDisabled = !hasTrack || isActionInFlight;
    if (primaryBtn.disabled !== transportDisabled) primaryBtn.disabled = transportDisabled;
    if (prevBtn.disabled !== transportDisabled) prevBtn.disabled = transportDisabled;
    if (nextBtn.disabled !== transportDisabled) nextBtn.disabled = transportDisabled;

    // Shuffle state
    const isShuffled = Boolean(snap.shuffle);
    const nextShuffleTitle = isShuffled ? "Shuffle: On" : "Shuffle: Off";
    if (btnShuffle) {
      btnShuffle.classList.toggle("is-active", isShuffled);
      if (btnShuffle.title !== nextShuffleTitle) btnShuffle.title = nextShuffleTitle;
    }
    if (btnHeroShuffle) {
      btnHeroShuffle.classList.toggle("is-active", isShuffled);
      if (btnHeroShuffle.title !== nextShuffleTitle) btnHeroShuffle.title = nextShuffleTitle;
    }

    // Repeat state
    const repeatMode = snap.repeatMode ?? "off";
    const isRepeatActive = repeatMode !== "off";
    const isRepeatTrack = repeatMode === "track";
    repeatBtn.classList.toggle("is-active", isRepeatActive);
    if (repeatOneBadge.hidden !== !isRepeatTrack) repeatOneBadge.hidden = !isRepeatTrack;
    const repeatLabel =
      repeatMode === "queue"
        ? "Repeat: All"
        : isRepeatTrack
          ? "Repeat: One"
          : "Repeat: Off";
    if (repeatBtn.title !== repeatLabel) repeatBtn.title = repeatLabel;
    if (repeatBtn.getAttribute("aria-label") !== repeatLabel) {
      repeatBtn.setAttribute("aria-label", repeatLabel);
    }
    if (btnHeroRepeat) {
      btnHeroRepeat.classList.toggle("is-active", isRepeatActive);
      if (btnHeroRepeat.title !== repeatLabel) btnHeroRepeat.title = repeatLabel;
      if (btnHeroRepeat.getAttribute("aria-label") !== repeatLabel) {
        btnHeroRepeat.setAttribute("aria-label", repeatLabel);
      }
    }
    if (heroRepeatOneBadge && heroRepeatOneBadge.hidden !== !isRepeatTrack) {
      heroRepeatOneBadge.hidden = !isRepeatTrack;
    }

    if (btnHeroPrev && btnHeroPrev.disabled !== transportDisabled) {
      btnHeroPrev.disabled = transportDisabled;
    }
    if (btnHeroNext && btnHeroNext.disabled !== transportDisabled) {
      btnHeroNext.disabled = transportDisabled;
    }
    if (btnHeroPlay && btnHeroPlay.disabled !== isActionInFlight) {
      btnHeroPlay.disabled = isActionInFlight;
    }

    updateHeroPlaybackUI();

    if (!isAdjustingVolume && !isVolumeSyncInFlight) {
      renderVolumeControls(snap);
    }

    if (snap.errorMessage) {
      showFeedback(snap.errorMessage);
      if (snap.errorMessage !== lastPlaybackErrorMessage) {
        lastPlaybackErrorMessage = snap.errorMessage;
        pushNotification(`Playback error: ${snap.errorMessage}`);
      }
    } else {
      lastPlaybackErrorMessage = null;
    }
    syncPolling(snap.status);
    syncPlayingIndicators();
    syncHeroAndBottomFavouriteState();
    if (
      activeDockPanel === "queue" &&
      (snap.currentTrackId !== latestQueueState?.currentTrack?.id ||
        Boolean(snap.shuffle) !== Boolean(latestQueueState?.shuffle) ||
        snap.repeatMode !== latestQueueState?.repeatMode)
    ) {
      refreshQueueDockPanel();
    }
  }

  async function runPlaybackAction(fn) {
    if (isActionInFlight) return;
    isActionInFlight = true;
    playbackCommandSeq += 1;
    primaryBtn.disabled = true;
    prevBtn.disabled = true;
    nextBtn.disabled = true;
    try {
      showFeedback(null);
      const snap = await fn();
      renderPlaybackState(snap);
    } catch (err) {
      showFeedback(formatError(err));
    } finally {
      isActionInFlight = false;
      if (currentSnapshot) renderPlaybackState(currentSnapshot);
    }
  }

  async function applyVolumeChange(targetVolume) {
    const clamped = Math.max(0, Math.min(1, Number(targetVolume) || 0));
    renderVolumeControls({
      volume: clamped,
      muted: currentSnapshot?.muted ?? false,
    });

    pendingVolumeValue = clamped;
    if (isVolumeSyncInFlight) return;

    isVolumeSyncInFlight = true;
    try {
      while (pendingVolumeValue !== null) {
        const nextVol = pendingVolumeValue;
        pendingVolumeValue = null;
        const snap = await playbackSetVolume(nextVol);
        if (snap) {
          currentSnapshot = currentSnapshot
            ? { ...currentSnapshot, volume: snap.volume, muted: snap.muted }
            : snap;
        }
      }
      if (currentSnapshot && !isAdjustingVolume) {
        renderVolumeControls(currentSnapshot);
      }
    } catch (err) {
      pendingVolumeValue = null;
      showFeedback(formatError(err));
      if (currentSnapshot) renderVolumeControls(currentSnapshot);
    } finally {
      isVolumeSyncInFlight = false;
    }
  }

  async function applyMuteChange(nextMuted) {
    try {
      showFeedback(null);
      const snap = await playbackSetMute(Boolean(nextMuted));
      if (snap) {
        currentSnapshot = currentSnapshot
          ? { ...currentSnapshot, volume: snap.volume, muted: snap.muted }
          : snap;
        renderVolumeControls(currentSnapshot);
      }
    } catch (err) {
      showFeedback(formatError(err));
      if (currentSnapshot) renderVolumeControls(currentSnapshot);
    }
  }

  async function playTrackById(trackId, contextIds = null, origin = null) {
    activePlaybackOrigin = origin
      ? { ...origin, trackId }
      : { section: "library", trackId };

    const resolvedContext =
      contextIds ?? getFilteredAndSortedTracks().map((t) => t.id);
    await runPlaybackAction(async () => {
      const snap = await libraryPlayTrack(trackId, resolvedContext);
      const [loadedRecent, loadedPopular, loadedSmart] = await Promise.all([
        libraryGetRecentlyPlayed(12),
        libraryGetPopularTracks(15),
        playlistGetMostPlayed(50).catch(() => null),
      ]);
      recentTracks = loadedRecent;
      popularTracks = loadedPopular;
      if (loadedSmart) {
        mostPlayedPlaylist = loadedSmart;
        renderSmartPlaylistsGrid();
        renderHomePlaylistSections();
        if (
          activePlaylistDetail?.kind === "smart" &&
          !views.playlistDetail.hidden
        ) {
          const smartTracks = loadedSmart.tracks.map((entry) => entry.track);
          const playCountMap = new Map(
            loadedSmart.tracks.map((entry) => [entry.track.id, entry.playCount]),
          );
          renderPlaylistDetailView({
            ...activePlaylistDetail,
            title: loadedSmart.name,
            description: loadedSmart.description,
            totalDurationMs: smartTracks.reduce((sum, t) => sum + (t.durationMs ?? 0), 0),
            artworkHashes: collectDistinctArtworkHashes(smartTracks, 4),
            artworkPath: loadedSmart.artworkPath ?? null,
            tracksList: smartTracks,
            playCountMap,
          });
        }
      }
      renderHomeDashboard();
      return snap;
    });
  }

  // Event wiring
  for (const item of navItems) {
    item.addEventListener("click", () => navigateTo(item.dataset.view));
  }

  btnHeroLibrary.addEventListener("click", () => navigateTo("library"));
  btnHeroDelete?.addEventListener("click", () => {
    const target = currentHeroTrack ?? getHeroDisplayedTrack();
    if (!target) return;
    openDeleteConfirmationModal([target]);
  });
  btnCollectionBack.addEventListener("click", () => navigateTo(collectionReturnView || "home"));
  btnHomeViewPlaylists?.addEventListener("click", () => navigateTo("playlists"));
  btnHomeViewPopular?.addEventListener("click", () => openMostPlayedDetails(true, "home"));

  function bindIndependentVerticalScroll(scrollEl) {
    if (!scrollEl) return;
    scrollEl.addEventListener(
      "wheel",
      (e) => {
        if (scrollEl.scrollHeight <= scrollEl.clientHeight) return;
        const atTop = scrollEl.scrollTop <= 0 && e.deltaY < 0;
        const atBottom =
          scrollEl.scrollTop + scrollEl.clientHeight >= scrollEl.scrollHeight - 1 &&
          e.deltaY > 0;
        if (atTop || atBottom) {
          e.preventDefault();
        }
        e.stopPropagation();
      },
      { passive: false },
    );
  }
  bindIndependentVerticalScroll(homeMyPlaylistsScroll);
  bindIndependentVerticalScroll(homePopularScroll);
  btnPlaylistDetailBack?.addEventListener("click", () =>
    navigateTo(playlistDetailReturnView || "playlists"),
  );
  btnPlaylistDetailPlay?.addEventListener("click", playPlaylistSequential);
  btnPlaylistDetailShuffle?.addEventListener("click", playPlaylistShuffled);
  btnPlaylistDetailAddSongs?.addEventListener("click", openPlaylistAddSongsModal);
  btnClosePlaylistAddSongs?.addEventListener("click", () => closePlaylistAddSongsModal());
  btnCancelPlaylistAddSongs?.addEventListener("click", () => closePlaylistAddSongsModal());
  btnSubmitPlaylistAddSongs?.addEventListener("click", submitPlaylistAddSongs);
  playlistAddSongsSearch?.addEventListener("input", renderPlaylistAddSongsList);
  playlistAddSongsModal?.addEventListener("click", (e) => {
    if (e.target === playlistAddSongsModal) closePlaylistAddSongsModal();
  });
  btnPlaylistDetailRetry?.addEventListener("click", () => {
    if (!activePlaylistDetail) return;
    if (activePlaylistDetail.kind === "smart") openMostPlayedDetails(true);
    else openCustomPlaylistDetails({ id: activePlaylistDetail.id, name: activePlaylistDetail.title }, true);
  });
  btnCreatePlaylist?.addEventListener("click", () => openPlaylistNameModal("create"));
  btnEmptyCreatePlaylist?.addEventListener("click", () => openPlaylistNameModal("create"));
  btnPlaylistsRetry?.addEventListener("click", () => refreshPlaylists({ showLoading: true }));
  playlistNameForm?.addEventListener("submit", submitPlaylistNameForm);
  btnClosePlaylistName?.addEventListener("click", closePlaylistNameModal);
  btnCancelPlaylistName?.addEventListener("click", closePlaylistNameModal);
  playlistNameModal?.addEventListener("click", (e) => {
    if (e.target === playlistNameModal) closePlaylistNameModal();
  });
  btnClosePlaylistDelete?.addEventListener("click", closePlaylistDeleteModal);
  btnCancelPlaylistDelete?.addEventListener("click", closePlaylistDeleteModal);
  btnConfirmPlaylistDelete?.addEventListener("click", executePlaylistDelete);
  playlistDeleteModal?.addEventListener("click", (e) => {
    if (e.target === playlistDeleteModal) closePlaylistDeleteModal();
  });
  playlistCustomizeForm?.addEventListener("submit", submitPlaylistCustomizeForm);
  playlistCustomizeNameInput?.addEventListener("input", () => {
    if (playlistCustomizeError) {
      playlistCustomizeError.textContent = "";
      playlistCustomizeError.hidden = true;
    }
    updatePlaylistCustomizeControls();
  });
  btnCustomizeChangeCover?.addEventListener("click", pickPlaylistCustomizeCover);
  btnCustomizeRemoveCover?.addEventListener("click", removePlaylistCustomizeCover);
  btnClosePlaylistCustomize?.addEventListener("click", () => closePlaylistCustomizeModal());
  btnCancelPlaylistCustomize?.addEventListener("click", () => closePlaylistCustomizeModal());
  playlistCustomizeModal?.addEventListener("click", (e) => {
    if (e.target === playlistCustomizeModal) closePlaylistCustomizeModal();
  });
  btnRefreshDiscovery.addEventListener("click", refreshDiscoverySelection);
  btnHomeViewAdded.addEventListener("click", () => {
    librarySortSelect.value = "recent";
    renderTracks();
    navigateTo("library");
  });
  btnHomeViewRecent?.addEventListener("click", () => navigateTo("recent"));
  btnHomeGoLibrary?.addEventListener("click", () => navigateTo("library"));
  btnHomeAddMusic?.addEventListener("click", () => {
    addMusicModal.hidden = false;
  });

  btnNotifications.addEventListener("click", (e) => {
    e.stopPropagation();
    const nextHidden = !notificationsPopover.hidden;
    notificationsPopover.hidden = nextHidden;
    btnNotifications.setAttribute("aria-expanded", String(!nextHidden));
  });

  function setSearchKeyboardActive(nextIdx) {
    for (let i = 0; i < searchResultButtons.length; i++) {
      const isActive = i === nextIdx;
      searchResultButtons[i].classList.toggle("is-keyboard-active", isActive);
      if (isActive) {
        searchResultButtons[i].scrollIntoView({ block: "nearest" });
      }
    }
    searchKeyboardIndex = nextIdx;
  }

  async function executeHomeSearch(query, showDropdown = true) {
    try {
      const results = await searchGlobal(query, 5);
      if (homeSearchInput.value.trim() !== query) return;
      homeSearchResults.innerHTML = "";
      searchResultButtons = [];
      searchKeyboardIndex = -1;

      const appendGroup = (label, items, renderItem) => {
        if (!Array.isArray(items) || items.length === 0) return;
        const header = document.createElement("div");
        header.className = "search-group-header";
        header.textContent = label;
        homeSearchResults.appendChild(header);
        for (const item of items) {
          const btn = renderItem(item);
          searchResultButtons.push(btn);
          homeSearchResults.appendChild(btn);
        }
      };

      const makeRowBtn = ({ title, subtitle, artHash, artFallback, roundArt, kindLabel, onActivate }) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "search-result-btn";
        const left = document.createElement("span");
        left.className = "search-result-left";
        const art = document.createElement("span");
        art.className = roundArt ? "search-result-art media-entity-art--round" : "search-result-art";
        art.textContent = artFallback || "♪";
        setArtImage(art, artHash, artFallback || "♪");

        const txt = document.createElement("span");
        txt.className = "search-result-text";
        const tEl = document.createElement("span");
        tEl.className = "search-result-title";
        tEl.textContent = title;
        const sEl = document.createElement("span");
        sEl.className = "search-result-sub";
        sEl.textContent = subtitle;
        txt.append(tEl, sEl);
        left.append(art, txt);

        const badge = document.createElement("span");
        badge.className = "search-result-kind";
        badge.textContent = kindLabel;

        btn.append(left, badge);
        btn.addEventListener("click", () => {
          homeSearchResults.hidden = true;
          onActivate();
        });
        return btn;
      };

      appendGroup("Tracks", results?.tracks, (track) =>
        makeRowBtn({
          title: track.title,
          subtitle: `${track.artist} · ${track.album}`,
          artHash: track.artworkHash,
          kindLabel: track.durationMs != null ? formatTime(track.durationMs) : "Track",
          onActivate: () => playTrackById(track.id, null, { section: "search", trackId: track.id }),
        }),
      );

      appendGroup("Favorites", results?.favorites, (track) =>
        makeRowBtn({
          title: track.title,
          subtitle: `${track.artist} · Favorite`,
          artHash: track.artworkHash,
          kindLabel: "♥ Favorite",
          onActivate: () => playTrackById(track.id, null, { section: "favorites", trackId: track.id }),
        }),
      );

      appendGroup("Artists", results?.artists, (artist) =>
        makeRowBtn({
          title: artist.name,
          subtitle: `${artist.albumCount} ${artist.albumCount === 1 ? "album" : "albums"} · ${artist.trackCount} ${artist.trackCount === 1 ? "track" : "tracks"}`,
          artHash: artist.artworkHash,
          artFallback: (artist.name || "?").slice(0, 1).toUpperCase(),
          roundArt: true,
          kindLabel: "Artist",
          onActivate: () => openArtistDetailView(artist.artistKey),
        }),
      );

      appendGroup("Albums", results?.albums, (album) =>
        makeRowBtn({
          title: album.title,
          subtitle: `${album.artist}${album.releaseYear ? ` · ${album.releaseYear}` : ""}`,
          artHash: album.artworkHash,
          kindLabel: "Album",
          onActivate: () => openAlbumDetailView(album.albumKey),
        }),
      );

      appendGroup("Playlists", results?.playlists, (playlist) =>
        makeRowBtn({
          title: playlist.name,
          subtitle: `${playlist.trackCount ?? 0} tracks`,
          artHash: playlist.artworkPath || playlist.artworkHashes?.[0] || null,
          kindLabel: "Playlist",
          onActivate: () => openCustomPlaylistDetails(playlist.id, "playlists"),
        }),
      );

      if (searchResultButtons.length === 0) {
        const empty = document.createElement("div");
        empty.className = "empty-inline-note";
        empty.style.padding = "10px 14px";
        empty.textContent = `No results found for "${query}".`;
        homeSearchResults.appendChild(empty);
      }

      if (showDropdown) {
        homeSearchResults.hidden = false;
      }
    } catch {
      homeSearchResults.hidden = true;
    }
  }

  homeSearchInput.addEventListener("input", () => {
    window.clearTimeout(searchDebounce);
    const query = homeSearchInput.value.trim();
    if (!query) {
      homeSearchResults.hidden = true;
      homeSearchResults.innerHTML = "";
      searchResultButtons = [];
      searchKeyboardIndex = -1;
      return;
    }
    searchDebounce = window.setTimeout(() => executeHomeSearch(query, true), 120);
  });

  homeSearchInput.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      homeSearchResults.hidden = true;
      searchKeyboardIndex = -1;
      return;
    }
    if (homeSearchResults.hidden || searchResultButtons.length === 0) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      const next = (searchKeyboardIndex + 1) % searchResultButtons.length;
      setSearchKeyboardActive(next);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      const next =
        searchKeyboardIndex <= 0 ? searchResultButtons.length - 1 : searchKeyboardIndex - 1;
      setSearchKeyboardActive(next);
    } else if (e.key === "Enter") {
      e.preventDefault();
      const targetBtn =
        searchKeyboardIndex >= 0
          ? searchResultButtons[searchKeyboardIndex]
          : searchResultButtons[0];
      targetBtn?.click();
    }
  });

  homeSearchInput.addEventListener("focus", () => {
    if (homeSearchInput.value.trim() && homeSearchResults.children.length > 0) {
      homeSearchResults.hidden = false;
    }
  });

  document.addEventListener("click", (e) => {
    if (!notificationsPopover.hidden && !notificationsPopover.contains(e.target) && !btnNotifications.contains(e.target)) {
      notificationsPopover.hidden = true;
      btnNotifications.setAttribute("aria-expanded", "false");
    }
    if (!homeSearchResults.hidden && !homeSearchInput.contains(e.target) && !homeSearchResults.contains(e.target)) {
      homeSearchResults.hidden = true;
    }
    if (activeDockPanel && !dockShell.contains(e.target)) {
      renderDockPanel(null);
    }
    if (
      playlistContextMenu &&
      !playlistContextMenu.hidden &&
      !playlistContextMenu.contains(e.target) &&
      (!activeContextMenuAnchor || !activeContextMenuAnchor.contains(e.target))
    ) {
      closePlaylistContextMenu();
    }
  });

  window.addEventListener("resize", closePlaylistContextMenu);
  document.querySelector(".main-content")?.addEventListener("scroll", closePlaylistContextMenu, {
    passive: true,
  });
  playlistDetailTracksShell?.addEventListener("scroll", closePlaylistContextMenu, {
    passive: true,
  });

  libraryFilterInput.addEventListener("input", renderTracks);
  librarySortSelect.addEventListener("change", renderTracks);

  btnToggleFolders.addEventListener("click", () => {
    foldersPanel.hidden = !foldersPanel.hidden;
  });
  btnLibraryRandomPlay?.addEventListener("click", playRandomLibraryTrack);
  btnLibraryDeleteMode?.addEventListener("click", () => {
    if (isLibraryDeletionMode) exitLibraryDeletionMode();
    else enterLibraryDeletionMode();
  });
  btnSelectionAll?.addEventListener("click", toggleSelectAllVisibleTracks);
  btnSelectionClear?.addEventListener("click", clearTrackSelection);
  btnSelectionDelete?.addEventListener("click", () => {
    const selected = tracks.filter((t) => selectedTrackIds.has(t.id));
    openDeleteConfirmationModal(selected);
  });
  btnCloseDeleteModal?.addEventListener("click", closeDeleteConfirmationModal);
  btnCancelDelete?.addEventListener("click", closeDeleteConfirmationModal);
  btnConfirmDelete?.addEventListener("click", executeConfirmedDeletion);
  deleteConfirmModal?.addEventListener("click", (e) => {
    if (e.target === deleteConfirmModal) closeDeleteConfirmationModal();
  });
  btnAddMusic.addEventListener("click", () => {
    addMusicModal.hidden = false;
  });
  btnEmptyAddMusic.addEventListener("click", () => {
    addMusicModal.hidden = false;
  });
  btnCloseAddMusic.addEventListener("click", () => {
    addMusicModal.hidden = true;
  });
  btnChooseFiles.addEventListener("click", handleAddFiles);
  btnChooseFolder.addEventListener("click", handleAddFolder);

  btnRescan.addEventListener("click", async () => {
    try {
      showFeedback(null);
      scanStatusTitle.textContent = "Rescanning music folders...";
      scanStatusDetail.textContent = "";
      scanBanner.hidden = false;
      await libraryRescan();
    } catch (err) {
      scanBanner.hidden = true;
      showFeedback(formatError(err));
    }
  });

  btnCancelScan.addEventListener("click", () => libraryCancelScan());
  btnCloseImport.addEventListener("click", closeImportModal);
  btnConfirmImport.addEventListener("click", async () => {
    const rows = Array.from(importListEl.querySelectorAll(".import-row"));
    const decisions = rows.map((row) => ({
      candidateId: row.dataset.candidateId,
      action: row.querySelector(".import-select").value,
      titleOverride: row.querySelector(".import-title-input").value,
    }));
    try {
      showFeedback(null);
      await libraryConfirmImport(decisions);
      closeImportModal();
      pushNotification(`Imported ${decisions.filter((d) => d.action !== "skip").length} track(s).`);
      await refreshLibrary();
    } catch (err) {
      showFeedback(formatError(err));
    }
  });

  // Frameless window buttons
  winMinimize?.addEventListener("click", async () => {
    try {
      await windowMinimize();
    } catch (err) {
      console.error("Window minimize failed:", err);
      showFeedback(formatError(err));
    }
  });
  startupWinMinimize?.addEventListener("click", async () => {
    try {
      await windowMinimize();
    } catch (err) {
      console.error("Startup window minimize failed:", err);
    }
  });

  async function toggleMaximize() {
    try {
      const isMax = await windowToggleMaximize();
      updateMaximizeIcon(isMax);
    } catch (err) {
      console.error("Window toggle maximize failed:", err);
      showFeedback(formatError(err));
    }
  }
  winMaximize?.addEventListener("click", toggleMaximize);
  startupWinMaximize?.addEventListener("click", toggleMaximize);

  winClose?.addEventListener("click", async () => {
    try {
      await windowClose();
    } catch (err) {
      console.error("Window close failed:", err);
      showFeedback(formatError(err));
    }
  });
  startupWinClose?.addEventListener("click", async () => {
    try {
      await windowClose();
    } catch (err) {
      console.error("Startup window close failed:", err);
    }
  });

  async function checkMaximizeState() {
    try {
      const isMax = await windowIsMaximized();
      updateMaximizeIcon(isMax);
    } catch (err) {
      console.warn("Unable to read window maximize state:", err);
    }
  }

  function updateMaximizeIcon(isMax) {
    if (winMaximize) {
      winMaximize.dataset.maximized = isMax ? "true" : "false";
      winMaximize.title = isMax ? "Restore" : "Maximize";
      winMaximize.setAttribute("aria-label", isMax ? "Restore window" : "Maximize window");
    }
    if (startupWinMaximize) {
      startupWinMaximize.dataset.maximized = isMax ? "true" : "false";
      startupWinMaximize.title = isMax ? "Restore" : "Maximize";
      startupWinMaximize.setAttribute("aria-label", isMax ? "Restore window" : "Maximize window");
    }
  }

  window.addEventListener("resize", checkMaximizeState);
  checkMaximizeState();

  function togglePrimaryPlayback() {
    const status = currentSnapshot?.status;
    if (status === "playing") runPlaybackAction(playbackPause);
    else if (status === "paused") runPlaybackAction(playbackResume);
    else if (currentSnapshot?.filePath) runPlaybackAction(playbackPlay);
    else if (tracks.length > 0)
      playTrackById(tracks[0].id, null, { section: "hero", trackId: tracks[0].id });
  }

  primaryBtn.addEventListener("click", togglePrimaryPlayback);
  btnHeroPlay?.addEventListener("click", togglePrimaryPlayback);
  prevBtn.addEventListener("click", () => runPlaybackAction(playbackPrevious));
  btnHeroPrev?.addEventListener("click", () => runPlaybackAction(playbackPrevious));
  nextBtn.addEventListener("click", () => runPlaybackAction(playbackNext));
  btnHeroNext?.addEventListener("click", () => runPlaybackAction(playbackNext));

  btnShuffle?.addEventListener("click", async () => {
    playbackCommandSeq += 1;
    try {
      const snap = await playbackToggleShuffle();
      renderPlaybackState(snap);
    } catch (err) {
      showFeedback(formatError(err));
    }
  });
  btnHeroShuffle?.addEventListener("click", async () => {
    playbackCommandSeq += 1;
    try {
      const snap = await playbackToggleShuffle();
      renderPlaybackState(snap);
    } catch (err) {
      showFeedback(formatError(err));
    }
  });

  let pendingRepeatMode = null;
  async function cycleRepeatMode() {
    const cur = pendingRepeatMode ?? currentSnapshot?.repeatMode ?? "off";
    const nextMode = cur === "off" ? "queue" : cur === "queue" ? "track" : "off";
    pendingRepeatMode = nextMode;
    playbackCommandSeq += 1;
    if (currentSnapshot) {
      renderPlaybackState({ ...currentSnapshot, repeatMode: nextMode });
    }
    try {
      showFeedback(null);
      const snap = await playbackSetRepeat(nextMode);
      if (pendingRepeatMode === nextMode) {
        pendingRepeatMode = null;
      }
      renderPlaybackState(snap);
    } catch (err) {
      pendingRepeatMode = null;
      showFeedback(formatError(err));
      if (currentSnapshot) renderPlaybackState(currentSnapshot);
    }
  }
  repeatBtn.addEventListener("click", cycleRepeatMode);
  btnHeroRepeat?.addEventListener("click", cycleRepeatMode);

  btnBottomFavourite?.addEventListener("click", () => {
    const id = currentSnapshot?.currentTrackId ?? currentHeroTrack?.id;
    if (id) handleToggleFavorite(id);
  });
  btnHeroFavourite?.addEventListener("click", () => {
    const id = currentHeroTrack?.id ?? currentSnapshot?.currentTrackId;
    if (id) handleToggleFavorite(id);
  });

  favoritesSortSelect?.addEventListener("change", renderFavoritesView);
  btnFavoritesGoLibrary?.addEventListener("click", () => navigateTo("library"));
  btnFavoritesPlayAll?.addEventListener("click", async () => {
    const playable = getSortedFavorites().filter((t) => t.available !== false);
    if (playable.length === 0) return;
    await playTrackById(
      playable[0].id,
      playable.map((t) => t.id),
      { section: "favorites", trackId: playable[0].id },
    );
  });
  btnFavoritesShuffle?.addEventListener("click", async () => {
    const playable = getSortedFavorites().filter((t) => t.available !== false);
    if (playable.length === 0) return;
    if (!currentSnapshot?.shuffle) {
      await runPlaybackAction(playbackToggleShuffle);
    }
    const chosen = playable[Math.floor(Math.random() * playable.length)];
    await playTrackById(
      chosen.id,
      playable.map((t) => t.id),
      { section: "favorites", trackId: chosen.id },
    );
  });

  btnArtistDetailBack?.addEventListener("click", () => navigateTo("artists"));
  btnArtistPlayAll?.addEventListener("click", async () => {
    const list = activeArtistDetail?.tracks?.filter((t) => t.available !== false) ?? [];
    if (list.length === 0) return;
    await playTrackById(
      list[0].id,
      list.map((t) => t.id),
      { section: "artist", trackId: list[0].id },
    );
  });
  btnArtistShuffle?.addEventListener("click", async () => {
    const list = activeArtistDetail?.tracks?.filter((t) => t.available !== false) ?? [];
    if (list.length === 0) return;
    if (!currentSnapshot?.shuffle) {
      await runPlaybackAction(playbackToggleShuffle);
    }
    const chosen = list[Math.floor(Math.random() * list.length)];
    await playTrackById(
      chosen.id,
      list.map((t) => t.id),
      { section: "artist", trackId: chosen.id },
    );
  });

  btnAlbumDetailBack?.addEventListener("click", () => {
    if (navHistoryIdx > 0) {
      btnNavBack.click();
    } else {
      navigateTo("artists");
    }
  });
  btnAlbumDetailArtist?.addEventListener("click", () => {
    if (activeAlbumDetail?.album?.artistKey) {
      openArtistDetailView(activeAlbumDetail.album.artistKey);
    }
  });
  btnAlbumPlay?.addEventListener("click", async () => {
    const list = activeAlbumDetail?.tracks?.filter((t) => t.available !== false) ?? [];
    if (list.length === 0) return;
    await playTrackById(
      list[0].id,
      list.map((t) => t.id),
      { section: "album", trackId: list[0].id },
    );
  });

  // Collapsible Settings Sections
  function initSettingsSections() {
    const sections = document.querySelectorAll(".settings-section[data-section-id]");
    for (const section of sections) {
      const id = section.dataset.sectionId;
      const header = section.querySelector(".settings-section-header");
      const body = section.querySelector(".settings-section-body");
      if (!header || !body) continue;

      body.hidden = true;
      section.classList.remove("is-expanded");
      header.setAttribute("aria-expanded", "false");

      const toggleSection = () => {
        const willExpand = Boolean(body.hidden);
        body.hidden = !willExpand;
        section.classList.toggle("is-expanded", willExpand);
        header.setAttribute("aria-expanded", String(willExpand));
      };

      header.addEventListener("click", toggleSection);
      header.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          toggleSection();
        }
      });
    }
  }

  initSettingsSections();

  // Settings & AURELIS AIR Listeners
  settingsReducedMotionToggle?.addEventListener("change", () =>
    saveAppSettingsPatch({ reducedMotion: settingsReducedMotionToggle.checked }),
  );
  settingsScanStartupToggle?.addEventListener("change", () =>
    saveAppSettingsPatch({ scanOnStartup: settingsScanStartupToggle.checked }),
  );
  airEnableToggle?.addEventListener("change", async () => {
    const nextEnabled = Boolean(airEnableToggle.checked);
    const prior = getAirSettings();
    try {
      if (nextEnabled) {
        if (prior.cameraMode === "webcam") {
          // Warm model and probe camera permission once to reach READY state
          warmAirWebcamSystem(prior.preferredWebcamId).catch((err) => {
            showFeedback(formatCameraError(err));
          });
        }
      } else {
        airWarmupPromise = null;
        webcamTracker.stop();
      }
      await saveAppSettingsPatch({ air: { enabled: nextEnabled } });
      if (nextEnabled && !prior.onboardingCompleted && !prior.onboardingSkipped) {
        openAirOnboarding(1);
      }
    } catch (err) {
      airEnableToggle.checked = !nextEnabled;
      showFeedback(formatError(err));
    }
  });
  airModeWebcamBtn?.addEventListener("click", () => {
    const prior = getAirSettings();
    if (prior.enabled) {
      warmAirWebcamSystem(prior.preferredWebcamId).catch(() => { });
    }
    saveAppSettingsPatch({ air: { cameraMode: "webcam" } });
  });
  airModePhoneBtn?.addEventListener("click", () => {
    webcamTracker.stop();
    airWarmupPromise = null;
    saveAppSettingsPatch({ air: { cameraMode: "phone" } });
  });
  airWebcamDeviceSelect?.addEventListener("change", () => {
    const selectedId = airWebcamDeviceSelect.value || null;
    const prior = getAirSettings();
    if (prior.enabled && prior.cameraMode === "webcam") {
      warmAirWebcamSystem(selectedId).catch(() => { });
    }
    saveAppSettingsPatch({ air: { preferredWebcamId: selectedId } });
  });

  // Push-to-Detect Shortcut configuration & conflict detection
  const KNOWN_CONFLICT_KEYS = new Set([
    "Control", "Shift", "Alt", "Meta", "Enter", "Tab", "Escape", "Backspace"
  ]);

  btnAirChangeShortcut?.addEventListener("click", () => {
    if (isRecordingShortcut) return;
    isRecordingShortcut = true;
    if (airShortcutDisplay) {
      airShortcutDisplay.textContent = "Press key...";
      airShortcutDisplay.style.borderColor = "var(--accent-primary)";
      airShortcutDisplay.style.color = "var(--accent-primary)";
    }
    if (airShortcutConflictWarning) {
      airShortcutConflictWarning.hidden = true;
      airShortcutConflictWarning.textContent = "";
    }

    const onKeyCapture = (e) => {
      e.preventDefault();
      e.stopPropagation();
      window.removeEventListener("keydown", onKeyCapture, true);
      isRecordingShortcut = false;

      let keyName = e.code || e.key;
      // Normalize common key representations
      if (e.code === "ControlRight" || keyName === "ControlRight") keyName = "Right Ctrl";
      else if (e.code === "ControlLeft" || keyName === "ControlLeft") keyName = "Left Ctrl";
      else if (e.code === "AltRight" || keyName === "AltRight") keyName = "Right Alt";
      else if (e.code === "AltLeft" || keyName === "AltLeft") keyName = "Left Alt";
      else if (e.code === "ShiftRight" || keyName === "ShiftRight") keyName = "Right Shift";
      else if (e.code === "ShiftLeft" || keyName === "ShiftLeft") keyName = "Left Shift";
      else if (e.code.startsWith("Key") && e.code.length === 4) keyName = e.code.slice(3).toUpperCase();
      else if (e.code.startsWith("Digit") && e.code.length === 6) keyName = e.code.slice(5);
      else if (/^F\d{1,2}$/i.test(e.code)) keyName = e.code.toUpperCase();
      else if (e.code === "Space") keyName = "Space";
      else if (e.code === "CapsLock") keyName = "CapsLock";
      else if (e.code === "Backquote") keyName = "~";
      else if (e.code.startsWith("Arrow")) keyName = e.code;
      else if (keyName.length === 1) keyName = keyName.toUpperCase();

      if (airShortcutDisplay) {
        airShortcutDisplay.style.borderColor = "";
        airShortcutDisplay.style.color = "";
      }

      // Check conflict or reserved system keys
      const reservedKeys = new Set(["Escape", "Tab", "Meta", "Enter", "Backspace", "ContextMenu", "Pause", "ScrollLock", "PrintScreen"]);
      if (reservedKeys.has(e.key) || reservedKeys.has(e.code) || e.metaKey) {
        if (airShortcutConflictWarning) {
          airShortcutConflictWarning.textContent = `Cannot use ${e.key || e.code} (reserved system key). Restored prior shortcut.`;
          airShortcutConflictWarning.hidden = false;
        }
        if (airShortcutDisplay) {
          airShortcutDisplay.textContent = appSettings?.air?.activationShortcut || "Left Ctrl";
        }
        return;
      }

      if (airShortcutDisplay) {
        airShortcutDisplay.textContent = keyName;
      }

      saveAppSettingsPatch({ air: { activationShortcut: keyName } });
      pushNotification(`AIR activation shortcut set to ${keyName}`);
    };

    window.addEventListener("keydown", onKeyCapture, true);
  });

  btnAirResetShortcut?.addEventListener("click", async () => {
    if (airShortcutDisplay) {
      airShortcutDisplay.textContent = "Left Ctrl";
    }
    if (airShortcutConflictWarning) {
      airShortcutConflictWarning.hidden = true;
      airShortcutConflictWarning.textContent = "";
    }
    await saveAppSettingsPatch({ air: { activationShortcut: "Left Ctrl" } });
    pushNotification("AIR activation shortcut reset to Left Ctrl");
  });

  // --- Global Keyboard Controls & Media Keys Listeners ---
  const globalShortcutsToggle = document.getElementById("settings-global-shortcuts-toggle");
  globalShortcutsToggle?.addEventListener("change", async () => {
    const currentGc = appSettings?.globalControls || {
      enabled: true,
      playPause: "MediaPlayPause",
      nextTrack: "MediaNextTrack",
      prevTrack: "MediaPrevTrack",
      volumeUp: "VolumeUp",
      volumeDown: "VolumeDown",
      mute: "VolumeMute",
    };
    const nextGc = { ...currentGc, enabled: Boolean(globalShortcutsToggle.checked) };
    await saveAppSettingsPatch({ globalControls: nextGc });
    pushNotification(`Global controls ${nextGc.enabled ? "enabled" : "disabled"}`);
  });

  let recordingGlobalAction = null;
  const changeShortcutButtons = document.querySelectorAll("button[data-action]");
  changeShortcutButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const action = btn.dataset.action;
      if (!action) return;
      if (recordingGlobalAction) return;
      recordingGlobalAction = action;

      const displayMap = {
        playPause: document.getElementById("shortcut-display-play"),
        nextTrack: document.getElementById("shortcut-display-next"),
        prevTrack: document.getElementById("shortcut-display-prev"),
        volumeUp: document.getElementById("shortcut-display-volup"),
        volumeDown: document.getElementById("shortcut-display-voldown"),
        mute: document.getElementById("shortcut-display-mute"),
      };
      const disp = displayMap[action];
      if (disp) {
        disp.textContent = "Press key...";
        disp.style.borderColor = "var(--accent-primary)";
        disp.style.color = "var(--accent-primary)";
      }

      const warningEl = document.getElementById("shortcuts-conflict-warning");
      if (warningEl) {
        warningEl.hidden = true;
        warningEl.textContent = "";
      }

      const onKey = async (e) => {
        e.preventDefault();
        e.stopPropagation();
        window.removeEventListener("keydown", onKey, true);
        const act = recordingGlobalAction;
        recordingGlobalAction = null;

        let keyName = e.code || e.key;
        if (e.code === "ControlRight") keyName = "Right Ctrl";
        else if (e.code === "ControlLeft") keyName = "Left Ctrl";
        else if (e.code === "AltRight") keyName = "Right Alt";
        else if (e.code === "AltLeft") keyName = "Left Alt";
        else if (e.code === "ShiftRight") keyName = "Right Shift";
        else if (e.code === "ShiftLeft") keyName = "Left Shift";
        else if (e.code.startsWith("Key") && e.code.length === 4) keyName = e.code.slice(3).toUpperCase();
        else if (e.code.startsWith("Digit") && e.code.length === 6) keyName = e.code.slice(5);
        else if (/^F\d{1,2}$/i.test(e.code)) keyName = e.code.toUpperCase();
        else if (e.code === "Space") keyName = "Space";
        else if (keyName.length === 1) keyName = keyName.toUpperCase();

        if (disp) {
          disp.style.borderColor = "";
          disp.style.color = "";
        }

        const reservedKeys = new Set(["Escape", "Tab", "Meta", "Enter", "Backspace"]);
        if (reservedKeys.has(e.key) || reservedKeys.has(e.code) || e.metaKey) {
          if (warningEl) {
            warningEl.textContent = `Cannot use ${e.key || e.code} (reserved key).`;
            warningEl.hidden = false;
          }
          if (disp) {
            const currentVal = appSettings?.globalControls?.[act] || "Default";
            disp.textContent = currentVal;
          }
          return;
        }

        if (disp) disp.textContent = keyName;

        const currentGc = appSettings?.globalControls || {
          enabled: true,
          playPause: "MediaPlayPause",
          nextTrack: "MediaNextTrack",
          prevTrack: "MediaPrevTrack",
          volumeUp: "VolumeUp",
          volumeDown: "VolumeDown",
          mute: "VolumeMute",
        };
        const nextGc = { ...currentGc, [act]: keyName };
        await saveAppSettingsPatch({ globalControls: nextGc });
        pushNotification(`Shortcut for ${act} set to ${keyName}`);
      };

      window.addEventListener("keydown", onKey, true);
    });
  });

  const btnResetGlobalShortcuts = document.getElementById("btn-reset-global-shortcuts");
  btnResetGlobalShortcuts?.addEventListener("click", async () => {
    const defaultGc = {
      enabled: true,
      playPause: "MediaPlayPause",
      nextTrack: "MediaNextTrack",
      prevTrack: "MediaPrevTrack",
      volumeUp: "VolumeUp",
      volumeDown: "VolumeDown",
      mute: "VolumeMute",
    };
    await saveAppSettingsPatch({ globalControls: defaultGc });
    const warningEl = document.getElementById("shortcuts-conflict-warning");
    if (warningEl) warningEl.hidden = true;
    pushNotification("Global shortcuts reset to defaults");
  });

  // --- Listener Display Name ---
  const displayNameInput = document.getElementById("settings-display-name-input");
  const btnSaveDisplayName = document.getElementById("btn-save-display-name");
  btnSaveDisplayName?.addEventListener("click", async () => {
    const name = displayNameInput?.value?.trim() || null;
    await saveAppSettingsPatch({ displayName: name });
    pushNotification(name ? `Listener identity saved as "${name}"` : "Listener identity cleared");
  });
  displayNameInput?.addEventListener("keydown", async (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      btnSaveDisplayName?.click();
    }
  });

  // --- Farewell & Uninstallation Flow ---
  const btnUninstallAurelis = document.getElementById("btn-uninstall-aurelis");
  const farewellModal = document.getElementById("farewell-uninstall-modal");
  const btnCloseFarewellModal = document.getElementById("btn-close-farewell-modal");
  const btnCancelFarewell = document.getElementById("btn-cancel-farewell");
  const btnConfirmUninstall = document.getElementById("btn-confirm-uninstall");
  const farewellRemoveDataCb = document.getElementById("farewell-remove-app-data-checkbox");

  const uninstallScreen = document.getElementById("aurelis-uninstall-screen");
  const btnUninstallCancel = document.getElementById("btn-uninstall-cancel");
  const btnUninstallDelete = document.getElementById("btn-uninstall-delete");

  btnUninstallAurelis?.addEventListener("click", () => {
    if (uninstallScreen) {
      uninstallScreen.hidden = false;
    } else if (farewellModal) {
      farewellModal.hidden = false;
    }
  });
  btnUninstallCancel?.addEventListener("click", () => {
    if (uninstallScreen) uninstallScreen.hidden = true;
  });
  btnUninstallDelete?.addEventListener("click", async () => {
    if (btnUninstallDelete) {
      btnUninstallDelete.disabled = true;
      btnUninstallDelete.textContent = "Deleting...";
    }
    try {
      await systemResetAppData();
      window.localStorage?.removeItem("aurelis.onboardingDone");
      window.localStorage?.removeItem("aurelis.userName");
      window.sessionStorage?.clear();
      appSettings = await settingsGet();
      if (uninstallScreen) uninstallScreen.hidden = true;
      checkFirstLaunchIdentity("");
    } catch (err) {
      showFeedback(`Reset error: ${err?.message || err}`);
    } finally {
      if (btnUninstallDelete) {
        btnUninstallDelete.disabled = false;
        btnUninstallDelete.textContent = "Delete AURELIS";
      }
    }
  });

  const closeFarewell = () => {
    if (farewellModal) farewellModal.hidden = true;
  };
  btnCloseFarewellModal?.addEventListener("click", closeFarewell);
  btnCancelFarewell?.addEventListener("click", closeFarewell);

  btnConfirmUninstall?.addEventListener("click", async () => {
    const removeAppData = Boolean(farewellRemoveDataCb?.checked);
    btnConfirmUninstall.disabled = true;
    btnConfirmUninstall.textContent = "Uninstalling...";
    try {
      await systemUninstallApp(removeAppData);
    } catch (err) {
      showFeedback(`Uninstall error: ${err?.message || err}`);
      btnConfirmUninstall.disabled = false;
      btnConfirmUninstall.textContent = "Uninstall AURELIS";
    }
  });
  btnAirCalibrate?.addEventListener("click", async () => {
    if (!airRuntimeStatus?.active) {
      showFeedback("Enable AURELIS AIR first so a neutral hand height can be calibrated.");
      return;
    }
    if (airRuntimeStatus.activeMode === "webcam") {
      if (!latestRawLandmarks || latestRawLandmarks.length !== 21) {
        showFeedback("Hold one open or pinched hand clearly in front of the webcam, then click Calibrate Neutral Pose.");
        return;
      }
      const wristY = Number(latestRawLandmarks[0]?.y ?? 0.52);
      const midMcpY = Number(latestRawLandmarks[9]?.y ?? 0.52);
      const sampleY = Math.max(0.22, Math.min(0.82, (wristY + midMcpY) * 0.5));
      await saveAppSettingsPatch({ air: { neutralY: Number(sampleY.toFixed(3)), calibrated: true } });
      pushNotification(`AURELIS AIR calibrated neutral hand position at ${Math.round(sampleY * 100)}% height.`);
    } else {
      await saveAppSettingsPatch({ air: { neutralY: 0.52, calibrated: true } });
      pushNotification("AURELIS AIR Phone Mode neutral baseline saved (52% frame height).");
    }
  });
  btnAirPhonePair?.addEventListener("click", async () => {
    try {
      const status = await airStartPhonePairing();
      applyAirRuntimeStatus(status);
    } catch (err) {
      showFeedback(formatError(err));
    }
  });
  btnAirPhoneReconnect?.addEventListener("click", async () => {
    try {
      await saveAppSettingsPatch({ air: { enabled: true, cameraMode: "phone" } });
    } catch (err) {
      showFeedback(formatError(err));
    }
  });
  btnAirPhoneDisconnect?.addEventListener("click", async () => {
    try {
      const status = await airDisconnectPhone();
      applyAirRuntimeStatus(status);
    } catch (err) {
      showFeedback(formatError(err));
    }
  });
  btnAirPhoneForget?.addEventListener("click", async () => {
    try {
      const status = await airForgetPairedPhone();
      applyAirRuntimeStatus(status);
    } catch (err) {
      showFeedback(formatError(err));
    }
  });
  airSensitivitySlider?.addEventListener("input", () => {
    if (airSensitivityValue) {
      airSensitivityValue.textContent = `${Math.round(Number(airSensitivitySlider.value) * 100)}%`;
    }
  });
  airSensitivitySlider?.addEventListener("change", () => {
    saveAppSettingsPatch({ air: { sensitivity: Number(airSensitivitySlider.value) } });
  });
  btnAirLearnGestures?.addEventListener("click", () => {
    const willOpen = Boolean(airGuidePanel?.hidden);
    openAirGuide(willOpen);
  });
  btnAirCloseGuide?.addEventListener("click", () => openAirGuide(false));
  btnAirStartOnboarding?.addEventListener("click", () => openAirOnboarding(1));
  btnAirSkipOnboarding?.addEventListener("click", async () => {
    await saveAppSettingsPatch({ air: { onboardingSkipped: true } });
    closeAirOnboarding();
  });
  for (const pill of airStepPills) {
    pill.addEventListener("click", () => openAirOnboarding(Number(pill.dataset.airStep)));
  }
  btnAirOnboardPrev?.addEventListener("click", () => {
    if (airOnboardingStep > 1) {
      airOnboardingStep -= 1;
      renderAirOnboardingStep();
    }
  });
  btnAirOnboardNext?.addEventListener("click", async () => {
    if (airOnboardingStep < 3) {
      airOnboardingStep += 1;
      renderAirOnboardingStep();
      return;
    }
    await saveAppSettingsPatch({ air: { onboardingCompleted: true, onboardingSkipped: false } });
    closeAirOnboarding();
    openAirGuide(true);
  });
  btnAlbumShuffle?.addEventListener("click", async () => {
    const list = activeAlbumDetail?.tracks?.filter((t) => t.available !== false) ?? [];
    if (list.length === 0) return;
    if (!currentSnapshot?.shuffle) {
      await runPlaybackAction(playbackToggleShuffle);
    }
    const chosen = list[Math.floor(Math.random() * list.length)];
    await playTrackById(
      chosen.id,
      list.map((t) => t.id),
      { section: "album", trackId: chosen.id },
    );
  });

  muteBtn.addEventListener("click", () => {
    const nextMuted = !(currentSnapshot?.muted ?? false);
    applyMuteChange(nextMuted);
  });

  async function commitSeek(targetMs) {
    const roundedMs = Math.max(0, Math.round(Number(targetMs) || 0));
    const durationMs = currentSnapshot?.durationMs ?? 0;
    isSeeking = true;
    playbackCommandSeq += 1;
    updateSeekVisual(roundedMs, durationMs);
    try {
      showFeedback(null);
      const snap = await playbackSeek(roundedMs);
      isSeeking = false;
      renderPlaybackState(snap);
    } catch (err) {
      isSeeking = false;
      showFeedback(formatError(err));
      if (currentSnapshot) renderPlaybackState(currentSnapshot);
    }
  }

  function bindTimelineSlider(sliderEl) {
    if (!sliderEl) return;
    sliderEl.addEventListener("pointerdown", () => {
      if (!sliderEl.disabled) isSeeking = true;
    });
    sliderEl.addEventListener("input", () => {
      isSeeking = true;
      const val = Math.round(Number(sliderEl.value));
      updateSeekVisual(val, currentSnapshot?.durationMs ?? 0);
    });
    sliderEl.addEventListener("change", () => {
      const targetMs = Math.round(Number(sliderEl.value));
      commitSeek(targetMs);
    });
    sliderEl.addEventListener("pointercancel", () => {
      isSeeking = false;
      if (currentSnapshot) {
        updateSeekVisual(currentSnapshot.positionMs, currentSnapshot.durationMs ?? 0);
      }
    });
  }

  bindTimelineSlider(seekSlider);
  bindTimelineSlider(heroSeekSlider);

  timelineWrap.addEventListener("mousemove", (e) => {
    const dur = currentSnapshot?.durationMs ?? 0;
    if (!dur || seekSlider.disabled) {
      seekTooltip.hidden = true;
      return;
    }
    const rect = seekSlider.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    seekTooltip.textContent = formatTime(Math.round(ratio * dur));
    seekTooltip.style.left = `${(ratio * 100).toFixed(2)}%`;
    seekTooltip.hidden = false;
  });
  timelineWrap.addEventListener("mouseleave", () => {
    seekTooltip.hidden = true;
  });

  volumeSlider.addEventListener("pointerdown", () => {
    isAdjustingVolume = true;
  });
  volumeSlider.addEventListener("input", () => {
    const volume = Number(volumeSlider.value) / 100;
    applyVolumeChange(volume);
  });
  volumeSlider.addEventListener("change", () => {
    isAdjustingVolume = false;
    const volume = Number(volumeSlider.value) / 100;
    applyVolumeChange(volume);
  });
  volumeSlider.addEventListener("pointerup", () => {
    isAdjustingVolume = false;
    if (currentSnapshot && !isVolumeSyncInFlight) {
      renderVolumeControls(currentSnapshot);
    }
  });
  volumeSlider.addEventListener("pointercancel", () => {
    isAdjustingVolume = false;
    if (currentSnapshot && !isVolumeSyncInFlight) {
      renderVolumeControls(currentSnapshot);
    }
  });

  document.addEventListener("keydown", (e) => {
    const tag = document.activeElement?.tagName;
    const isTyping =
      tag === "INPUT" ||
      tag === "TEXTAREA" ||
      tag === "SELECT" ||
      document.activeElement?.isContentEditable;

    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      navigateTo("home");
      homeSearchInput.focus();
      homeSearchInput.select();
      return;
    }

    if (e.key === "Escape") {
      if (playlistContextMenu && !playlistContextMenu.hidden) closePlaylistContextMenu();
      else if (playlistAddSongsModal && !playlistAddSongsModal.hidden) closePlaylistAddSongsModal();
      else if (playlistCustomizeModal && !playlistCustomizeModal.hidden) closePlaylistCustomizeModal();
      else if (playlistDeleteModal && !playlistDeleteModal.hidden) closePlaylistDeleteModal();
      else if (playlistNameModal && !playlistNameModal.hidden) closePlaylistNameModal();
      else if (deleteConfirmModal && !deleteConfirmModal.hidden) closeDeleteConfirmationModal();
      else if (!importModal.hidden) closeImportModal();
      else if (!addMusicModal.hidden) addMusicModal.hidden = true;
      else if (!notificationsPopover.hidden) {
        notificationsPopover.hidden = true;
        btnNotifications.setAttribute("aria-expanded", "false");
      }
      else if (!homeSearchResults.hidden) homeSearchResults.hidden = true;
      else if (activeDockPanel) renderDockPanel(null);
      else if (isLibraryDeletionMode && !views.library.hidden) exitLibraryDeletionMode();
      return;
    }

    if (isTyping) return;

    if (
      (e.ctrlKey || e.metaKey) &&
      e.key.toLowerCase() === "a" &&
      !views.library.hidden &&
      isLibraryDeletionMode
    ) {
      e.preventDefault();
      const visibleTracks = getFilteredAndSortedTracks();
      for (const t of visibleTracks) selectedTrackIds.add(t.id);
      if (visibleTracks.length > 0) {
        lastSelectedAnchorId = visibleTracks[visibleTracks.length - 1].id;
      }
      updateLibrarySelectionUI();
      return;
    }

    if (
      e.key === "Delete" &&
      !views.library.hidden &&
      isLibraryDeletionMode &&
      selectedTrackIds.size > 0 &&
      deleteConfirmModal?.hidden
    ) {
      e.preventDefault();
      const selected = tracks.filter((t) => selectedTrackIds.has(t.id));
      openDeleteConfirmationModal(selected);
      return;
    }

    if (e.code === "Space") {
      e.preventDefault();
      togglePrimaryPlayback();
    } else if (e.key === "ArrowLeft" && currentSnapshot?.filePath) {
      e.preventDefault();
      runPlaybackAction(playbackPrevious);
    } else if (e.key === "ArrowRight" && currentSnapshot?.filePath) {
      e.preventDefault();
      runPlaybackAction(playbackNext);
    }
  });

  unlisteners.push(await onPlaybackStateChanged(handlePlaybackStateEvent));
  unlisteners.push(
    await onPlaybackQueueChanged((queueState) => {
      renderQueueDockState(queueState);
    }),
  );
  unlisteners.push(
    await onFavoritesChanged(() => {
      refreshFavorites();
    }),
  );
  unlisteners.push(
    await onAudioProcessingChanged((engineState) => {
      latestAudioEngineState = engineState;
    }),
  );
  unlisteners.push(
    await onAirStatusChanged((status) => {
      applyAirRuntimeStatus(status);
    }),
  );
  unlisteners.push(
    await onAirShortcutPressed(async () => {
      if (isShortcutDetectionActive) return;
      airSessionGen += 1;
      const mySession = airSessionGen;
      isShortcutDetectionActive = true;
      updateAirLiveIndicator(airRuntimeStatus);
      console.log(`[AURELIS AIR ${new Date().toISOString()}] shortcut-pressed (session=${mySession})`);
      try {
        const updated = await airSetDetectionActive(true);
        if (mySession !== airSessionGen || !isShortcutDetectionActive) return;
        airRuntimeStatus = updated;
      } catch {
        // Ignore
      }
      if (mySession !== airSessionGen || !isShortcutDetectionActive) return;
      renderSettingsAndAirUI();
      if (airRuntimeStatus) {
        renderAirTelemetry(airRuntimeStatus);
      }
      syncWebcamLifecycle(airRuntimeStatus, mySession);
      if (airTelHand) {
        airTelHand.textContent = "Detecting Hand — Hold key";
      }
    }),
  );
  unlisteners.push(
    await onAirShortcutReleased(async () => {
      if (!isShortcutDetectionActive) return;
      airSessionGen += 1;
      isShortcutDetectionActive = false;
      webcamTracker.stop();
      webcamActiveSession = false;
      activeWebcamId = "";
      latestRawLandmarks = null;
      console.log(`[AURELIS AIR ${new Date().toISOString()}] shortcut-released (session=${airSessionGen})`);
      try {
        const updated = await airSetDetectionActive(false);
        airRuntimeStatus = updated;
      } catch {
        // Ignore
      }
      renderSettingsAndAirUI();
      if (airRuntimeStatus) {
        renderAirTelemetry(airRuntimeStatus);
      }
      syncWebcamLifecycle(airRuntimeStatus, airSessionGen);
      if (airTelHand) {
        airTelHand.textContent = "Standby (Hold shortcut to detect)";
      }
    }),
  );

  // Safety: on window blur / focus loss, stop shortcut detection immediately
  window.addEventListener("blur", async () => {
    if (isShortcutDetectionActive) {
      isShortcutDetectionActive = false;
      try {
        const updated = await airSetDetectionActive(false);
        airRuntimeStatus = updated;
      } catch {
        // Ignore
      }
      renderSettingsAndAirUI();
      if (airRuntimeStatus) {
        renderAirTelemetry(airRuntimeStatus);
      }
      syncWebcamLifecycle(airRuntimeStatus);
      if (airTelHand) {
        airTelHand.textContent = "Standby (Hold shortcut to detect)";
      }
    }
  });
  unlisteners.push(
    await onLibraryScanProgress((progress) => {
      scanBanner.hidden = false;
      scanStatusDetail.textContent = `${progress.processed}/${progress.discovered} files (${progress.errors} errors)`;
    }),
  );
  unlisteners.push(
    await onLibraryScanCompleted(async (summary) => {
      scanBanner.hidden = true;
      await refreshLibrary();
      if (summary.candidates.length > 0) {
        openImportModal(summary.candidates);
      } else {
        pushNotification(
          `Scan finished: ${summary.discovered} file(s) checked, ${summary.errorCount} error(s).`,
        );
        if (summary.errorCount > 0) {
          showFeedback(
            `Scan completed with ${summary.errorCount} unreadable/unsupported file(s).`,
          );
        }
      }
    }),
  );

  unlisteners.push(
    await onLibraryChanged(async (payload) => {
      await refreshLibrary(false);
      const activeQuery = homeSearchInput.value.trim();
      if (activeQuery && (!homeSearchResults.hidden || homeSearchResults.children.length > 0)) {
        await executeHomeSearch(activeQuery, !homeSearchResults.hidden);
      }
      if (payload?.reason !== "user-delete") {
        const missingCount = payload?.missingTrackIds?.length ?? 0;
        const restoredCount = payload?.restoredTrackIds?.length ?? 0;
        if (missingCount > 0) {
          pushNotification(
            `Library synced: ${missingCount} missing ${missingCount === 1 ? "track" : "tracks"} hidden.`,
          );
        }
        if (restoredCount > 0) {
          pushNotification(
            `Library synced: ${restoredCount} ${restoredCount === 1 ? "track" : "tracks"} restored.`,
          );
        }
      }
    }),
  );

  initHeroWaveform();
  renderNotifications();
  loadingEl.hidden = false;
  // --- First-Launch Identity Onboarding Screen ---
  const welcomeScreen = document.getElementById("aurelis-welcome-screen");
  const firstLaunchNameInput = document.getElementById("first-launch-name-input");
  const btnFirstLaunchConfirm = document.getElementById("btn-first-launch-confirm");
  const welcomeNameError = document.getElementById("welcome-name-error");

  function checkFirstLaunchIdentity(defaultName) {
    if (!welcomeScreen) return;
    const isFirstTime = !appSettings?.displayName && !window.localStorage?.getItem("aurelis.onboardingDone");
    if (isFirstTime) {
      if (firstLaunchNameInput) {
        firstLaunchNameInput.value = defaultName && defaultName !== "Listener" ? defaultName : "";
      }
      if (btnFirstLaunchConfirm) {
        btnFirstLaunchConfirm.disabled = !(firstLaunchNameInput?.value?.trim().length > 0);
      }
      if (welcomeNameError) welcomeNameError.hidden = true;
      welcomeScreen.hidden = false;
      requestAnimationFrame(() => firstLaunchNameInput?.focus());
    }
  }

  firstLaunchNameInput?.addEventListener("input", () => {
    const valid = firstLaunchNameInput.value.trim().length > 0;
    if (btnFirstLaunchConfirm) btnFirstLaunchConfirm.disabled = !valid;
    if (welcomeNameError && valid) welcomeNameError.hidden = true;
  });

  btnFirstLaunchConfirm?.addEventListener("click", async () => {
    const rawVal = firstLaunchNameInput?.value?.trim();
    if (!rawVal) {
      if (welcomeNameError) welcomeNameError.hidden = false;
      firstLaunchNameInput?.focus();
      return;
    }
    try {
      await saveAppSettingsPatch({ displayName: rawVal });
      window.localStorage?.setItem("aurelis.onboardingDone", "true");
      window.localStorage?.setItem("aurelis.userName", rawVal);
      if (greetingText) {
        const tod = getTimeOfDayGreeting();
        greetingText.textContent = `${tod}, ${rawVal}.`;
      }
      pushNotification(`Welcome to AURELIS, ${rawVal}.`);
      welcomeScreen.hidden = true;
    } catch (err) {
      showFeedback(formatError(err));
    }
  });

  // Coordinate startup readiness and smooth transition from fluted-glass screen
  async function performStartupSequence() {
    const startupStartTime = Date.now();
    function logStage(stage, status, detail = "") {
      const ts = new Date().toISOString();
      const prefix = `[AURELIS Startup ${ts}] ${stage}: ${status.toUpperCase()}`;
      if (status === "failed") {
        console.error(`${prefix} - ${detail}`);
      } else {
        console.log(detail ? `${prefix} - ${detail}` : prefix);
      }
    }

    logStage("lifecycle", "started", "Beginning AURELIS frontend startup sequence");
    if (startupError) startupError.hidden = true;
    if (startupIndicator) startupIndicator.hidden = false;
    if (startupStatus) startupStatus.textContent = "Connecting to AURELIS audio engine & library...";

    try {
      // 1. Resolve user identity and dynamic greeting
      logStage("identity", "started", "Resolving listener identity greeting");
      const idStart = performance.now();
      let userGreetingName = "Listener";
      try {
        const resolved = await systemGetUserGreeting();
        if (resolved && resolved.trim()) {
          userGreetingName = resolved.trim();
        }
      } catch (err) {
        // Fall back to stored or neutral greeting name cleanly
        const local = window.localStorage?.getItem("aurelis.userName");
        if (local && local.trim()) userGreetingName = local.trim();
        logStage("identity", "degraded", `Fallback greeting used: ${err?.message || err}`);
      }
      logStage("identity", "completed", `Listener greeting '${userGreetingName}' resolved in ${(performance.now() - idStart).toFixed(1)}ms`);

      if (greetingText) {
        const tod = getTimeOfDayGreeting();
        greetingText.textContent = `${tod}, ${userGreetingName}.`;
      }

      // 2. Load essential SQLite settings & Reduced Motion configuration
      logStage("settings", "started", "Retrieving app preferences from SQLite database");
      const settingsStart = performance.now();
      if (startupStatus) startupStatus.textContent = "Loading audio preferences & settings...";
      appSettings = await settingsGet();
      document.documentElement.dataset.reducedMotion = String(Boolean(appSettings.reducedMotion));
      logStage("settings", "completed", `Settings loaded in ${(performance.now() - settingsStart).toFixed(1)}ms (schema v${appSettings.schemaVersion})`);

      // 3. Initialize AIR status
      logStage("air", "started", "Connecting to AURELIS AIR service");
      const airStart = performance.now();
      try {
        airRuntimeStatus = await airGetStatus();
        if (airRuntimeStatus?.active && airRuntimeStatus?.activeMode === "webcam") {
          warmAirWebcamSystem(airRuntimeStatus.settings?.preferredWebcamId).catch(() => { });
        }
        logStage("air", "completed", `AIR initialized in ${(performance.now() - airStart).toFixed(1)}ms (mode: ${airRuntimeStatus?.activeMode})`);
      } catch (err) {
        logStage("air", "degraded", `Non-fatal AIR init: ${err?.message || err}`);
      }
      renderSettingsAndAirUI();

      // 4. Load library tracks and active playback engine state
      logStage("library", "started", "Loading music library tracks and registered folders");
      const libStart = performance.now();
      if (startupStatus) startupStatus.textContent = "Preparing your listening space...";
      await refreshLibrary();
      logStage("library", "completed", `Library loaded in ${(performance.now() - libStart).toFixed(1)}ms (${tracks.length} tracks, ${folders.length} folders)`);

      logStage("playback", "started", "Retrieving initial audio engine playback state");
      const pbStart = performance.now();
      const initialPlayback = await playbackGetState();
      renderPlaybackState(initialPlayback);
      logStage("playback", "completed", `Playback state retrieved in ${(performance.now() - pbStart).toFixed(1)}ms (status: ${initialPlayback.status})`);

      // 5. Navigate to Home view
      navigateTo("home", false);

      // 6. Transition smoothly out of startup loading screen into AURELIS (minimum duration respected)
      const elapsed = Date.now() - startupStartTime;
      const minDuration = 3200; // 3.85 seconds minimum to experience the cinematic atmosphere
      const remaining = Math.max(0, minDuration - elapsed);
      logStage("transition", "started", `Holding splash for remaining ${remaining}ms (elapsed: ${elapsed}ms, min: ${minDuration}ms)`);

      window.setTimeout(() => {
        if (aurelisStartup) {
          aurelisStartup.classList.add("is-hidden");
          window.setTimeout(() => {
            aurelisStartup.hidden = true;
            logStage("transition", "completed", "Startup screen dismissed into main application");

            // Prompt for first-launch listener identity if not yet configured
            checkFirstLaunchIdentity(userGreetingName);
          }, 880);
        }
      }, remaining);
    } catch (err) {
      logStage("lifecycle", "failed", err?.message || String(err));
      console.error("Startup sequence failed:", err);
      if (startupIndicator) startupIndicator.hidden = true;
      if (startupStatus) startupStatus.textContent = "Initialisation halted.";
      if (startupError) startupError.hidden = false;
      if (startupErrorText) {
        startupErrorText.textContent = `Unable to ready audio services: ${err?.message || err}`;
      }
    }
  }

  btnStartupRetry?.addEventListener("click", () => {
    performStartupSequence();
  });

  await performStartupSequence();

  window.addEventListener("beforeunload", () => {
    syncPolling("stopped");
    webcamTracker.dispose();
    if (phoneQrCountdownTimer) {
      window.clearInterval(phoneQrCountdownTimer);
      phoneQrCountdownTimer = null;
    }
    for (const unlisten of unlisteners) {
      if (typeof unlisten === "function") unlisten();
    }
  });
}

window.addEventListener("error", (e) => {
  console.error("Unhandled window error:", e.message, e.filename, e.lineno);
});

window.addEventListener("unhandledrejection", (e) => {
  console.error("Unhandled promise rejection:", formatError(e.reason));
});

function startApp() {
  initApp().catch((err) => {
    console.error("Application initialization failed:", err);
  });
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", startApp);
} else {
  startApp();
}
