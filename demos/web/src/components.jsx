import { useEffect, useRef, useState } from "react";
import { modelSizeMb } from "./useXVoice.js";

export function Transcript({ utterances, live }) {
  const endRef = useRef(null);
  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "end" });
  }, [utterances.length, live?.stable, live?.volatile]);

  const empty = utterances.length === 0 && !live;
  return (
    <div className="transcript" data-testid="transcript" aria-live="polite">
      {empty && (
        <p className="transcript-empty">
          Tap the mic and speak. Audio never leaves this device.
        </p>
      )}
      {utterances.map((utterance, index) => (
        <div className="utterance settled" key={index}>
          <span className="stable">{utterance.text}</span>
          <div className="utterance-meta">
            {utterance.intent
              ? `routed → ${utterance.intent}`
              : utterance.noMatch
                ? "no command matched"
                : `confidence ${utterance.confidence.toFixed(2)}`}
          </div>
        </div>
      ))}
      {live && (
        <div className="utterance" data-testid="live-partial">
          <span className="stable">{live.stable}</span>
          <span className="volatile">{live.volatile}</span>
        </div>
      )}
      <div ref={endRef} />
    </div>
  );
}

export function WaveformStrip({ level, active }) {
  const canvasRef = useRef(null);
  const barsRef = useRef(new Array(64).fill(-90));
  const levelRef = useRef(level);
  levelRef.current = level;

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas.getContext("2d");
    const scale = window.devicePixelRatio || 1;
    canvas.width = canvas.clientWidth * scale;
    canvas.height = canvas.clientHeight * scale;
    const styles = getComputedStyle(document.documentElement);
    const amber = styles.getPropertyValue("--amber").trim();
    const line = styles.getPropertyValue("--line").trim();
    let raf;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

    const draw = () => {
      const bars = barsRef.current;
      if (active) {
        bars.push(levelRef.current);
        bars.shift();
      }
      context.clearRect(0, 0, canvas.width, canvas.height);
      const barWidth = canvas.width / bars.length;
      const mid = canvas.height / 2;
      for (let i = 0; i < bars.length; i++) {
        const normalized = Math.min(Math.max((bars[i] + 70) / 60, 0.02), 1);
        const barHeight = normalized * canvas.height * 0.9;
        context.fillStyle = active ? amber : line;
        context.fillRect(
          i * barWidth + barWidth * 0.25,
          mid - barHeight / 2,
          barWidth * 0.5,
          barHeight,
        );
      }
      raf = requestAnimationFrame(draw);
    };
    if (reduced) {
      draw();
      cancelAnimationFrame(raf);
      const interval = setInterval(draw, 200);
      return () => {
        clearInterval(interval);
        cancelAnimationFrame(raf);
      };
    }
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [active]);

  return <canvas ref={canvasRef} className="waveform" aria-hidden="true" />;
}

export function MicFab({ state, inSpeech, level, onToggle }) {
  const listening = state === "listening";
  const processing = state === "processing";
  const normalized = Math.min(Math.max((level + 70) / 60, 0), 1);
  const sweep = listening ? 30 + normalized * 300 : 0;
  return (
    <button
      className="mic-fab"
      data-state={state}
      data-silence={listening && !inSpeech}
      data-testid="mic-fab"
      aria-label={listening ? "Stop listening" : "Start listening"}
      aria-pressed={listening}
      onClick={onToggle}
    >
      <svg className="vu-ring" viewBox="0 0 84 84" aria-hidden="true">
        <circle
          cx="42"
          cy="42"
          r="39"
          fill="none"
          stroke="var(--line)"
          strokeWidth="2"
        />
        {listening && (
          <circle
            cx="42"
            cy="42"
            r="39"
            fill="none"
            stroke="var(--amber)"
            strokeWidth="2.5"
            strokeLinecap="round"
            strokeDasharray={`${(sweep / 360) * 245} 245`}
            transform="rotate(-90 42 42)"
          />
        )}
      </svg>
      <span className="mic-core">
        {processing ? (
          <span className="processing-dots" data-testid="processing-dots">
            <span />
            <span />
            <span />
          </span>
        ) : (
          <MicGlyph />
        )}
      </span>
    </button>
  );
}

function MicGlyph() {
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor" />
      <path
        d="M5 11a7 7 0 0 0 14 0M12 18v3"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function CommandDrawer({ open, intents, onClose }) {
  return (
    <aside className="drawer" data-open={open} aria-hidden={!open}>
      <div className="drawer-header">
        <span>routed intents</span>
        <button onClick={onClose} aria-label="Close command console">
          ✕
        </button>
      </div>
      <div className="drawer-body" data-testid="intent-list">
        {intents.length === 0 && (
          <p style={{ color: "var(--ink-faint)", fontSize: "var(--text-sm)" }}>
            Speak a command like “set a timer for five minutes” and the routed
            intent lands here.
          </p>
        )}
        {intents.map((intent) => (
          <article className="intent-card" key={intent.at}>
            <h3>{intent.action}</h3>
            <table>
              <tbody>
                {Object.entries(intent.slots).map(([name, value]) => (
                  <tr key={name}>
                    <td>{name}</td>
                    <td>{value}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div
              className="confidence-bar"
              role="meter"
              aria-label="confidence"
              aria-valuenow={intent.confidence.toFixed(2)}
              aria-valuemin="0"
              aria-valuemax="1"
            >
              <i style={{ width: `${intent.confidence * 100}%` }} />
            </div>
          </article>
        ))}
      </div>
    </aside>
  );
}

export function SettingsPanel({ open, settings, onChange, onClose }) {
  const [chipDraft, setChipDraft] = useState("");
  return (
    <aside className="settings" data-open={open} aria-hidden={!open}>
      <div className="drawer-header">
        <span>console settings</span>
        <button onClick={onClose} aria-label="Close settings">
          ✕
        </button>
      </div>
      <div className="settings-body">
        <div className="field">
          <span className="field-label" id="tier-label">
            model tier
          </span>
          <div className="segmented" role="group" aria-labelledby="tier-label">
            {["tiny", "base"].map((tier) => (
              <button
                key={tier}
                aria-pressed={settings.tier === tier}
                onClick={() => onChange({ ...settings, tier })}
              >
                {tier}
              </button>
            ))}
          </div>
        </div>
        <div className="field">
          <span className="field-label" id="mode-label">
            mode
          </span>
          <div className="segmented" role="group" aria-labelledby="mode-label">
            {["dictation", "command", "auto"].map((mode) => (
              <button
                key={mode}
                aria-pressed={settings.mode === mode}
                onClick={() => onChange({ ...settings, mode })}
              >
                {mode}
              </button>
            ))}
          </div>
        </div>
        <div className="field">
          <label className="field-label" htmlFor="hangover">
            endpoint hangover — {settings.hangoverMs} ms
          </label>
          <input
            id="hangover"
            type="range"
            min="300"
            max="1200"
            step="50"
            value={settings.hangoverMs}
            onChange={(event) =>
              onChange({ ...settings, hangoverMs: Number(event.target.value) })
            }
          />
        </div>
        <div className="switch-row">
          <label htmlFor="fillers">Remove filler words</label>
          <input
            id="fillers"
            type="checkbox"
            checked={settings.removeFillers}
            onChange={(event) =>
              onChange({ ...settings, removeFillers: event.target.checked })
            }
          />
        </div>
        <div className="field">
          <label className="field-label" htmlFor="vocab">
            custom vocabulary
          </label>
          <div className="chips">
            {settings.vocabulary.map((word) => (
              <span className="chip" key={word}>
                {word}
                <button
                  aria-label={`Remove ${word}`}
                  onClick={() =>
                    onChange({
                      ...settings,
                      vocabulary: settings.vocabulary.filter((w) => w !== word),
                    })
                  }
                >
                  ×
                </button>
              </span>
            ))}
          </div>
          <input
            id="vocab"
            className="chip-input"
            placeholder="Add a word, press Enter"
            value={chipDraft}
            onChange={(event) => setChipDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && chipDraft.trim()) {
                onChange({
                  ...settings,
                  vocabulary: [...settings.vocabulary, chipDraft.trim()],
                });
                setChipDraft("");
              }
            }}
          />
        </div>
        <p style={{ fontSize: "var(--text-xs)", color: "var(--ink-faint)" }}>
          Tier and hangover changes apply the next time the engine loads.
        </p>
      </div>
    </aside>
  );
}

const ERROR_UI = {
  ModelMissing: {
    title: "Speech model not downloaded",
    action: "Download model",
  },
  ModelCorrupt: {
    title: "Model failed verification",
    action: "Re-download model",
  },
  AudioPermissionDenied: {
    title: "Microphone access is off",
    action: "Open browser settings",
  },
  AudioDeviceLost: {
    title: "Microphone disconnected",
    action: "Retry microphone",
  },
  InferenceFailure: {
    title: "Recognizer fault",
    action: "Restart engine",
  },
  ManifestInvalid: {
    title: "Command manifest rejected",
    action: "View validation errors",
  },
  OutOfMemory: {
    title: "Not enough memory",
    action: "Switch to tiny tier",
  },
};

export function ErrorCard({ error, onRecover, onDismiss }) {
  if (!error) {
    return null;
  }
  const ui = ERROR_UI[error.code] ?? { title: error.code, action: "Retry" };
  return (
    <div
      className="error-card"
      role="alertdialog"
      aria-label={ui.title}
      data-testid={`error-${error.code}`}
    >
      <h3>{ui.title}</h3>
      <p>{error.message}</p>
      <button className="recover" onClick={() => onRecover(error.code)}>
        {ui.action}
      </button>
      <button
        onClick={onDismiss}
        aria-label="Dismiss"
        style={{
          position: "absolute",
          top: "0.6rem",
          right: "0.8rem",
          color: "var(--ink-faint)",
        }}
      >
        ✕
      </button>
    </div>
  );
}

export function PermissionSheet({ onContinue }) {
  return (
    <div className="sheet-scrim">
      <div className="sheet" role="dialog" aria-label="Microphone access">
        <h2>
          Your voice stays <em style={{ color: "var(--amber)" }}>here</em>
        </h2>
        <p>
          XVoice listens through your microphone and turns speech into text
          using models that run entirely inside this browser tab.
        </p>
        <p className="privacy-note">
          zero audio egress — nothing is uploaded, ever
        </p>
        <button className="primary-button" onClick={onContinue}>
          Allow microphone
        </button>
      </div>
    </div>
  );
}

export function DownloadCard({ download, tier }) {
  const pct = download.total
    ? Math.min(100, Math.round((download.received / download.total) * 100))
    : 0;
  return (
    <div className="download-card" data-testid="download-card">
      <div className="row">
        <span>
          fetching {tier} model — {modelSizeMb(tier)} MB
        </span>
        <span>{pct}%</span>
      </div>
      <div className="progress-track">
        <i style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}

export function StatsFooter({ stats, engineState, tier }) {
  return (
    <footer className="stats-footer" data-testid="stats-footer">
      <span className="stat">
        <i>ttfp</i>
        <b>{stats.ttfpMs != null ? `${stats.ttfpMs} ms` : "—"}</b>
      </span>
      <span className="stat">
        <i>eos→final</i>
        <b>{stats.eosToFinalMs != null ? `${stats.eosToFinalMs} ms` : "—"}</b>
      </span>
      <span className="stat">
        <i>tier</i>
        <b>{tier}</b>
      </span>
      <span className="stat">
        <i>state</i>
        <b data-testid="engine-state">{engineState}</b>
      </span>
      <span className="stat" style={{ marginLeft: "auto" }}>
        <i>egress</i>
        <b style={{ color: "var(--signal)" }}>zero</b>
      </span>
    </footer>
  );
}
