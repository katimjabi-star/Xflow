import { useCallback, useEffect, useState } from "react";
import { useXVoice } from "./useXVoice.js";
import {
  CommandDrawer,
  DownloadCard,
  ErrorCard,
  MicFab,
  PermissionSheet,
  SettingsPanel,
  StatsFooter,
  Transcript,
  WaveformStrip,
} from "./components.jsx";

const DEFAULT_SETTINGS = {
  tier: "tiny",
  mode: "auto",
  hangoverMs: 600,
  removeFillers: true,
  vocabulary: [],
};

export default function App() {
  const [settings, setSettings] = useState(DEFAULT_SETTINGS);
  const [sheetSeen, setSheetSeen] = useState(
    () => localStorage.getItem("xvoice-sheet-seen") === "1",
  );
  const [pendingStart, setPendingStart] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [uiListening, setUiListening] = useState(false);
  const voice = useXVoice(settings);

  const displayState = uiListening
    ? voice.engineState === "processing"
      ? "processing"
      : "listening"
    : voice.engineState;

  const toggleMic = useCallback(async () => {
    if (!sheetSeen) {
      setPendingStart(true);
      return;
    }
    if (uiListening) {
      setUiListening(false);
      await voice.stopListening();
    } else {
      setUiListening(true);
      voice.startListening();
    }
  }, [sheetSeen, uiListening, voice]);

  const continueFromSheet = useCallback(() => {
    localStorage.setItem("xvoice-sheet-seen", "1");
    setSheetSeen(true);
    if (pendingStart) {
      setPendingStart(false);
      setUiListening(true);
      voice.startListening();
    }
  }, [pendingStart, voice]);

  useEffect(() => {
    const onKey = (event) => {
      if (
        event.code === "Space" &&
        !["INPUT", "TEXTAREA", "BUTTON"].includes(event.target.tagName)
      ) {
        event.preventDefault();
        toggleMic();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [toggleMic]);

  useEffect(() => {
    voice.setCustomVocabulary?.(settings.vocabulary);
  }, [settings.vocabulary, voice.setCustomVocabulary]);

  const recover = useCallback(
    (code) => {
      voice.setError(null);
      if (code === "AudioPermissionDenied") {
        window.open("https://support.google.com/chrome/answer/2693767");
      } else if (code === "OutOfMemory") {
        setSettings((s) => ({ ...s, tier: "tiny" }));
      } else {
        voice.startListening();
      }
    },
    [voice],
  );

  return (
    <div className="console">
      <header className="masthead">
        <h1 className="wordmark">
          X<em>Voice</em>
        </h1>
        <span className="masthead-eyebrow">on-device voice console</span>
        <div className="masthead-status">
          <span className="status-led" data-state={displayState} />
          <span aria-live="polite" className="visually-hidden">
            {displayState === "listening"
              ? "Listening"
              : displayState === "processing"
                ? "Finalizing"
                : "Idle"}
          </span>
          <button className="panel-toggle" onClick={() => setSettingsOpen(true)}>
            settings
          </button>
          <button
            className="panel-toggle"
            onClick={() => setDrawerOpen(true)}
            data-testid="open-drawer"
          >
            commands
          </button>
        </div>
      </header>

      <main className="stage">
        <div className="transcript-scroll">
          {voice.download && (
            <DownloadCard download={voice.download} tier={settings.tier} />
          )}
          <Transcript utterances={voice.utterances} live={voice.live} />
        </div>
        <div className="dock">
          <WaveformStrip level={voice.level} active={uiListening} />
          <MicFab
            state={displayState}
            inSpeech={voice.inSpeech}
            level={voice.level}
            onToggle={toggleMic}
          />
        </div>
      </main>

      <StatsFooter
        stats={voice.stats}
        engineState={voice.engineState}
        tier={settings.tier}
      />

      <CommandDrawer
        open={drawerOpen}
        intents={voice.intents}
        onClose={() => setDrawerOpen(false)}
      />
      <SettingsPanel
        open={settingsOpen}
        settings={settings}
        onChange={setSettings}
        onClose={() => setSettingsOpen(false)}
      />
      <ErrorCard
        error={voice.error}
        onRecover={recover}
        onDismiss={() => voice.setError(null)}
      />
      {(!sheetSeen || pendingStart) && !sheetSeen && (
        <PermissionSheet onContinue={continueFromSheet} />
      )}
    </div>
  );
}
