import { useEffect, useState } from "react";
import { api, Settings } from "../api";
import { Toast } from "../App";

interface Props {
  onSaved: () => void;
  showToast: (t: Toast) => void;
}

export default function SettingsView({ onSaved, showToast }: Props) {
  const [s, setS] = useState<Settings | null>(null);
  const [scheduled, setScheduled] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.getSettings().then(setS).catch((e) => showToast({ text: String(e), error: true }));
    api.getScheduleStatus().then((r) => setScheduled(r.installed)).catch(() => {});
  }, []);

  if (!s) return <div className="empty"><span className="spinner" /></div>;

  const set = <K extends keyof Settings>(k: K, v: Settings[K]) =>
    setS({ ...s, [k]: v });

  const save = async () => {
    setBusy(true);
    try {
      await api.saveSettings(s);
      onSaved();
      showToast({ text: "Settings saved." });
    } catch (e) {
      showToast({ text: String(e), error: true });
    } finally {
      setBusy(false);
    }
  };

  const toggleSchedule = async () => {
    setBusy(true);
    try {
      const msg = scheduled ? await api.uninstallSchedule() : await api.installSchedule();
      setScheduled(!scheduled);
      showToast({ text: msg });
    } catch (e) {
      showToast({ text: String(e), error: true });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div>
      <h1>Settings</h1>

      <h2>Translation</h2>
      <div className="card">
        <div className="field">
          <label>Anthropic API key</label>
          <input
            type="password"
            value={s.anthropic_api_key}
            placeholder="sk-ant-…"
            onChange={(e) => set("anthropic_api_key", e.target.value)}
          />
          <div className="hint">
            Used to translate words you click. Get one at console.anthropic.com. Stored locally on
            this Mac only.
          </div>
        </div>
        <div className="field">
          <label>Translation model</label>
          <select value={s.translate_model} onChange={(e) => set("translate_model", e.target.value)}>
            <option value="claude-haiku-4-5">Claude Haiku 4.5 (fast, cheap)</option>
            <option value="claude-sonnet-4-6">Claude Sonnet 4.6 (higher quality)</option>
            <option value="claude-opus-4-8">Claude Opus 4.8 (best)</option>
          </select>
        </div>
      </div>

      <h2>Study</h2>
      <div className="card">
        <div className="field">
          <label>Default reading speed: {s.default_wpm} WPM</label>
          <input
            type="range"
            min={40}
            max={300}
            step={5}
            value={s.default_wpm}
            onChange={(e) => set("default_wpm", Number(e.target.value))}
          />
        </div>
        <div className="field">
          <label>Words per phrase: {s.phrase_max_words}</label>
          <input
            type="range"
            min={4}
            max={18}
            step={1}
            value={s.phrase_max_words}
            onChange={(e) => set("phrase_max_words", Number(e.target.value))}
          />
          <div className="hint">How many words to show on screen at once. Takes effect next time you open a sermon.</div>
        </div>
      </div>

      <h2>Source</h2>
      <div className="card">
        <div className="field">
          <label>YouTube channel / playlist URL</label>
          <input
            value={s.channel_url}
            onChange={(e) => set("channel_url", e.target.value)}
          />
          <div className="hint">Optional. Add a channel or playlist whose recordings you have permission to download.</div>
        </div>
      </div>

      <div className="row" style={{ marginTop: 18, gap: 10 }}>
        <button className="primary" onClick={save} disabled={busy}>
          Save settings
        </button>
      </div>

      <h2>Weekly download</h2>
      <div className="card">
        <div className="between">
          <div>
            <div>{scheduled ? "Scheduled — every Monday at 9:00 AM" : "Not scheduled"}</div>
            <div className="hint">
              Installs a macOS background job that downloads the newest sermon automatically, even
              when the app is closed.
            </div>
          </div>
          <button className={scheduled ? "danger" : "primary"} onClick={toggleSchedule} disabled={busy}>
            {scheduled ? "Turn off" : "Schedule weekly"}
          </button>
        </div>
      </div>
    </div>
  );
}
