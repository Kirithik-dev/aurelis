import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";

const root = path.resolve(import.meta.dirname, "..");

// 1. ES module syntax validation for frontend scripts
for (const rel of ["frontend/src/app.js", "frontend/src/services/tauri.js"]) {
  const code = fs.readFileSync(path.join(root, rel), "utf8");
  new vm.SourceTextModule(code);
  console.log(`Syntax OK: ${rel}`);
}

// 2. Verify deferred AIR frontend files & assets are removed
for (const removed of [
  "frontend/air-companion.html",
  "frontend/src/air-tracker.js",
  "frontend/src/air-companion.js",
  "frontend/assets/vendor/mediapipe",
]) {
  assert.equal(fs.existsSync(path.join(root, removed)), false, `Expected removed: ${removed}`);
}

// 3. Verify index.html has authoritative Welcome & Delete AURELIS Data screens, and no obsolete/uninstall modals
const html = fs.readFileSync(path.join(root, "frontend/index.html"), "utf8");
assert.ok(html.includes('id="aurelis-welcome-screen"'), "Missing welcome screen");
assert.ok(html.includes('id="aurelis-reset-screen"'), "Missing Delete AURELIS Data screen");
assert.ok(html.includes('Remove from Library'), "Missing non-destructive removal modal text");
assert.equal(html.includes('id="farewell-uninstall-modal"'), false, "Obsolete farewell modal still present");
assert.equal(html.includes('id="settings-air-card"'), false, "AIR settings card still present");

// 4. Verify tauri.js bridge exposes reset & non-destructive delete, and no AIR or in-app uninstall commands
const tauriJs = fs.readFileSync(path.join(root, "frontend/src/services/tauri.js"), "utf8");
assert.ok(tauriJs.includes("system_reset_app_data"), "Missing system_reset_app_data");
assert.equal(tauriJs.includes("system_uninstall_app"), false, "Dead system_uninstall_app wrapper must be removed from tauri.js");
assert.equal(tauriJs.includes("systemUninstallApp"), false, "Dead systemUninstallApp export must be removed from tauri.js");
assert.ok(tauriJs.includes("library_delete_tracks"), "Missing library_delete_tracks");
assert.equal(/export async function (air|onAir)/.test(tauriJs), false, "AIR exports still in tauri.js");

// 5. Verify app.js uses SQLite-backed displayName for onboarding and non-destructive removal text
const appJs = fs.readFileSync(path.join(root, "frontend/src/app.js"), "utf8");
assert.ok(appJs.includes("function isOnboardingRequired"), "Missing isOnboardingRequired");
assert.equal(appJs.includes('localStorage?.getItem("aurelis.onboardingDone")'), false, "Onboarding still relies on localStorage");
assert.equal(appJs.includes("systemGetUserGreeting("), false, "Startup must not fall back to systemGetUserGreeting during onboarding");
assert.ok(appJs.includes('const userGreetingName = needsOnboarding ? "Listener" : appSettings.displayName.trim()'), "Missing strict Listener fallback when onboarding is required");
assert.ok(appJs.includes("original audio file will remain untouched"), "Missing non-destructive track removal text");

// 6. Verify Delete AURELIS Data reset flow is intact and in-app Uninstall AURELIS UI is completely removed
assert.ok(html.includes('id="btn-reset-app-data"'), "Missing Delete AURELIS Data button");
assert.ok(html.includes('id="aurelis-reset-screen"'), "Missing Delete AURELIS Data confirmation screen");
assert.ok(html.includes("A fresh beginning."), "Missing reset confirmation heading");
assert.ok(html.includes('id="btn-reset-confirm"'), "Missing Delete App Data confirm button");
assert.ok(html.includes(">Delete App Data</button>"), "Reset confirm button must be labelled Delete App Data");
assert.ok(html.includes('id="reset-error"'), "Missing reset error alert element");

assert.equal(html.includes('id="btn-uninstall-aurelis"'), false, "Uninstall AURELIS button must be removed from Settings");
assert.equal(html.includes('id="aurelis-uninstall-screen"'), false, "Uninstall AURELIS confirmation screen must be removed");
assert.equal(html.includes('id="btn-uninstall-delete"'), false, "Uninstall AURELIS confirm button must be removed");
assert.equal(appJs.includes("systemUninstallApp"), false, "Dead systemUninstallApp reference must be removed from app.js");
assert.equal(appJs.includes("btn-uninstall-aurelis"), false, "Dead btn-uninstall-aurelis reference must be removed from app.js");

const resetHandlerMatch = appJs.match(/btnResetConfirm\?\.addEventListener\("click",[\s\S]*?\n  \}\);/);
assert.ok(resetHandlerMatch, "Missing btnResetConfirm click handler");
assert.ok(resetHandlerMatch[0].includes("systemResetAppData()"), "btnResetConfirm must call systemResetAppData()");

// 7. Verify library track-row CSS prevents metadata/duration/action-button overlap
const layoutCss = fs.readFileSync(path.join(root, "frontend/styles/layout.css"), "utf8");
const trackRowGridMatch = layoutCss.match(/\.track-list-header,\s*\.track-row\s*\{[^}]*grid-template-columns:\s*([^;]+);/);
assert.ok(trackRowGridMatch, "Missing .track-list-header, .track-row grid-template-columns");
assert.ok(trackRowGridMatch[1].includes("minmax(0,"), "Track row text columns must use minmax(0, ...) for truncation");
const actionsColWidth = Number(trackRowGridMatch[1].trim().split(/\s+/).pop().replace("px", ""));
assert.ok(actionsColWidth >= 112, `Track row actions column (${actionsColWidth}px) must be >= 112px to fit 3 buttons without overlapping duration`);
assert.match(layoutCss, /\.track-cell-text\s*\{[^}]*min-width:\s*0;[^}]*text-overflow:\s*ellipsis;/s, ".track-cell-text must have min-width: 0 and ellipsis");
assert.match(layoutCss, /\.track-row-actions\s*\{[^}]*flex-shrink:\s*0;/s, ".track-row-actions must have flex-shrink: 0");
assert.equal(appJs.includes('className = "playlist-track-cell playlist-track-cell--album"'), false, "Unwanted Mix/album metadata column must not be created in playlist track rows");
assert.ok(appJs.includes('.forEach((element) => element.remove())'), "syncPlaylistDetailTrackRow must defensively remove any stale album cell");
assert.equal(layoutCss.includes(".playlist-track-cell--album"), false, "Obsolete .playlist-track-cell--album CSS must be removed");
assert.ok(appJs.includes("playlist-track-row--has-plays"), "Playlist row must toggle --has-plays so hidden playsEl never shifts grid columns");
const playlistCols = [...layoutCss.matchAll(/\.playlist-track-row(?:--custom)?(?:\.playlist-track-row--has-plays)?\s*\{[^}]*grid-template-columns:\s*([^;]+);/g)];
assert.ok(playlistCols.length >= 4, "Expected desktop and responsive .playlist-track-row grid definitions");
for (const m of playlistCols) {
  const parts = m[1].trim().split(/\s+/);
  const actionsCol = m[0].includes("--custom") ? parts[parts.length - 2] : parts[parts.length - 1];
  const widthPx = Number(actionsCol.replace("px", ""));
  assert.ok(widthPx >= 104, `Playlist track-row actions column (${widthPx}px) must be >= 104px`);
}

console.log("All Stage 6 frontend regression checks passed.");
