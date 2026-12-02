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

// 3. Verify index.html has authoritative Welcome & Delete AURELIS screens, and no duplicate/AIR modals
const html = fs.readFileSync(path.join(root, "frontend/index.html"), "utf8");
assert.ok(html.includes('id="aurelis-welcome-screen"'), "Missing welcome screen");
assert.ok(html.includes('id="aurelis-uninstall-screen"'), "Missing delete screen");
assert.ok(html.includes('Remove from Library'), "Missing non-destructive removal modal text");
assert.equal(html.includes('id="farewell-uninstall-modal"'), false, "Obsolete farewell modal still present");
assert.equal(html.includes('id="settings-air-card"'), false, "AIR settings card still present");

// 4. Verify tauri.js bridge exposes reset & non-destructive delete, and no AIR commands
const tauriJs = fs.readFileSync(path.join(root, "frontend/src/services/tauri.js"), "utf8");
assert.ok(tauriJs.includes("system_reset_app_data"), "Missing system_reset_app_data");
assert.ok(tauriJs.includes("library_delete_tracks"), "Missing library_delete_tracks");
assert.equal(/export async function (air|onAir)/.test(tauriJs), false, "AIR exports still in tauri.js");

// 5. Verify app.js uses SQLite-backed displayName for onboarding and non-destructive removal text
const appJs = fs.readFileSync(path.join(root, "frontend/src/app.js"), "utf8");
assert.ok(appJs.includes("function isOnboardingRequired"), "Missing isOnboardingRequired");
assert.equal(appJs.includes('localStorage?.getItem("aurelis.onboardingDone")'), false, "Onboarding still relies on localStorage");
assert.equal(appJs.includes("systemGetUserGreeting("), false, "Startup must not fall back to systemGetUserGreeting during onboarding");
assert.ok(appJs.includes('const userGreetingName = needsOnboarding ? "Listener" : appSettings.displayName.trim()'), "Missing strict Listener fallback when onboarding is required");
assert.ok(appJs.includes("original audio file will remain untouched"), "Missing non-destructive track removal text");

console.log("All Stage 6 frontend regression checks passed.");
