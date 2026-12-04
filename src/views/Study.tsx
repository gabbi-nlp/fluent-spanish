import { useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { api, Phrase, SermonStudy, Translation, cleanWord } from "../api";
import { Toast } from "../App";

interface Props {
  sermonId: string;
  defaultWpm: number;
  onBack: () => void;
  showToast: (t: Toast) => void;
}

type Lookup =
  | { state: "loading" }
  | { state: "done"; t: Translation; saved: boolean }
  | { state: "error"; msg: string };

export default function Study({ sermonId, defaultWpm, onBack, showToast }: Props) {
  const [study, setStudy] = useState<SermonStudy | null>(null);
  const [idx, setIdx] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [wpm, setWpm] = useState(defaultWpm);
  const [audioSync, setAudioSync] = useState(false);
  const [lookups, setLookups] = useState<Record<string, Lookup>>({});
  const [saved, setSaved] = useState<Set<string>>(new Set());
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const phrases: Phrase[] = study?.phrases ?? [];
  const phrase = phrases[idx];
  const last = phrases.length - 1;
  const audioSrc = useMemo(
    () => (study?.audio_path ? convertFileSrc(study.audio_path) : null),
    [study?.audio_path],
  );

  useEffect(() => {
    api
      .getSermonStudy(sermonId)
      .then((s) => {
        setStudy(s);
        setIdx(0);
      })
      .catch((e) => showToast({ text: String(e), error: true }));
  }, [sermonId]);

  // Reset per-phrase word lookups whenever the phrase changes.
  useEffect(() => {
    setLookups({});
  }, [idx]);

  const phraseMs = (p: Phrase) => {
    const words = p.text.split(/\s+/).filter(Boolean).length || 1;
    return Math.max(700, (words / wpm) * 60000 + 350);
  };

  // Drive playback: either an audio-synced slice or a WPM timer.
  useEffect(() => {
    if (!playing || !phrase) return;
    const isLast = idx >= last;

    if (audioSync && audioRef.current && audioSrc) {
      const a = audioRef.current;
      a.currentTime = phrase.start;
      a.play().catch(() => {});
      const onTime = () => {
        if (a.currentTime >= phrase.end - 0.04) {
          if (isLast) setPlaying(false);
          else setIdx((i) => i + 1);
        }
      };
      a.addEventListener("timeupdate", onTime);
      return () => {
        a.removeEventListener("timeupdate", onTime);
        a.pause();
      };
    }

    const t = window.setTimeout(() => {
      if (isLast) setPlaying(false);
      else setIdx((i) => i + 1);
    }, phraseMs(phrase));
    return () => window.clearTimeout(t);
  }, [playing, idx, audioSync, wpm, audioSrc, phrase]);

  const playSlice = () => {
    const a = audioRef.current;
    if (!a || !audioSrc || !phrase) return;
    a.currentTime = phrase.start;
    a.play().catch(() => {});
    const stop = () => {
      if (a.currentTime >= phrase.end - 0.04) {
        a.pause();
        a.removeEventListener("timeupdate", stop);
      }
    };
    a.addEventListener("timeupdate", stop);
  };

  const onWord = async (token: string) => {
    const word = cleanWord(token);
    if (!word) return;
    setPlaying(false);
    const key = word.toLowerCase();
    if (lookups[key]?.state === "loading" || lookups[key]?.state === "done") return;

    setLookups((m) => ({ ...m, [key]: { state: "loading" } }));
    try {
      const t = await api.translateWord(word, phrase.text);
      setLookups((m) => ({ ...m, [key]: { state: "done", t, saved: false } }));
      // Clicking a word means "I didn't know this" → record a flashcard.
      await api.addFlashcard({
        spanish: word,
        english: t.english,
        lemma: t.lemma || null,
        note: t.note || null,
        context: phrase.text,
        sermon_id: study?.sermon.id ?? null,
        sermon_title: study?.sermon.title ?? null,
      });
      setLookups((m) => ({ ...m, [key]: { state: "done", t, saved: true } }));
      setSaved((s) => new Set(s).add(key));
    } catch (e) {
      setLookups((m) => ({ ...m, [key]: { state: "error", msg: String(e) } }));
      showToast({ text: String(e), error: true });
    }
  };

  if (!study) {
    return (
      <div className="empty">
        <span className="spinner" />
      </div>
    );
  }
  if (phrases.length === 0) {
    return (
      <div>
        <button className="ghost" onClick={onBack}>
          ← Back
        </button>
        <div className="empty">This sermon has no transcript phrases.</div>
      </div>
    );
  }

  const tokens = phrase.text.split(/(\s+)/); // keep whitespace tokens
  const lookupList = Object.entries(lookups);

  return (
    <div className="study-wrap">
      <div className="between">
        <button className="ghost" onClick={onBack}>
          ← Library
        </button>
        <div className="muted small">{study.sermon.title}</div>
      </div>

      <div className="progress">
        <div style={{ width: `${((idx + 1) / phrases.length) * 100}%` }} />
      </div>
      <div className="muted small" style={{ textAlign: "center" }}>
        Phrase {idx + 1} of {phrases.length}
      </div>

      <div className="phrase-stage">
        <div className="phrase-text">
          {tokens.map((tok, i) => {
            if (/^\s+$/.test(tok)) return <span key={i}>{tok}</span>;
            const key = cleanWord(tok).toLowerCase();
            const state = lookups[key]?.state;
            const cls =
              "word" +
              (saved.has(key) ? " saved" : "") +
              (state === "loading" ? " loading" : "");
            return (
              <span key={i} className={cls} onClick={() => onWord(tok)}>
                {tok}
              </span>
            );
          })}
        </div>
      </div>

      <div className="controls">
        <button onClick={() => setIdx((i) => Math.max(0, i - 1))} disabled={idx === 0}>
          ◀ Prev
        </button>
        <button className="primary" onClick={() => setPlaying((p) => !p)}>
          {playing ? "❚❚ Pause" : "▶ Play"}
        </button>
        <button onClick={() => setIdx((i) => Math.min(last, i + 1))} disabled={idx === last}>
          Next ▶
        </button>
        <button onClick={() => { setPlaying(false); setIdx(0); }}>↺ Restart</button>
        {audioSrc && (
          <button onClick={playSlice} title="Hear this phrase">
            🔊 Hear it
          </button>
        )}

        <div className="spacer" style={{ flex: 1 }} />

        <div className="wpm">
          <span className="small muted">WPM</span>
          <input
            type="range"
            min={40}
            max={300}
            step={5}
            value={wpm}
            onChange={(e) => setWpm(Number(e.target.value))}
            style={{ flex: 1 }}
          />
          <span className="small" style={{ width: 34, textAlign: "right" }}>{wpm}</span>
        </div>

        {audioSrc && (
          <label className="row small muted" style={{ gap: 6 }}>
            <input
              type="checkbox"
              checked={audioSync}
              onChange={(e) => setAudioSync(e.target.checked)}
            />
            Sync to audio
          </label>
        )}
      </div>

      <div className="muted small">
        Click any word you don't know — it reveals the meaning and saves a flashcard.
      </div>

      {lookupList.length > 0 && (
        <div className="lookups">
          {lookupList.map(([key, lk]) => (
            <div className="lookup" key={key}>
              <span className="es">{key}</span>
              {lk.state === "loading" && <span className="spinner" />}
              {lk.state === "error" && <span className="muted">{lk.msg}</span>}
              {lk.state === "done" && (
                <>
                  <span className="en">{lk.t.english}</span>
                  {lk.t.pos && <span className="pill">{lk.t.pos}</span>}
                  {lk.t.lemma && lk.t.lemma.toLowerCase() !== key && (
                    <span className="muted small">({lk.t.lemma})</span>
                  )}
                  {lk.t.note && <span className="note">— {lk.t.note}</span>}
                  <div className="spacer" style={{ flex: 1 }} />
                  <span className="pill" style={{ color: lk.saved ? "var(--good)" : undefined }}>
                    {lk.saved ? "★ saved" : "saving…"}
                  </span>
                </>
              )}
            </div>
          ))}
        </div>
      )}

      {audioSrc && <audio ref={audioRef} src={audioSrc} preload="auto" />}
    </div>
  );
}
