import { useEffect, useState } from "react";
import { api, Settings } from "./api";
import Library from "./views/Library";
import Study from "./views/Study";
import Flashcards from "./views/Flashcards";
import SettingsView from "./views/Settings";

type View = "library" | "study" | "flashcards" | "settings";

export interface Toast {
  text: string;
  error?: boolean;
}

export default function App() {
  const [view, setView] = useState<View>("library");
  const [studyId, setStudyId] = useState<string | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);

  const refreshSettings = () => api.getSettings().then(setSettings).catch(() => {});

  useEffect(() => {
    refreshSettings();
  }, []);

  const showToast = (t: Toast) => {
    setToast(t);
    window.setTimeout(() => setToast(null), t.error ? 5000 : 2600);
  };

  const openStudy = (id: string) => {
    setStudyId(id);
    setView("study");
  };

  const navBtn = (v: View, label: string) => (
    <button className={view === v ? "active" : ""} onClick={() => setView(v)}>
      {label}
    </button>
  );

  return (
    <div className="app">
      <div className="topbar">
        <div className="brand">
          Fluent <span>Spanish</span>
        </div>
        <div className="nav">
          {navBtn("library", "Library")}
          {navBtn("flashcards", "Flashcards")}
          {navBtn("settings", "Settings")}
        </div>
        <div className="spacer" />
        {settings && !settings.anthropic_api_key && (
          <span className="badge error" title="Add your Anthropic API key in Settings">
            no API key
          </span>
        )}
      </div>

      <div className="content">
        <div className="container">
          {view === "library" && <Library onOpen={openStudy} showToast={showToast} />}
          {view === "study" && studyId && settings && (
            <Study
              sermonId={studyId}
              defaultWpm={settings.default_wpm}
              onBack={() => setView("library")}
              showToast={showToast}
            />
          )}
          {view === "flashcards" && <Flashcards showToast={showToast} />}
          {view === "settings" && (
            <SettingsView onSaved={refreshSettings} showToast={showToast} />
          )}
        </div>
      </div>

      {toast && <div className={`toast ${toast.error ? "error" : ""}`}>{toast.text}</div>}
    </div>
  );
}
