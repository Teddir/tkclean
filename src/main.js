const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const SETTINGS_STORAGE_KEY = "tkclean.settings.v2";
const RING_CIRCUMFERENCE = 2 * Math.PI * 20;

const params = new URLSearchParams(window.location.search);
const isHudMode = params.get("mode") === "hud";

const DEFAULT_SETTINGS = {
  lockKeyboard: true,
  lockTrackpadMouse: false,
  lockTouchDisplay: true,
  darkenScreens: true,
  screenOpacity: 0.94,
  preventDisplaySleep: true,
  autoUnlockSeconds: 60,
  holdToUnlockMs: 1500,
  allowEmergencyShortcut: true,
  allowQuickUnlockButton: true,
};

let currentSettings = loadSavedSettings();
let dismissedSummaryTimestamp = null;

function loadSavedSettings() {
  try {
    const raw = localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    const parsed = JSON.parse(raw);
    return {
      ...DEFAULT_SETTINGS,
      ...parsed,
    };
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

function saveSettings(settings) {
  try {
    localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota errors
  }
}

function formatDurationMs(ms) {
  const totalSecs = Math.max(0, Math.floor(ms / 1000));
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

function formatSecondsOneDecimal(ms) {
  return `${(Math.max(0, ms) / 1000).toFixed(1)}s`;
}

// ---------------------------------------------------------------------------
// Main Control Panel Logic
// ---------------------------------------------------------------------------

function initMainView() {
  document.body.classList.add("mode-main");
  const mainEl = document.getElementById("main-view");
  mainEl.classList.remove("hidden");

  const optKeyboard = document.getElementById("opt-keyboard");
  const optTrackpad = document.getElementById("opt-trackpad");
  const trackpadWarning = document.getElementById("trackpad-warning");
  const optTouch = document.getElementById("opt-touch");
  const optDarken = document.getElementById("opt-darken");
  const optOpacity = document.getElementById("opt-opacity");
  const opacityValue = document.getElementById("opacity-value");
  const opacitySwatch = document.getElementById("opacity-swatch");
  const dimnessControl = document.getElementById("dimness-control");
  const optAwake = document.getElementById("opt-awake");
  const autoUnlockPills = document.getElementById("auto-unlock-pills");
  const timerOffWarning = document.getElementById("timer-off-warning");
  const holdDurationPills = document.getElementById("hold-duration-pills");
  const optEmergency = document.getElementById("opt-emergency");
  const optQuickUnlock = document.getElementById("opt-quick-unlock");
  const quickUnlockRow = document.getElementById("quick-unlock-row");
  const quickUnlockSub = document.getElementById("quick-unlock-sub");
  const footerUnlockHint = document.getElementById("footer-unlock-hint");
  const startBtn = document.getElementById("start-cleaning-btn");
  const startBtnLabel = document.getElementById("start-btn-label");
  const grantAccessBtn = document.getElementById("grant-access-btn");
  const accessibilityPill = document.getElementById("accessibility-pill");
  const accessibilityPillLabel = document.getElementById("accessibility-pill-label");
  const permissionBanner = document.getElementById("permission-banner");
  const errorBanner = document.getElementById("error-banner");
  const errorBannerDesc = document.getElementById("error-banner-desc");
  const summaryBanner = document.getElementById("session-summary");
  const summaryDesc = document.getElementById("session-summary-desc");
  const dismissSummaryBtn = document.getElementById("dismiss-summary-btn");

  let isStarting = false;

  function syncControlsFromSettings() {
    optKeyboard.checked = currentSettings.lockKeyboard;
    optTrackpad.checked = currentSettings.lockTrackpadMouse;
    optTouch.checked = currentSettings.lockTouchDisplay;
    optDarken.checked = currentSettings.darkenScreens;
    optAwake.checked = currentSettings.preventDisplaySleep;
    optEmergency.checked = currentSettings.allowEmergencyShortcut;
    optQuickUnlock.checked = currentSettings.allowQuickUnlockButton;

    trackpadWarning.classList.toggle("hidden", !currentSettings.lockTrackpadMouse);
    timerOffWarning.classList.toggle("hidden", currentSettings.autoUnlockSeconds !== 0);

    // Clarify quick-unlock availability when trackpad is locked
    quickUnlockRow.classList.toggle("row--disabled", currentSettings.lockTrackpadMouse);
    quickUnlockSub.textContent = currentSettings.lockTrackpadMouse
      ? "Unavailable while Trackpad & Mouse lock is active"
      : "Show an Unlock button when Trackpad & Mouse is not locked";

    const pct = Math.round(currentSettings.screenOpacity * 100);
    optOpacity.value = String(pct);
    opacityValue.textContent = `${pct}%`;
    opacitySwatch.style.background = `rgba(0, 0, 0, ${currentSettings.screenOpacity.toFixed(2)})`;
    dimnessControl.classList.toggle("disabled", !currentSettings.darkenScreens);

    for (const btn of autoUnlockPills.querySelectorAll(".seg-btn")) {
      const secs = Number(btn.dataset.seconds);
      btn.classList.toggle("active", secs === currentSettings.autoUnlockSeconds);
    }

    for (const btn of holdDurationPills.querySelectorAll(".seg-btn")) {
      const ms = Number(btn.dataset.ms);
      btn.classList.toggle("active", ms === currentSettings.holdToUnlockMs);
    }

    const hints = [`Hold trackpad (${(currentSettings.holdToUnlockMs / 1000).toFixed(1)}s)`];
    if (!currentSettings.lockTrackpadMouse && currentSettings.allowQuickUnlockButton) {
      hints.push("Unlock button");
    }
    if (currentSettings.allowEmergencyShortcut) {
      hints.push("⌃⌥⌘U");
    }
    if (currentSettings.autoUnlockSeconds > 0) {
      const s = currentSettings.autoUnlockSeconds;
      hints.push(s >= 60 ? `${s / 60}m timer` : `${s}s timer`);
    }
    footerUnlockHint.textContent = `Unlock methods: ${hints.join(" · ")}`;
  }

  function ensureAtLeastOneInputLock(changedInput) {
    if (!optKeyboard.checked && !optTrackpad.checked && !optTouch.checked) {
      changedInput.checked = true;
    }
  }

  async function pushSettings() {
    currentSettings = {
      lockKeyboard: optKeyboard.checked,
      lockTrackpadMouse: optTrackpad.checked,
      lockTouchDisplay: optTouch.checked,
      darkenScreens: optDarken.checked,
      screenOpacity: Number(optOpacity.value) / 100,
      preventDisplaySleep: optAwake.checked,
      autoUnlockSeconds: currentSettings.autoUnlockSeconds,
      holdToUnlockMs: currentSettings.holdToUnlockMs,
      allowEmergencyShortcut: optEmergency.checked,
      allowQuickUnlockButton: optQuickUnlock.checked,
    };
    saveSettings(currentSettings);
    syncControlsFromSettings();
    try {
      await invoke("update_cleaning_settings", { settings: currentSettings });
    } catch {
      // Ignore while unlocked if command fails
    }
  }

  for (const checkbox of [optKeyboard, optTrackpad, optTouch]) {
    checkbox.addEventListener("change", () => {
      ensureAtLeastOneInputLock(checkbox);
      pushSettings();
    });
  }

  optDarken.addEventListener("change", pushSettings);
  optAwake.addEventListener("change", pushSettings);
  optEmergency.addEventListener("change", pushSettings);
  optQuickUnlock.addEventListener("change", pushSettings);

  optOpacity.addEventListener("input", () => {
    const pct = Number(optOpacity.value);
    opacityValue.textContent = `${pct}%`;
    opacitySwatch.style.background = `rgba(0, 0, 0, ${(pct / 100).toFixed(2)})`;
  });
  optOpacity.addEventListener("change", pushSettings);

  autoUnlockPills.addEventListener("click", (e) => {
    const btn = e.target.closest(".seg-btn");
    if (!btn) return;
    currentSettings.autoUnlockSeconds = Number(btn.dataset.seconds);
    pushSettings();
  });

  holdDurationPills.addEventListener("click", (e) => {
    const btn = e.target.closest(".seg-btn");
    if (!btn) return;
    currentSettings.holdToUnlockMs = Number(btn.dataset.ms);
    pushSettings();
  });

  async function openAccessSettings() {
    await invoke("open_accessibility_settings");
  }

  grantAccessBtn.addEventListener("click", openAccessSettings);
  accessibilityPill.addEventListener("click", openAccessSettings);

  dismissSummaryBtn.addEventListener("click", () => {
    summaryBanner.classList.add("hidden");
  });

  function setStartingState(loading) {
    isStarting = loading;
    startBtn.disabled = loading;
    startBtnLabel.textContent = loading ? "Starting…" : "Start Cleaning";
  }

  startBtn.addEventListener("click", async () => {
    if (isStarting) return;
    errorBanner.classList.add("hidden");
    setStartingState(true);
    try {
      await invoke("start_cleaning", { settings: currentSettings });
    } catch (err) {
      errorBannerDesc.textContent = typeof err === "string" ? err : String(err);
      errorBanner.classList.remove("hidden");
      await refreshMainStatus();
    } finally {
      setStartingState(false);
    }
  });

  function renderMainStatus(status) {
    const trusted = Boolean(status.accessibilityTrusted);
    accessibilityPill.classList.toggle("status-pill--ok", trusted);
    accessibilityPill.classList.toggle("status-pill--warn", !trusted);
    accessibilityPillLabel.textContent = trusted ? "Accessibility Ready" : "Setup Required";
    permissionBanner.classList.toggle("hidden", trusted);

    if (trusted) {
      errorBanner.classList.add("hidden");
    }

    if (status.lastSessionDurationMs != null && !status.isLocked) {
      const summaryKey = `${status.lastSessionDurationMs}-${status.unlockReason || ""}`;
      if (dismissedSummaryTimestamp !== summaryKey) {
        dismissedSummaryTimestamp = summaryKey;
        const dur = formatDurationMs(status.lastSessionDurationMs);
        const reason = status.unlockReason || "Unlocked";
        summaryDesc.textContent = `Cleaned for ${dur} · ${reason}`;
        summaryBanner.classList.remove("hidden");
      }
    }
  }

  async function refreshMainStatus() {
    try {
      const status = await invoke("get_status");
      renderMainStatus(status);
    } catch {
      // Ignore transient errors
    }
  }

  syncControlsFromSettings();
  invoke("update_cleaning_settings", { settings: currentSettings }).catch(() => {});
  refreshMainStatus();

  listen("clean-status", (event) => {
    renderMainStatus(event.payload);
  });

  setInterval(async () => {
    try {
      const trusted = await invoke("check_accessibility", { prompt: false });
      accessibilityPill.classList.toggle("status-pill--ok", trusted);
      accessibilityPill.classList.toggle("status-pill--warn", !trusted);
      accessibilityPillLabel.textContent = trusted ? "Accessibility Ready" : "Setup Required";
      permissionBanner.classList.toggle("hidden", trusted);
    } catch {
      // Ignore
    }
  }, 1500);
}

// ---------------------------------------------------------------------------
// Floating Status Card HUD Logic
// ---------------------------------------------------------------------------

function initHudView() {
  document.body.classList.add("mode-hud");
  const hudEl = document.getElementById("hud-view");
  hudEl.classList.remove("hidden");

  const hudCard = document.getElementById("hud-card");
  const elapsedEl = document.getElementById("hud-elapsed");
  const awakeBadge = document.getElementById("hud-awake-badge");
  const autoUnlockBox = document.getElementById("hud-auto-unlock");
  const autoUnlockText = document.getElementById("hud-auto-unlock-text");
  const autoBarFill = document.getElementById("hud-auto-bar-fill");
  const locksRow = document.getElementById("hud-locks-row");
  const blockedLine = document.getElementById("hud-blocked-line");
  const holdTarget = document.getElementById("hud-hold-target");
  const ringFg = document.getElementById("ring-fg");
  const holdTitle = document.getElementById("hud-hold-title");
  const holdSubtitle = document.getElementById("hud-hold-subtitle");
  const quickUnlockBtn = document.getElementById("hud-quick-unlock-btn");
  const failsafeNote = document.getElementById("hud-failsafe-note");
  const hudFooter = document.getElementById("hud-footer");

  window.addEventListener("keydown", (e) => {
    e.preventDefault();
    e.stopPropagation();
  });
  window.addEventListener("contextmenu", (e) => {
    e.preventDefault();
  });

  let localPointerHolding = false;
  async function setLocalHold(holding) {
    if (localPointerHolding === holding) return;
    localPointerHolding = holding;
    try {
      await invoke("set_ui_hold", { holding });
    } catch {
      // Ignore
    }
  }

  holdTarget.addEventListener("mousedown", (e) => {
    if (e.button === 0 || e.button === 2 || e.button === 1) {
      setLocalHold(true);
    }
  });
  window.addEventListener("mouseup", () => setLocalHold(false));
  window.addEventListener("blur", () => setLocalHold(false));

  quickUnlockBtn.addEventListener("click", async () => {
    quickUnlockBtn.disabled = true;
    try {
      await invoke("quick_unlock");
    } catch {
      quickUnlockBtn.disabled = false;
    }
  });

  function renderHudStatus(status) {
    elapsedEl.textContent = formatDurationMs(status.elapsedMs);
    awakeBadge.classList.toggle("hidden", !status.displaySleepPrevented);

    if (status.remainingAutoUnlockMs != null && status.settings.autoUnlockSeconds > 0) {
      const totalMs = status.settings.autoUnlockSeconds * 1000;
      const pct = Math.max(0, Math.min(100, (status.remainingAutoUnlockMs / totalMs) * 100));
      autoUnlockText.textContent = `Auto-unlock in ${formatDurationMs(status.remainingAutoUnlockMs)}`;
      autoBarFill.style.width = `${pct}%`;
      autoUnlockBox.classList.remove("hidden");
    } else {
      autoUnlockBox.classList.add("hidden");
    }

    const activeLocks = [];
    if (status.settings.lockKeyboard) activeLocks.push("Keyboard & Touch Bar");
    if (status.settings.lockTouchDisplay) activeLocks.push("PROLED XDR Touch");
    if (status.settings.lockTrackpadMouse) activeLocks.push("Trackpad & Mouse");
    locksRow.textContent = activeLocks.join(" · ");

    const totalBlocked = status.blockedKeys + status.blockedTouches + status.blockedPointer;
    if (totalBlocked > 0) {
      const parts = [];
      if (status.blockedKeys > 0) parts.push(`${status.blockedKeys} keys`);
      if (status.blockedTouches > 0) parts.push(`${status.blockedTouches} touches`);
      if (status.blockedPointer > 0) parts.push(`${status.blockedPointer} clicks`);
      blockedLine.textContent = `Blocked ${parts.join(" · ")}`;
    } else {
      blockedLine.textContent = "Inputs locked — safe to wipe";
    }

    const progress = Math.max(0, Math.min(1, status.holdProgress || 0));
    const offset = RING_CIRCUMFERENCE * (1 - progress);
    ringFg.style.strokeDashoffset = String(offset);
    hudCard.classList.toggle("holding", Boolean(status.isHoldingUnlock));

    if (status.isHoldingUnlock) {
      holdTitle.textContent = "Keep holding to unlock…";
      holdSubtitle.textContent = `${formatSecondsOneDecimal(status.holdRemainingMs)} remaining`;
    } else {
      const targetSec = (status.settings.holdToUnlockMs / 1000).toFixed(1);
      holdTitle.textContent = "Hold trackpad or mouse button";
      holdSubtitle.textContent = `Press & hold ${targetSec}s anywhere to unlock`;
    }

    const showQuickBtn =
      !status.settings.lockTrackpadMouse && Boolean(status.settings.allowQuickUnlockButton);
    quickUnlockBtn.classList.toggle("hidden", !showQuickBtn);
    if (status.isLocked) {
      quickUnlockBtn.disabled = false;
    }

    const failsafes = [];
    if (status.settings.allowEmergencyShortcut) {
      failsafes.push("Shortcut: ⌃⌥⌘U");
    }
    failsafeNote.textContent = failsafes.join(" · ");
    hudFooter.classList.toggle("hidden", !showQuickBtn && failsafes.length === 0);
  }

  listen("clean-status", (event) => {
    renderHudStatus(event.payload);
  });

  invoke("get_status")
    .then(renderHudStatus)
    .catch(() => {});
}

window.addEventListener("DOMContentLoaded", () => {
  if (isHudMode) {
    initHudView();
  } else {
    initMainView();
  }
});
