import { useEffect, useState } from "react";
import { api, Flashcard } from "../api";
import { Toast } from "../App";

interface Props {
  showToast: (t: Toast) => void;
}

type Tab = "review" | "all";

export default function Flashcards({ showToast }: Props) {
  const [tab, setTab] = useState<Tab>("review");
  const [due, setDue] = useState<Flashcard[]>([]);
  const [all, setAll] = useState<Flashcard[]>([]);
  const [pos, setPos] = useState(0);
  const [revealed, setRevealed] = useState(false);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const [d, a] = await Promise.all([api.listDueFlashcards(), api.listFlashcards()]);
      setDue(d);
      setAll(a);
      setPos(0);
      setRevealed(false);
    } catch (e) {
      showToast({ text: String(e), error: true });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const card = due[pos];

  const grade = async (quality: number) => {
    if (!card) return;
    try {
      await api.reviewFlashcard(card.id, quality);
      const next = pos + 1;
      if (next >= due.length) {
        await load();
      } else {
        setPos(next);
        setRevealed(false);
      }
    } catch (e) {
      showToast({ text: String(e), error: true });
    }
  };

  const remove = async (c: Flashcard) => {
    try {
      await api.deleteFlashcard(c.id);
      await load();
    } catch (e) {
      showToast({ text: String(e), error: true });
    }
  };

  return (
    <div>
      <div className="between">
        <div>
          <h1>Flashcards</h1>
          <div className="muted small">
            {all.length} cards · {due.length} due today
          </div>
        </div>
        <div className="nav">
          <button className={tab === "review" ? "active" : ""} onClick={() => setTab("review")}>
            Review
          </button>
          <button className={tab === "all" ? "active" : ""} onClick={() => setTab("all")}>
            All cards
          </button>
        </div>
      </div>

      {loading ? (
        <div className="empty">
          <span className="spinner" />
        </div>
      ) : tab === "review" ? (
        !card ? (
          <div className="empty">
            🎉 Nothing due right now.
            <br />
            Study a sermon and click words you don't know to build your deck.
          </div>
        ) : (
          <div style={{ marginTop: 18 }}>
            <div className="muted small" style={{ textAlign: "center", marginBottom: 8 }}>
              {pos + 1} of {due.length}
            </div>
            <div className="flash-stage">
              <div className="flash-es">{card.spanish}</div>
              {card.context && <div className="flash-context">"{card.context}"</div>}
              {revealed ? (
                <>
                  <div className="flash-en">{card.english}</div>
                  {(card.lemma || card.note) && (
                    <div className="muted small">
                      {card.lemma && card.lemma.toLowerCase() !== card.spanish.toLowerCase()
                        ? `base: ${card.lemma}`
                        : ""}
                      {card.lemma && card.note ? "  ·  " : ""}
                      {card.note || ""}
                    </div>
                  )}
                  <div className="grade-row">
                    <button className="danger" onClick={() => grade(0)}>
                      Missed
                    </button>
                    <button onClick={() => grade(1)} style={{ color: "var(--hard)" }}>
                      Hard
                    </button>
                    <button className="primary" onClick={() => grade(2)}>
                      Good
                    </button>
                  </div>
                </>
              ) : (
                <button className="primary" onClick={() => setRevealed(true)}>
                  Reveal answer
                </button>
              )}
            </div>
            {card.sermon_title && (
              <div className="muted small" style={{ textAlign: "center", marginTop: 10 }}>
                from: {card.sermon_title}
              </div>
            )}
          </div>
        )
      ) : (
        <div className="card" style={{ marginTop: 18, padding: 0 }}>
          {all.length === 0 ? (
            <div className="empty">No flashcards yet.</div>
          ) : (
            <table className="flash-table">
              <thead>
                <tr>
                  <th>Spanish</th>
                  <th>English</th>
                  <th>Note</th>
                  <th>Due</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {all.map((c) => (
                  <tr key={c.id}>
                    <td style={{ color: "var(--accent)", fontWeight: 600 }}>{c.spanish}</td>
                    <td>{c.english}</td>
                    <td className="muted">{c.note}</td>
                    <td className="muted">{c.due_date}</td>
                    <td>
                      <button className="ghost danger small" onClick={() => remove(c)}>
                        ✕
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </div>
  );
}
