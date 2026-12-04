import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  anthropic_api_key: string;
  default_wpm: number;
  channel_url: string;
  translate_model: string;
  phrase_max_words: number;
  last_check: string;
}

export interface Sermon {
  id: string;
  title: string;
  upload_date: string | null;
  duration: number | null;
  audio_path: string | null;
  transcript_path: string | null;
  phrase_count: number;
  status: string; // pending | downloading | ready | error
  error: string | null;
  created_at: string;
}

export interface Phrase {
  index: number;
  start: number;
  end: number;
  text: string;
}

export interface SermonStudy {
  sermon: Sermon;
  phrases: Phrase[];
  audio_path: string | null;
}

export interface CheckResult {
  is_new: boolean;
  sermon: Sermon | null;
  message: string;
}

export interface Translation {
  english: string;
  lemma: string;
  pos: string;
  note: string;
}

export interface Flashcard {
  id: number;
  spanish: string;
  english: string;
  lemma: string | null;
  note: string | null;
  context: string | null;
  sermon_id: string | null;
  sermon_title: string | null;
  created_at: string;
  ease: number;
  interval_days: number;
  due_date: string;
  reps: number;
  last_reviewed: string | null;
}

export interface NewFlashcard {
  spanish: string;
  english: string;
  lemma?: string | null;
  note?: string | null;
  context?: string | null;
  sermon_id?: string | null;
  sermon_title?: string | null;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  listSermons: () => invoke<Sermon[]>("list_sermons"),
  checkForNewSermon: () => invoke<CheckResult>("check_for_new_sermon"),
  addSermonByUrl: (url: string) => invoke<CheckResult>("add_sermon_by_url", { url }),
  deleteSermon: (id: string) => invoke<void>("delete_sermon", { id }),
  getSermonStudy: (id: string) => invoke<SermonStudy>("get_sermon_study", { id }),
  translateWord: (word: string, context: string) =>
    invoke<Translation>("translate_word", { word, context }),
  addFlashcard: (card: NewFlashcard) => invoke<Flashcard>("add_flashcard", { card }),
  listFlashcards: () => invoke<Flashcard[]>("list_flashcards"),
  listDueFlashcards: () => invoke<Flashcard[]>("list_due_flashcards"),
  reviewFlashcard: (id: number, quality: number) =>
    invoke<Flashcard>("review_flashcard", { id, quality }),
  deleteFlashcard: (id: number) => invoke<void>("delete_flashcard", { id }),
  getScheduleStatus: () => invoke<{ installed: boolean }>("get_schedule_status"),
  installSchedule: () => invoke<string>("install_schedule"),
  uninstallSchedule: () => invoke<string>("uninstall_schedule"),
};

// Shared helpers ------------------------------------------------------------

const PUNCT = "¿¡.,;:!?…—–\"'“”«»()[]{}*";

/** Strip surrounding punctuation from a token for dictionary lookup. */
export function cleanWord(token: string): string {
  let s = token;
  while (s.length && PUNCT.includes(s[0])) s = s.slice(1);
  while (s.length && PUNCT.includes(s[s.length - 1])) s = s.slice(0, -1);
  return s;
}

export function formatDate(yyyymmdd: string | null): string {
  if (!yyyymmdd || yyyymmdd.length !== 8) return "";
  return `${yyyymmdd.slice(0, 4)}-${yyyymmdd.slice(4, 6)}-${yyyymmdd.slice(6, 8)}`;
}

export function formatDuration(secs: number | null): string {
  if (!secs) return "";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h > 0 ? `${h}h ${m}m` : `${m}m`;
}
