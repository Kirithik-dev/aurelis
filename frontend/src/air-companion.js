const STORAGE_KEY = "aurelis_air_phone_session_v1";
const MEDIAPIPE_BASE = "/assets/vendor/mediapipe";

const statusPill = document.getElementById("status-pill");
const statusCopy = document.getElementById("status-copy");
const pairCard = document.getElementById("pair-card");
const pairCodeInput = document.getElementById("pair-code-input");
const btnPair = document.getElementById("btn-pair");
const btnReconnect = document.getElementById("btn-reconnect");
const cameraCard = document.getElementById("camera-card");
const videoEl = document.getElementById("phone-video");
const canvasEl = document.getElementById("phone-canvas");
const gestureFeedback = document.getElementById("gesture-feedback");
const pairedNameEl = document.getElementById("paired-name");
const btnStartCamera = document.getElementById("btn-start-camera");
const btnDisconnect = document.getElementById("btn-disconnect");

let session = loadSession();
let seq = 1;
let handLandmarker = null;
let stream = null;
let tracking = false;
let rafId = null;
let pollTimer = null;
let isHostDetectionActive = false;

// Minimal on-device gesture recognizer transmitting ONLY recognized events over HTTPS.
const recognizer = {
  state: "hand_lost",
  enteredMs: 0,
  cooldownUntilMs: 0,
  curlSeenMs: null,
  fistFiredUntilMs: 0,
  anchorY: 0.5,
  smoothedY: 0.5,
  anchorVol: 0.5,
  lastVol: 0.5,
  lastSentVolMs: 0,
};

function loadSession() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

function saveSession(next) {
  session = next;
  if (next) localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  else localStorage.removeItem(STORAGE_KEY);
}

function setStatus(badge, text) {
  statusPill.textContent = badge;
  statusCopy.textContent = text;
}

const urlParams = new URLSearchParams(window.location.search);
if (urlParams.get("code")) {
  pairCodeInput.value = urlParams.get("code");
}

if (session?.deviceId && session?.sessionToken) {
  btnReconnect.hidden = false;
}

async function doPair() {
  const code = pairCodeInput.value.trim();
  if (!code) {
    setStatus("Missing Code", "Enter or scan the QR pairing code shown in AURELIS Settings.");
    return;
  }
  btnPair.disabled = true;
  try {
    const deviceLabel = /iPhone|iPad/i.test(navigator.userAgent)
      ? "iPhone Companion"
      : /Android/i.test(navigator.userAgent)
        ? "Android Companion"
        : "Mobile Browser Companion";
    const resp = await fetch("/api/air/pair", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ pairingCode: code, deviceName: deviceLabel }),
    });
    const data = await resp.json();
    if (!resp.ok) throw new Error(data.error || "Pairing rejected");
    seq = 1;
    saveSession({ deviceId: data.deviceId, sessionToken: data.sessionToken, deviceName: data.deviceName });
    enterPairedUI();
  } catch (err) {
    setStatus("Pairing Failed", err.message);
  } finally {
    btnPair.disabled = false;
  }
}

async function doReconnect() {
  if (!session?.deviceId || !session?.sessionToken) return;
  try {
    const resp = await fetch("/api/air/reconnect", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${session.sessionToken}`,
        "X-Aurelis-Device-Id": session.deviceId,
      },
      body: "{}",
    });
    const data = await resp.json();
    if (!resp.ok) throw new Error(data.error || "Reconnect denied");
    seq = Number(data.nextSeq) || 2;
    enterPairedUI();
  } catch (err) {
    setStatus("Reconnect Failed", `${err.message} Scan a fresh QR code in Settings.`);
  }
}

function enterPairedUI() {
  pairCard.hidden = true;
  cameraCard.hidden = false;
  pairedNameEl.textContent = session?.deviceName || "Paired Phone";
  setStatus("Paired", "Push-to-detect active. Hold Left Ctrl on desktop to stream.");
  startStatusPolling();
}

function startStatusPolling() {
  if (pollTimer) clearInterval(pollTimer);
  let pollInFlight = false;
  pollTimer = setInterval(async () => {
    if (!session?.deviceId || !session?.sessionToken || pollInFlight) return;
    pollInFlight = true;
    try {
      const resp = await fetch("/api/air/poll-status", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${session.sessionToken}`,
          "X-Aurelis-Device-Id": session.deviceId,
        },
      });
      if (resp.ok) {
        const data = await resp.json();
        const active = Boolean(data.active || data.detectionActive);
        if (active !== isHostDetectionActive) {
          isHostDetectionActive = active;
          if (active) {
            setStatus("Streaming (Key Held)", "Tracking hand landmarks...");
            if (!tracking) startCamera();
          } else {
            setStatus("Standby (Key Released)", "Waiting for shortcut key on desktop.");
            if (tracking) stopCamera();
          }
        }
      }
    } catch {
      // Ignore network hiccup during poll
    } finally {
      pollInFlight = false;
    }
  }, 120);
}

async function sendPhoneEvent(payload) {
  if (!session?.deviceId || !session?.sessionToken) return;
  const currentSeq = seq++;
  const resp = await fetch("/api/air/gesture", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${session.sessionToken}`,
      "X-Aurelis-Device-Id": session.deviceId,
    },
    body: JSON.stringify({ ...payload, seq: currentSeq }),
  });
  if (resp.status === 401) {
    stopCamera();
    setStatus("Unauthorized", "Device credentials revoked or forgotten on desktop.");
  }
}

function dist(a, b) {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

function processHandOnPhone(landmarks, now) {
  if (!landmarks || landmarks.length !== 21) {
    recognizer.state = "hand_lost";
    gestureFeedback.textContent = "Hand: Not detected";
    return;
  }
  const lm = landmarks;
  const palm = dist(lm[0], lm[9]);
  if (palm < 0.055) return;

  if (now < recognizer.cooldownUntilMs) return;
  if (recognizer.state === "hand_lost") {
    recognizer.state = "neutral";
    recognizer.enteredMs = now;
  }

  const pinchDist = dist(lm[4], lm[8]) / palm;
  const curled = [
    [5, 8],
    [9, 12],
    [13, 16],
    [17, 20],
  ].filter(([mcp, tip]) => dist(lm[0], lm[tip]) <= dist(lm[0], lm[mcp]) * 1.22).length;
  const tightFist = curled === 4 && dist(lm[4], lm[9]) / palm < 0.72;
  const rawY = (lm[4].y + lm[8].y) * 0.5;

  if (recognizer.state === "pinch_active") {
    if (pinchDist > 0.52) {
      recognizer.state = "cooldown";
      recognizer.cooldownUntilMs = now + 450;
      return;
    }
    recognizer.smoothedY = recognizer.smoothedY * 0.68 + rawY * 0.32;
    const dy = recognizer.anchorY - recognizer.smoothedY;
    if (Math.abs(dy) > 0.025 && now - recognizer.lastSentVolMs >= 90) {
      const nextVol = Math.max(0, Math.min(1, recognizer.anchorVol + dy / 0.32));
      if (Math.abs(nextVol - recognizer.lastVol) >= 0.02) {
        recognizer.lastVol = nextVol;
        recognizer.lastSentVolMs = now;
        gestureFeedback.textContent = `Volume: ${Math.round(nextVol * 100)}%`;
        sendPhoneEvent({ action: "set_volume", volume: nextVol, handDetected: true, state: "pinch_active" });
      }
    }
    return;
  }

  if (pinchDist <= 0.38 && !tightFist) {
    recognizer.state = "pinch_active";
    recognizer.anchorY = rawY;
    recognizer.smoothedY = rawY;
    recognizer.anchorVol = recognizer.lastVol;
    gestureFeedback.textContent = "Pinch Active (Volume)";
  } else {
    gestureFeedback.textContent = "Hand: Ready (Pinch for Volume)";
  }
}

async function startCamera() {
  if (!navigator.mediaDevices?.getUserMedia) {
    setStatus("HTTPS Required", "Camera access requires an HTTPS secure context on your phone browser.");
    return;
  }
  btnStartCamera.disabled = true;
  try {
    if (!handLandmarker) {
      setStatus("Loading Model", "Loading local MediaPipe hand tracker...");
      const mod = await import(`${MEDIAPIPE_BASE}/vision_bundle.mjs`);
      const fileset = await mod.FilesetResolver.forVisionTasks(`${MEDIAPIPE_BASE}/wasm`);
      handLandmarker = await mod.HandLandmarker.createFromOptions(fileset, {
        baseOptions: { modelAssetPath: `${MEDIAPIPE_BASE}/models/hand_landmarker.task` },
        runningMode: "VIDEO",
        numHands: 1,
      });
    }
    stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: "user", width: { ideal: 480 }, height: { ideal: 360 } },
      audio: false,
    });
    videoEl.srcObject = stream;
    await videoEl.play();
    tracking = true;
    setStatus("Tracking Active", "Sending gesture events locally over HTTPS.");

    let lastInfer = 0;
    const loop = () => {
      if (!tracking) return;
      const now = performance.now();
      if (now - lastInfer >= 80 && videoEl.readyState >= 2) {
        lastInfer = now;
        const res = handLandmarker.detectForVideo(videoEl, now);
        processHandOnPhone(res?.landmarks?.[0] ?? null, now);
      }
      rafId = window.requestAnimationFrame(loop);
    };
    rafId = window.requestAnimationFrame(loop);
  } catch (err) {
    setStatus("Camera Error", err.message || "Camera permission denied.");
    btnStartCamera.disabled = false;
  }
}

function stopCamera() {
  tracking = false;
  if (rafId !== null) window.cancelAnimationFrame(rafId);
  rafId = null;
  if (stream) {
    for (const t of stream.getTracks()) t.stop();
    stream = null;
  }
  videoEl.srcObject = null;
  btnStartCamera.disabled = false;
}

btnPair.addEventListener("click", doPair);
btnReconnect.addEventListener("click", doReconnect);
btnStartCamera.addEventListener("click", startCamera);
btnDisconnect.addEventListener("click", async () => {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
  stopCamera();
  if (session?.deviceId && session?.sessionToken) {
    try {
      await fetch("/api/air/disconnect", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${session.sessionToken}`,
          "X-Aurelis-Device-Id": session.deviceId,
        },
        body: JSON.stringify({ seq: seq++ }),
      });
    } catch {
      // Ignore offline disconnect failure
    }
  }
  cameraCard.hidden = true;
  pairCard.hidden = false;
  btnReconnect.hidden = !session;
  setStatus("Disconnected", "Camera released.");
});
