/**
 * Local MediaPipe Hand Landmarker webcam controller for AURELIS AIR.
 * Zero CDN calls, zero raw frame storage or network transmission.
 */

const MEDIAPIPE_BASE = "./assets/vendor/mediapipe";
const HAND_CONNECTIONS = [
  [0, 1], [1, 2], [2, 3], [3, 4],
  [0, 5], [5, 6], [6, 7], [7, 8],
  [5, 9], [9, 10], [10, 11], [11, 12],
  [9, 13], [13, 14], [14, 15], [15, 16],
  [13, 17], [17, 18], [18, 19], [19, 20],
  [0, 17],
];

export function formatCameraError(err) {
  const name = err?.name || "";
  if (name === "NotAllowedError" || name === "PermissionDeniedError") {
    return "Camera permission was denied. Allow webcam access in Windows / app privacy settings to use AURELIS AIR.";
  }
  if (name === "NotFoundError" || name === "DevicesNotFoundError") {
    return "No webcam found. Connect a camera or switch to Phone Mode.";
  }
  if (name === "NotReadableError" || name === "TrackStartError") {
    return "Camera is currently in use by another application.";
  }
  if (name === "OverconstrainedError") {
    return "Selected camera could not be opened with its saved ID; pick an available camera below.";
  }
  return err?.message || "Unable to open webcam stream.";
}

export class AirWebcamTracker {
  constructor() {
    this.handLandmarker = null;
    this.modelLoadingPromise = null;
    this.stream = null;
    this.rafId = null;
    this.running = false;
    this.inFlightFrame = false;
    this.lastInferMs = 0;
    this.videoEl = null;
    this.canvasEl = null;
    this.onFrameLandmarks = null;
    this.onCameraProblem = null;
    this.onDeviceChange = null;
  }

  async ensureModelLoaded() {
    if (this.handLandmarker) return this.handLandmarker;
    if (this.modelLoadingPromise) return this.modelLoadingPromise;

    this.modelLoadingPromise = (async () => {
      try {
        const visionMod = await import("../assets/vendor/mediapipe/vision_bundle.mjs");
        const fileset = await visionMod.FilesetResolver.forVisionTasks(`${MEDIAPIPE_BASE}/wasm`);
        const landmarker = await visionMod.HandLandmarker.createFromOptions(fileset, {
          baseOptions: {
            modelAssetPath: `${MEDIAPIPE_BASE}/models/hand_landmarker.task`,
          },
          runningMode: "VIDEO",
          numHands: 1,
          minHandDetectionConfidence: 0.5,
          minHandPresenceConfidence: 0.5,
          minTrackingConfidence: 0.5,
        });
        this.handLandmarker = landmarker;
        return landmarker;
      } catch (err) {
        this.modelLoadingPromise = null;
        throw new Error(`MediaPipe model initialization failed: ${err?.message || err}`);
      }
    })();

    return this.modelLoadingPromise;
  }

  async checkPermissionAndDevices(preferredDeviceId = null) {
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error("Webcam capture API (getUserMedia) is unavailable in this WebView.");
    }
    // Probe camera permission and warm device handle with a timeout
    const probePromise = navigator.mediaDevices.getUserMedia({
      video: preferredDeviceId
        ? { deviceId: { exact: preferredDeviceId } }
        : { facingMode: "user" },
      audio: false,
    });
    const timeoutPromise = new Promise((_, reject) =>
      setTimeout(() => reject(new Error("Camera permission / device request timed out after 10s.")), 10000),
    );
    const probeStream = await Promise.race([probePromise, timeoutPromise]);
    // Stop the probe stream immediately so the hardware light turns off
    for (const t of probeStream.getTracks()) {
      try { t.stop(); } catch {}
    }
    return await this.listVideoDevices();
  }

  async listVideoDevices() {
    if (!navigator.mediaDevices?.enumerateDevices) return [];
    const list = await navigator.mediaDevices.enumerateDevices();
    return list
      .filter((d) => d.kind === "videoinput")
      .map((d, idx) => ({
        deviceId: d.deviceId,
        label: d.label || `Camera ${idx + 1}`,
      }));
  }

  async start({ videoEl, canvasEl, deviceId = null, sessionId = 0, isSessionValid = () => true, onFrameLandmarks, onCameraProblem, onDeviceChange }) {
    this.stop();
    this.aborted = false;
    this.activeSessionId = sessionId;
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error("Webcam capture API (getUserMedia) is unavailable in this WebView.");
    }

    await this.ensureModelLoaded();
    if (this.aborted || !isSessionValid()) return;

    const videoConstraint = deviceId
      ? { deviceId: { exact: deviceId }, width: { ideal: 640 }, height: { ideal: 480 }, frameRate: { ideal: 24, max: 30 } }
      : { facingMode: "user", width: { ideal: 640 }, height: { ideal: 480 }, frameRate: { ideal: 24, max: 30 } };

    const stream = await navigator.mediaDevices.getUserMedia({
      video: videoConstraint,
      audio: false,
    });

    if (this.aborted || !isSessionValid()) {
      for (const t of stream.getTracks()) {
        try { t.stop(); } catch {}
      }
      return;
    }
    this.stream = stream;

    this.videoEl = videoEl;
    this.canvasEl = canvasEl;
    this.onFrameLandmarks = onFrameLandmarks;
    this.onCameraProblem = onCameraProblem;

    const [videoTrack] = this.stream.getVideoTracks();
    if (videoTrack) {
      videoTrack.onended = () => {
        if (this.running) {
          this.stop();
          this.onCameraProblem?.("Webcam disconnected unexpectedly.");
        }
      };
    }

    if (onDeviceChange && navigator.mediaDevices) {
      this.onDeviceChange = async () => {
        const cams = await this.listVideoDevices().catch(() => []);
        onDeviceChange(cams);
      };
      navigator.mediaDevices.addEventListener("devicechange", this.onDeviceChange);
    }

    if (this.videoEl) {
      this.videoEl.srcObject = this.stream;
      await this.videoEl.play().catch(() => {});
      if (this.aborted || !isSessionValid()) {
        this.stop();
        return;
      }
    }

    this.running = true;
    this.lastInferMs = 0;

    const tick = async () => {
      if (!this.running || !this.videoEl || !isSessionValid()) return;
      const now = performance.now();
      // Cap local inference to ~14 FPS to keep desktop playback & CPU light.
      if (!this.inFlightFrame && now - this.lastInferMs >= 70 && this.videoEl.readyState >= 2) {
        this.lastInferMs = now;
        this.inFlightFrame = true;
        try {
          const result = this.handLandmarker.detectForVideo(this.videoEl, now);
          if (!this.running || !isSessionValid()) return;
          const hand = result?.landmarks?.[0] ?? null;
          const conf = result?.handednesses?.[0]?.[0]?.score ?? (hand ? 0.85 : 0);
          this.drawOverlay(hand);
          if (this.onFrameLandmarks && this.running && isSessionValid()) {
            await this.onFrameLandmarks({
              landmarks: hand ? hand.map((p) => ({ x: p.x, y: p.y, z: p.z })) : [],
              confidence: Number(conf) || 0,
              timestampMs: Math.round(now),
            });
          }
        } catch {
          // Skip transient frame hiccup without interrupting playback.
        } finally {
          this.inFlightFrame = false;
        }
      }
      if (this.running && isSessionValid()) {
        this.rafId = window.requestAnimationFrame(tick);
      }
    };

    this.rafId = window.requestAnimationFrame(tick);
  }

  drawOverlay(landmarks) {
    if (!this.canvasEl || !this.videoEl) return;
    const ctx = this.canvasEl.getContext("2d");
    if (!ctx) return;
    const w = this.canvasEl.width;
    const h = this.canvasEl.height;
    ctx.clearRect(0, 0, w, h);
    if (!landmarks || landmarks.length !== 21) return;

    ctx.strokeStyle = "rgba(232, 176, 136, 0.85)";
    ctx.lineWidth = 2;
    for (const [a, b] of HAND_CONNECTIONS) {
      const pa = landmarks[a];
      const pb = landmarks[b];
      ctx.beginPath();
      ctx.moveTo((1 - pa.x) * w, pa.y * h);
      ctx.lineTo((1 - pb.x) * w, pb.y * h);
      ctx.stroke();
    }

    ctx.fillStyle = "#E9DDD2";
    for (const pt of landmarks) {
      ctx.beginPath();
      ctx.arc((1 - pt.x) * w, pt.y * h, 3, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  stop() {
    this.aborted = true;
    this.running = false;
    this.inFlightFrame = false;
    if (this.rafId !== null) {
      window.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    if (this.onDeviceChange && navigator.mediaDevices) {
      navigator.mediaDevices.removeEventListener("devicechange", this.onDeviceChange);
      this.onDeviceChange = null;
    }
    if (this.stream) {
      for (const track of this.stream.getTracks()) {
        try {
          track.stop();
        } catch {
          // Ignore track stop errors
        }
      }
      this.stream = null;
    }
    if (this.videoEl) {
      this.videoEl.srcObject = null;
    }
    if (this.canvasEl) {
      const ctx = this.canvasEl.getContext("2d");
      ctx?.clearRect(0, 0, this.canvasEl.width, this.canvasEl.height);
    }
  }

  dispose() {
    this.stop();
    if (this.handLandmarker?.close) {
      try {
        this.handLandmarker.close();
      } catch {
        // Ignore dispose errors
      }
      this.handLandmarker = null;
    }
  }
}
