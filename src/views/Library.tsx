import { useEffect, useState } from "react";
import { api, Sermon, formatDate, formatDuration } from "../api";
import { Toast } from "../App";

interface Props {
  onOpen: (id: string) => void;
  showToast: (t: Toast) => void;
}

export default function Library({ onOpen, showToast }: Props) {
  const [sermons, setSermons] = useState<Sermon[]>([]);
  const [checking, setChecking] = useState(false);
  const [loading, setLoading] = useState(true);
  const [url, setUrl] = useState("");
  const [adding, setAdding] = useState(false);
  const [showAdd, setShowAdd] = useState(false);

  const refresh = () =>
    api
      .listSermons()
      .then(setSermons)
      .catch((e) => showToast({ text: String(e), error: true }))
      .finally(() => setLoading(false));

  useEffect(() => {
    refresh();
  }, []);

  const checkNow = async () => {
    setChecking(true);
    try {
      const r = await api.checkForNewSermon();
      showToast({ text: r.message });
      await refresh();
    } catch (e) {
      showToast({ text: String(e), error: true });
    } finally {
      setChecking(false);
    }
  };

  const addFromUrl = async () => {
    const link = url.trim();
    if (!link || adding) return;
    setAdding(true);
    try {
      const r = await api.addSermonByUrl(link);
      showToast({ text: r.message });
      setUrl("");
      setShowAdd(false);
      await refresh();
    } catch (e) {
      showToast({ text: String(e), error: true });
    } finally {
      setAdding(false);
    }
  };

  const remove = async (s: Sermon) => {
    if (!confirm(`Delete "${s.title}" and its downloaded files?`)) return;
    try {
      await api.deleteSermon(s.id);
      await refresh();
    } catch (e) {
      showToast({ text: String(e), error: true });
    }
  };

  return (
    <div>
      <div className="between">
        <div>
          <h1>Library</h1>
          <div className="muted small">Study Spanish from captions and audio</div>
        </div>
        <div className="row" style={{ gap: 8 }}>
          <button onClick={() => onOpen("__sample_lesson__")}>Try sample lesson</button>
          <button onClick={() => setShowAdd(true)}>Add from link</button>
          <button className="primary" onClick={checkNow} disabled={checking}>
            {checking ? (
              <span className="row" style={{ gap: 8 }}>
                <span className="spinner" /> Checking…
              </span>
            ) : (
              "Check for new sermon"
            )}
          </button>
        </div>
      </div>

      {showAdd && (
        <div className="modal-overlay" onClick={() => !adding && setShowAdd(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h2>Add from YouTube link</h2>
            <div className="field" style={{ margin: 0 }}>
              <label>Paste a YouTube link you have permission to download</label>
              <input
                autoFocus
                value={url}
                placeholder="https://www.youtube.com/watch?v=…"
                onChange={(e) => setUrl(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && addFromUrl()}
                disabled={adding}
              />
              <div className="hint">
                Downloads the audio and Spanish transcript, then adds it to your library.
              </div>
            </div>
            <div className="row" style={{ justifyContent: "flex-end", gap: 10, marginTop: 18 }}>
              <button className="ghost" onClick={() => setShowAdd(false)} disabled={adding}>
                Cancel
              </button>
              <button className="primary" onClick={addFromUrl} disabled={adding || !url.trim()}>
                {adding ? (
                  <span className="row" style={{ gap: 8 }}>
                    <span className="spinner" /> Adding…
                  </span>
                ) : (
                  "Add"
                )}
              </button>
            </div>
          </div>
        </div>
      )}

      <div style={{ marginTop: 20 }}>
        {loading ? (
          <div className="empty">
            <span className="spinner" />
          </div>
        ) : sermons.length === 0 ? (
          <div className="empty">
            No sermons yet.
            <br />
            Try the sample lesson, or add Spanish-captioned media you have permission to download.
          </div>
        ) : (
          <div className="sermon-list">
            {sermons.map((s) => {
              const ready = s.status === "ready";
              return (
                <div className="sermon" key={s.id}>
                  <div style={{ minWidth: 0 }}>
                    <div className="title">{s.title}</div>
                    <div className="meta">
                      {[
                        formatDate(s.upload_date),
                        formatDuration(s.duration),
                        ready ? `${s.phrase_count} phrases` : null,
                        s.status === "error" ? s.error : null,
                      ]
                        .filter(Boolean)
                        .join("  ·  ")}
                    </div>
                  </div>
                  <div className="row" style={{ gap: 8 }}>
                    <span className={`badge ${s.status}`}>{s.status}</span>
                    {ready && (
                      <button className="primary" onClick={() => onOpen(s.id)}>
                        Study
                      </button>
                    )}
                    <button className="ghost danger" onClick={() => remove(s)}>
                      Delete
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
