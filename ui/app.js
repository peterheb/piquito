/* Piquito's window. Setup picks a model and downloads it; then each file
   dropped on the window is transcribed in turn by the Rust side
   (src-tauri/src/main.rs), shown filling in as its chunks finish, and then
   played back against its transcript word by word, searched, copied and
   saved. One file has the window to itself; several at once are a batch,
   a screen of their progress from which each opens and all are saved.
   Finished transcripts stay on the recent list. */
"use strict";

const T = window.__TAURI__;
const invoke = T.core.invoke;
const listen = T.event.listen;

const $ = (id) => document.getElementById(id);

/* The window's words: ui/locales/en.json with the system's language's
   translation over it, which main.rs hands over as PK_STRINGS, and that
   language as PK_LANG, before this script runs (src-tauri/src/strings.rs).
   t fills a key's {name}s from args; a key of plural forms is several,
   key_one, key_other and the language's others (key_few), of which args.n
   picks one. The page's own words go in by their data-t attributes
   (localize). Where Select language chose another in this run, the page has
   loaded itself again, and that language's are in CHOSEN (chooseLanguage). */
const CHOSEN = (() => {
  try {
    return JSON.parse(sessionStorage.getItem("pk-language"));
  } catch {
    return null;
  }
})();
const WORDS = CHOSEN?.words || window.PK_STRINGS || {};
const LANG = CHOSEN?.lang || window.PK_LANG || "en";
document.documentElement.lang = LANG;
const pluralOf = new Intl.PluralRules(LANG);
function t(key, args = {}) {
  let w = WORDS[key];
  if (w === undefined && `${key}_other` in WORDS)
    w = WORDS[`${key}_${pluralOf.select(args.n)}`] ?? WORDS[`${key}_other`];
  if (typeof w !== "string") return key;
  return w.replace(/\{(\w+)\}/g, (m, k) => (k in args ? args[k] : m));
}
/* a number as the language writes it, with that many digits after the point */
const num = (x, digits = 0) =>
  x.toLocaleString(LANG, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
/* What went wrong on the Rust side, a Problem (strings.rs): its key and
   values, worded here, and its particulars as whatever reported it said
   them */
const words = (p) => (p && p.key ? t(p.key, p.args) : t("problem.unexpected"));
function localize(root = document) {
  for (const el of root.querySelectorAll("[data-t]"))
    el.textContent = t(el.dataset.t);
  for (const el of root.querySelectorAll("[data-t-html]"))
    el.innerHTML = t(el.dataset.tHtml);
  for (const a of ["aria-label", "title", "placeholder"]) {
    for (const el of root.querySelectorAll(`[data-t-${a}]`))
      el.setAttribute(a, t(el.getAttribute(`data-t-${a}`)));
  }
}
localize();

/* The window's own title bar, where it has none (src-tauri/src/main.rs,
   main_window): each screen's header row is the title bar. On macOS the
   traffic lights are at its left end, which the rows make room for (app.css,
   html[data-chrome]) but in full screen, which shows none. On Windows the
   page draws the caption buttons at its right: maximize's glyph is restore's
   while the window is maximized, and all three are dimmed while another
   window is active, as Windows 11's are. */
if (window.__PK_CHROME) {
  const html = document.documentElement,
    win = T.window.getCurrentWindow();
  html.dataset.chrome = window.__PK_CHROME;
  const state = async () => {
    try {
      if (window.__PK_CHROME === "mac")
        html.toggleAttribute("data-fullscreen", await win.isFullscreen());
      else {
        const big = await win.isMaximized();
        $("cap-max").innerHTML = big ? "&#xE923;" : "&#xE922;";
        $("cap-max").title = t(big ? "window.restore_down" : "window.maximize");
        $("cap-max").setAttribute("aria-label", $("cap-max").title);
      }
    } catch {}
  };
  if (window.__PK_CHROME === "win") {
    $("caption").hidden = false;
    $("cap-min").onclick = () => win.minimize();
    $("cap-max").onclick = () => win.toggleMaximize();
    $("cap-close").onclick = () => win.close();
    window.addEventListener("blur", () =>
      html.toggleAttribute("data-inactive", true),
    );
    window.addEventListener("focus", () =>
      html.toggleAttribute("data-inactive", false),
    );
  }
  window.addEventListener("resize", state);
  state();
}
const svg = (body, cls = "pk-ico") =>
  `<svg class="${cls}" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
const ICON = {
  music: svg(
    '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
  ),
  film: svg(
    '<rect x="2" y="2" width="20" height="20" rx="2.18"/><line x1="7" y1="2" x2="7" y2="22"/><line x1="17" y1="2" x2="17" y2="22"/>' +
      '<line x1="2" y1="12" x2="22" y2="12"/><line x1="2" y1="7" x2="7" y2="7"/><line x1="2" y1="17" x2="7" y2="17"/>' +
      '<line x1="17" y1="17" x2="22" y2="17"/><line x1="17" y1="7" x2="22" y2="7"/>',
  ),
  file: svg(
    '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/>' +
      '<line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/>',
  ),
  copy: svg(
    '<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
  ),
  check: svg('<polyline points="20 6 9 17 4 12"/>'),
  down: svg('<polyline points="6 9 12 15 18 9"/>'),
  up: svg('<polyline points="18 15 12 9 6 15"/>'),
  download: svg(
    '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>',
  ),
  plus: svg(
    '<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>',
  ),
  alert: svg(
    '<circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/>',
  ),
  info: svg(
    '<circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>',
  ),
  x: svg(
    '<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>',
  ),
  folder: svg(
    '<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>',
  ),
  back: svg(
    '<line x1="19" y1="12" x2="5" y2="12"/><polyline points="12 19 5 12 12 5"/>',
  ),
  // who's speaking, changed: Feather's user, to the left, and its edit-2's
  // pencil at half size over where its right shoulder was
  who: svg(
    '<circle cx="9" cy="7" r="4"/><path d="M3 21v-2a4 4 0 0 1 4-4h4"/>' +
      '<path d="M19.5 12.5a1.77 1.77 0 1 1 2.5 2.5L15.5 21.5 12 22.5l1-3.5z"/>',
  ),
  dots: svg(
    '<circle cx="5" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="19" cy="12" r="1.4"/>',
  ),
  spark: svg(
    '<path d="M12 2l2.6 7.4L22 12l-7.4 2.6L12 22l-2.6-7.4L2 12l7.4-2.6z"/>',
    "pk-ico pk-recd",
  ),
  play: svg(
    '<polygon points="6 3 20 12 6 21 6 3"/>',
    "pk-ico pk-ico-20 pk-ico-fill",
  ),
  vol2: svg(
    '<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14M15.54 8.46a5 5 0 0 1 0 7.07"/>',
  ),
  vol1: svg(
    '<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>',
  ),
  volX: svg(
    '<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/>',
  ),
  pause: svg(
    '<rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>',
    "pk-ico pk-ico-20 pk-ico-fill",
  ),
  external: svg(
    '<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/>' +
      '<line x1="10" y1="14" x2="21" y2="3"/>',
    "pk-ico pk-ico-12",
  ),
};

let st = null; // the Rust side's status: the model, the catalog, the platform
let prefs = {}; // how transcripts are saved
let dl = null; // the model download, as its last event told it
/* The speaker model to download once the first model is in, in the setup's
   place (fetched with the first model, deletable after);
   dl.speakers while it downloads. Elsewhere it comes with the switch. */
let speakersNext = false;
const wantSpeakers = () =>
  !!prefs.speakers && !!st.diarizer && !st.diarizer.have;
let choice = null; // the model picked on the setup screen
let recent = []; // the recent list, newest first
const files = []; // the files open: one, or a batch, in the order they are transcribed
let batch = false; // they are a batch, which the batch screen lists
let batchSave = null; // what Save all chose while some of the batch was still to come
let sel = null; // the id of the file shown; none for the batch screen
let nextId = 1;
let running = false; // a transcription is under way
let runningModel = null; // the catalog model in use when it began
let home = false; // the start screen is shown, files still under way or not
let about = false; // About is shown, over the screen that opened it

/* ---------------------------------------------------------- formatting -- */

const two = (n) => String(n).padStart(2, "0");
/* hh:mm:ss, with the hours' digits that say something of the longest time
   shown with it (len): none under an hour (10:40), one under ten (1:05:00),
   so that a file's rows keep one width and the hours are not a wall of
   zeros. Without len, all of them. */
function hms(s, len = 36000) {
  s = Math.max(0, Math.floor(s));
  const h = Math.floor(s / 3600),
    ms = `${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`,
    top = Math.max(len, s);
  return top >= 36000 ? `${two(h)}:${ms}` : top >= 3600 ? `${h}:${ms}` : ms;
}
/* a length shown on its own, with its own hours */
const lengthHms = (d) => hms(d, d);
function stamp(s, len) {
  const cs = Math.max(0, Math.round(s * 100));
  return `${hms(Math.floor(cs / 100), len)}.${two(cs % 100)}`;
}
function msTime(s, sep) {
  const ms = Math.max(0, Math.round(s * 1000));
  return `${hms(Math.floor(ms / 1000))}${sep}${String(ms % 1000).padStart(3, "0")}`;
}
/* m:ss, or h:mm:ss from an hour */
function clock(s) {
  s = Math.max(0, Math.round(s));
  const h = Math.floor(s / 3600),
    m = Math.floor(s / 60) % 60;
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}
/* how many seconds of audio a second's work transcribed */
/* The pace now: seconds of audio a second over about the last 10 seconds of
   work, while a file transcribes; a finished one's is the whole run's
   (transcribed), which while it ran was slow to show a change: speakers
   turned off partway, at 20x after 15x, read 17x a minute later (Peter, the
   S24, 2026-11-18; Android's Transcriber.pace). Before the first chunk the
   work's start, [0, 0]: two chunks that come together are reckoned from
   there, not from one to the next (Android's Transcriber.lately: 5424x for
   a moment, the S24, 2026-11-20). */
function paceNow(f) {
  const spent = f.transcribed,
    audio = f.done * f.duration,
    l = (f.lately ??= []);
  if (l.length && spent < l[l.length - 1][0]) l.length = 0; // transcribed again
  if (!l.length) l.push([0, 0]);
  l.push([spent, audio]);
  while (l.length > 2 && spent - l[1][0] >= 10) l.shift();
  const [s0, a0] = l[0];
  f.pace = spent > s0 ? (audio - a0) / (spent - s0) : 0;
}
function realTime(audio, secs) {
  return t("time.real_time", { x: num(audio / secs, 1) });
}
/* The seconds of work before the pace is shown while a file transcribes,
   and before a step that has no progress of its own (loading, preparing)
   counts its time. The pace counts from the work's start the wait for the
   first chunk, which comes back only once its audio is read and has been
   through the whole model. Chapter 1 of Alice (10:40) on the M4 Pro, the
   model loaded and the file read as main.rs reads it, WAV, AAC or MP3:
   Ultra's first chunk after 0.15 to 0.19 s, its pace 160x to 200x there
   and 470x at the end, 1.4 s in; 2B's after 0.29 to 0.43 s, 70x to 100x
   rising to 193x at 3.3 s. A run as short shows its whole run's pace when
   it ends; a longer one, at those runs' rates, shows its first within
   about 5% of where it settles. Under 3 s a load is quick enough to need
   no count. Android's and iOS's are the same. */
const STEADY = 3;
/* A step's text with its time so far once that passes STEADY: "Preparing
   the model · 0:07", so that a long load is seen to go on, where a spinner
   looks the same whether anything is happening or not. */
function counted(text, since) {
  const secs = since ? (performance.now() - since) / 1000 : 0;
  // whole seconds gone, as a timer counts, not rounded: a tick a little
  // after 3.5 s would otherwise read 0:04 with 0:03 never shown
  return secs >= STEADY ? `${text}${DOT}${clock(Math.floor(secs))}` : text;
}
/* A file loading its model: "Loading the model", or "Preparing the model"
   while one is made ready for the Neural Engine or NPU, counted from the
   later of the file's step and the preparing's change, so that the count
   starts again with each */
function loadingText(f) {
  return counted(
    t(preparing ? "model.preparing" : "status.loading"),
    Math.max(f.loadingSince || 0, preparedAt),
  );
}
/* While a file loads, its row and its view say the time now, and again at
   each whole second of its count, as a timer goes (Android's counted and
   iOS's Transcriber.tick the same) */
let loadTick = null;
function tickLoading() {
  clearTimeout(loadTick);
  loadTick = null;
  const loading = files.filter((f) => f.step === "loading");
  for (const f of loading) update(f);
  if (!loading.length) return;
  const f = loading[0],
    ms = performance.now() - Math.max(f.loadingSince || 0, preparedAt);
  loadTick = setTimeout(tickLoading, 1000 - (ms % 1000));
}
function timeLeft(s) {
  if (!(s >= 0) || !isFinite(s)) return "";
  if (s < 50)
    return t("time.left_seconds", { s: Math.max(5, Math.round(s / 5) * 5) });
  return t("time.left_minutes", { m: Math.round(s / 60) });
}
/* "Today", "Yesterday", else the date as the system writes it */
function when(secs) {
  const d = new Date(secs * 1000),
    now = new Date();
  const day = (x) =>
    new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const ago = Math.round((day(now) - day(d)) / 864e5);
  if (ago === 0) return t("date.today");
  if (ago === 1) return t("date.yesterday");
  const o = { month: "short", day: "numeric" };
  if (d.getFullYear() !== now.getFullYear()) o.year = "numeric";
  return d.toLocaleDateString(undefined, o);
}
/* A frame rate counted exactly: NTSC's 23.976, 29.97 and 59.94 are 24, 30
   and 60 frames in 1.001 seconds, whatever their rounding says. */
function exactRate(r) {
  for (const n of [24, 30, 48, 60, 120])
    if (Math.abs(r - (n * 1000) / 1001) < 0.01) return (n * 1000) / 1001;
  return Math.abs(r - Math.round(r)) < 0.01 ? Math.round(r) : r;
}
/* t as SMPTE timecode at a rate: hh:mm:ss:ff, counting the frames of its
   nominal rate (24 for 23.976, 30 for 29.97), the frame t falls in. At
   29.97 and 59.94 it is drop-frame, hh:mm:ss;ff: the first 2 (or 4) frame
   numbers of every minute but each tenth are skipped, so that the clock
   keeps to real time. */
function timecode(t, rate) {
  const r = exactRate(rate),
    nominal = Math.round(r);
  const drop =
    Math.abs(r - 30000 / 1001) < 1e-9 || Math.abs(r - 60000 / 1001) < 1e-9;
  let frames = Math.floor(Math.max(0, t) * r + 1e-6);
  if (drop) {
    const d = nominal === 60 ? 4 : 2,
      minute = nominal * 60 - d,
      tens = minute * 10 + d;
    const rem = frames % tens;
    frames +=
      9 * d * Math.floor(frames / tens) +
      (rem >= d ? d * Math.floor((rem - d) / minute) : 0);
  }
  const s = Math.floor(frames / nominal);
  return `${two(Math.floor(s / 3600))}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}${drop ? ";" : ":"}${two(frames % nominal)}`;
}
const rateLabel = (r) => String(Math.round(exactRate(r) * 1000) / 1000);
/* the rate a file's times are counted in: a video's own, unless the one
   chosen is to count a video's too */
const ownRate = (f) => !!f && f.fps > 0 && prefs.video_rate !== false;
const rateOf = (f) => (ownRate(f) ? f.fps : prefs.fps > 0 ? prefs.fps : 24);
/* a time as the strip and the transcript show it: seconds and hundredths,
   the hours as the file's length has them, or frames, whose timecode is
   always hh:mm:ss:ff, as an editor's is */
const tc = (t, f = current()) =>
  prefs.frames ? timecode(t, rateOf(f)) : stamp(t, (f && f.duration) || 0);
/* how many characters f's times have: all as many as its length's, as
   stamp gives every time the hours of the file's length, and a frame
   count's always 11. The transcript's times' column is as wide (app.css,
   .pk-seg). */
const timeChars = (f) => tc(f.duration || 0, f).length;
/* a file's length as the strip shows it */
const lengthOf = (f) =>
  prefs.frames ? timecode(f.duration, rateOf(f)) : lengthHms(f.duration);

const baseName = (p) => p.split(/[\\/]/).pop();
const stemOf = (p) => baseName(p).replace(/\.[^.]+$/, "");
const extOf = (p) =>
  (baseName(p).match(/\.([^.]+)$/) || ["", ""])[1].toLowerCase();
/* the dot between two things on a line, a no-break space before it, so
   that a line breaking there ends with the dot rather than the next one
   starting with it (the catalog's strings have the same) */
const DOT = "\u00a0· ";
const esc = (s) =>
  String(s).replace(
    /[&<>"]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c],
  );
const mb = (b) => Math.round(b / 1e6);
const percent = (x) => Math.floor(Math.min(1, Math.max(0, x)) * 100);
const fileCount = (n) => t("count.files", { n });

/* the wordmark on each screen, which is the way to About there */
const WORDMARK = () =>
  `<button class="pk-wm" type="button" data-about aria-label="${esc(t("about.open"))}" title="${esc(t("about.open"))}">Piquito</button>`;

const isMac = () => st.platform === "macos";
const isWin = () => st.platform === "windows";
const isLinux = () => st.platform === "linux";
/* the Mac App Store's copy, in macOS's sandbox (scoped.rs): it may read a
   recording the user chose and write nothing beside it, so its saves go
   where the user says, by the dialog or one folder asked for */
const sandboxed = () => st.store && isMac();
const kbd = (k, shift = false) =>
  isMac()
    ? `${shift ? "⇧" : ""}⌘${k}`
    : `${t("key.ctrl")}+${shift ? `${t("key.shift")}+` : ""}${k}`;
/* A control's tooltip with its shortcut: the window itself shows none,
   so that its words are the transcript's. */
const tip = (label, k, shift = false) => keyTip(label, kbd(k, shift));
const keyTip = (label, key) => t("tip.with_key", { label, key });
const revealLabel = () =>
  t(isMac() ? "reveal.finder" : isWin() ? "reveal.explorer" : "reveal.folder");
const kindOf = (p) => (st.video.includes(extOf(p)) ? "video" : "audio");
const isMedia = (p) => st.media.includes(extOf(p));

/* --------------------------------------------------------------- views -- */

function viewName() {
  if (!st) return "";
  if (!st.ready || dl) return "setup";
  if (!files.length || home) return "ready";
  return batch && !current() ? "batch" : "work";
}

/* The view in sight: About covers the one beneath, which goes on as ever. */
const shown = () => (about ? "about" : viewName());

/* The start screen's top row and recent list as a column at the window's
   left, the side, where the window holds it at its least beside the work at
   the 680 px the window opens at, 920 (app.css, the side): "home" beside
   the drop zone, the bird in the list's place while it is empty, so that
   the controls and the zone are where they will be with files; "open"
   beside a file or the batch; "" for none. */
const SIDE = 300,
  SIDE_MIN = 240,
  SIDE_MAX = 480,
  WORK_MIN = 680;
const wide = matchMedia(`(min-width: ${SIDE_MIN + WORK_MIN}px)`);
function sideMode(v = viewName()) {
  if (!wide.matches) return "";
  if (v === "work" || v === "batch") return "open";
  return v === "ready" ? "home" : "";
}

/* The side's width: dragged at its edge, or fitted to its longest name by a
   double-click there, as a Finder column is; kept between runs
   (prefs.side, 0 for 300 px). Never under 240, where the model's button
   meets the wordmark, nor over 480, nor past what leaves the work its 680
   (a name a few pixels too long for 300). */
const sideMax = () =>
  Math.max(SIDE_MIN, Math.min(SIDE_MAX, innerWidth - WORK_MIN));
const sideWidth = (w = prefs.side || SIDE) =>
  Math.round(Math.max(SIDE_MIN, Math.min(w, sideMax())));
function showSide(w) {
  const px = sideWidth(w),
    edge = $("side-edge");
  document.documentElement.style.setProperty("--side", `${px}px`);
  edge.setAttribute("aria-valuenow", px);
  edge.setAttribute("aria-valuemin", SIDE_MIN);
  edge.setAttribute("aria-valuemax", sideMax());
  return px;
}
addEventListener("resize", () => {
  if (document.documentElement.dataset.side) showSide();
});

function render() {
  const v = viewName(),
    side = sideMode(v);
  if (side) document.documentElement.dataset.side = side;
  else delete document.documentElement.dataset.side;
  if (side) showSide();
  for (const id of ["setup", "ready", "batch", "work"])
    $(id).hidden = id !== v && !(id === "ready" && side === "open");
  if (v !== "work") pausePlayback();
  if (v === "setup") renderSetup();
  else if (v === "ready") renderReady();
  else if (v === "batch") renderBatch();
  else if (v === "work") renderWork();
  if (side === "open") renderReady();
  if (v === "work") lastOpen = current()?.recentId || "";
  if (v !== lastView) {
    const was = lastView;
    lastView = v;
    if (was) landKeys(v);
  }
}

/* The screen the keys were on gone, they go to the new one: its heading,
   which a screen reader reads out, on a file's screen or the batch's; back
   at the start, the row of the transcript just left, or Choose files. Left
   where they were, they were on nothing: a reader heard nothing, and Tab
   started again from the top (the keyboard audit, 2026-12-17). Where they
   are on something in sight, they stay. */
let lastView = "",
  lastOpen = "";
function landKeys(v) {
  const a = document.activeElement;
  if (a && a !== document.body && a.getClientRects().length) return;
  const seen = (el) => (el && el.getClientRects().length ? el : null);
  const to =
    v === "work"
      ? $("title")
      : v === "batch"
        ? $("batch-title")
        : v === "ready"
          ? seen(
              lastOpen &&
                $("recent-list").querySelector(
                  `[data-recent="${CSS.escape(lastOpen)}"]`,
                ),
            ) ||
            seen($("choose")) ||
            seen($("side-choose"))
          : $("setup-body").querySelector("h1, button");
  if (to) to.focus({ preventScroll: true });
}
wide.addEventListener("change", () => render());

async function refresh() {
  st = await invoke("status");
  prefs = st.prefs;
  // every list's ranking for the person's languages, by the core's rule,
  // and the models' credits for their details
  st.ranked = await rankedFor(myLangs()).catch(() => null);
  await loadCredits();
  // Transcribe again's download is its dialog's, not the setup's
  dl =
    st.download && !(redo && redo.dl && st.download.name === redo.dl.name)
      ? st.download
      : null;
  render();
  pump();
  upgrade();
}

/* What this build has for this computer that is not here, each never
   downloaded unasked and all told the same way (one policy where each had its own): a retired model's
   successor (st.upgrade: Parakeet Ultra in v3's place), an
   NPU's edition of a model that runs here, the catalog's newer files for
   one, the model recommended for the person's languages where it is more
   accurate than the one in use (moreAccurate), and the speaker model an
   update of the app added to the set while Speakers was on. The build's
   catalog against the models folder: nothing is asked of the network to
   know. Each has a key, what is offered and its size, so that one said
   Not now to stays unsaid until it is another. */
function offers() {
  const out = [];
  const better = moreAccurate();
  if (better) out.push(better);
  for (const m of st.catalog) {
    const what = { label: labelOf(m), mb: num(mb(m.bytes)) };
    if (m.name === st.upgrade && !m.have && !m.partial)
      out.push({ key: `better:${m.name}`, text: t("offers.better", what) });
    if (m.faster)
      out.push({
        key: `faster:${m.name}:${m.faster}`,
        text: t(isWin() ? "offers.faster_pc" : "offers.faster", what),
      });
    if (m.update)
      out.push({
        key: `update:${m.name}:${m.update}`,
        text: t("offers.update", what),
      });
  }
  if (speakersShort())
    out.push({
      key: `speakers:${st.diarizer.need}`,
      text: t("offers.speakers"),
    });
  return out;
}
/* A new model announced to the first of the person's languages, the one
   they speak most (the catalog's announce: models.json's, chosen by hand
   a release at a time), on the run after an upgrade past the version it
   came in (announced, model::announced) or since then while its offer is
   kept (prefs.pending_offer, keepOffer), where it is the model the core
   recommends for their languages (st.ranked), not here, and has more
   accuracy units there than the model in use: GigaAM for Russian where
   Ultra is in use (5 units to 4); or a model of one of their languages
   alone, Haas for Japanese, announced for it wherever it is among them. A
   file of the person's own counts as
   the catalog model it is a copy of (st.model_file_is); one that is no
   catalog model's, or none in use (setup's to choose), is offered
   nothing, and neither is a retired model, whose successor is offered as
   such (st.upgrade; the ranking has no retired model to compare). Its key
   is the model and the languages, so that Not now holds until either
   changes. Its words name the other languages it covers too, which the
   person would not lose by it; a language the model in use does not take
   counts as no units there. */
function moreAccurate() {
  const ranked = st.ranked || [];
  const used = st.model_file ? st.model_file_is : st.model;
  const now = ranked.find((r) => r.name === used);
  if (!used || !now) return null;
  const langs = myLangs();
  const fits = (r, first) => {
    const m = entryOf(r.name);
    return (
      m &&
      r.name !== used &&
      r.name !== st.upgrade &&
      !m.have &&
      !m.partial &&
      !begun.has(m.name) && // a download of it begun this run
      (m.announced || keptName() === m.name) &&
      (m.announce || []).includes(first)
    );
  };
  // a model of one of their languages alone, wherever it is among them,
  // where it takes that language's recordings from the one in use, or it
  // is their only language: in use in place of one that lacks it, it would
  // leave the others to no model
  const own = ranked.find(
    (r) =>
      entryOf(r.name)?.languages.length === 1 &&
      takes(r) &&
      (langs.length === 1 || besides().some((b) => b.name === r.name)) &&
      fits(r, entryOf(r.name).languages[0]),
  );
  const rec = own || ranked.find((r) => r.recommended);
  const first = own ? entryOf(own.name).languages[0] : langs[0];
  if (!rec || !fits(rec, first)) return null;
  const units = (r) => (r.dots.find(([l]) => l === first) || [])[1] || 0;
  if (!own && units(rec) <= units(now)) return null;
  const m = entryOf(rec.name);
  const also = rec.dots
    .filter(([l, n]) => l !== first && n != null)
    .map(([l]) => langName(l));
  const what = { label: labelOf(m), lang: langName(first) };
  return {
    key: `accurate:${m.name}:${langs.join(",")}`,
    add: true,
    text: also.length
      ? t("offers.accurate_also", { ...what, langs: listOf(also) })
      : t("offers.accurate", what),
  };
}
/* The model of the new model's offer kept (prefs.pending_offer,
   accurate:NAME:LANGUAGES), "" for none */
const keptName = () =>
  (/^accurate:([^:]+):/.exec(prefs.pending_offer || "") || [])[1] || "";
/* The new model's offer kept until the person acts on it, as the other
   offers stay until Not now: from the run after an upgrade that first
   made it, by its key, rewritten as the languages change while it still
   fits (its words name them); let go once the model is downloaded or a
   download of it begun, and with Not now. Checked at every refresh, it
   is let go for good where it would not be made now (moreAccurate): the
   languages changed, by the person or, where they set none, by the
   system's (myLangs), or the recommendation or the model in use did, so
   it does not come back when they change back. Not on a ranking that
   failed or is not asked yet, which says nothing of it. */
function keepOffer() {
  const name = keptName(),
    m = name && entryOf(name);
  if (m && (m.have || m.partial || begun.has(name))) {
    setPref("pending_offer", null);
    return;
  }
  const o = moreAccurate();
  if (o && o.key !== prefs.pending_offer && !offerSeen(o))
    setPref("pending_offer", o.key);
  else if (!o && name && (st.ranked || []).length)
    setPref("pending_offer", null);
}
/* The models a download was begun of this run (downloadModel): the new
   model's offer is not made again for one (moreAccurate), even where the
   download was cancelled before any of it was kept, and one kept is let
   go (keepOffer). A later run, past the one it was announced on, has
   neither the announcement nor the record to make it from. */
const begun = new Set();
/* A model's download begun, from any of the screens that start one */
async function downloadModel(args) {
  for (const n of [args.name, ...(args.with || [])]) begun.add(n);
  if (keptName() === args.name) await setPref("pending_offer", null);
  return invoke("download_model", args);
}
/* Speakers asked for, and some of its models here but not all: an update
   of the app added one. Speakers is off until it is downloaded. */
const speakersShort = () => {
  const d = st.diarizer;
  return !!d && !!prefs.speakers && !d.have && d.need > 0 && d.need < d.bytes;
};
/* said Not now to: prefs.offers_seen, and the successor's of before */
const offerSeen = (o) =>
  (prefs.offers_seen || []).includes(o.key) ||
  (o.key.startsWith("better:") && !!st.upgrade_declined);

/* The start screen's one line for them: what it is where there is one,
   how many where several, with Manage models, where each is downloaded
   and stays offered, and Not now, which holds until a later build offers
   something else. Not while one of them downloads. Once a retired model's
   successor is here, one line says it took the place, once. */
function upgrade() {
  if (st.replaced) {
    const m = inUse();
    st.replaced = null;
    invoke("seen_replaced").catch(() => {});
    if (m) toast(t("models.replaced", { label: labelOf(m) }));
  }
  keepOffer();
  const all = offers(),
    show = all.some((o) => !offerSeen(o)) && !dl && !enc;
  $("upgrade").hidden = !show;
  if (show)
    $("upgrade-text").textContent =
      all.length === 1 ? all[0].text : t("offers.several", { n: all.length });
}

const current = () => files.find((f) => f.id === sel) || null;
const waiting = () => files.filter((f) => f.step === "waiting").length;
const busy = (f) => ["reading", "loading", "transcribing"].includes(f.step);
/* waiting its turn or being transcribed */
const live = (f) => f.step === "waiting" || busy(f);

/* --------------------------------------------------------------- model -- */

const inUse = () => st.catalog.find((m) => m.name === st.model);
/* The models that take a language's recordings from the catalog model in
   use (editions::beside: Haas, Japanese from nano), each { language, name,
   here }: a recording that begins in that language is transcribed by its
   own model once that is here. None beside a file of the person's own. */
const besides = () => (st.model_file ? [] : inUse()?.beside || []);
/* those that do, on this computer: none where the one in use is chosen for
   every recording (st.alone). With any, the choice is Automatic. */
const besideHere = () => (st.alone ? [] : besides().filter((b) => b.here));
const isAutomatic = () => besideHere().length > 0;
/* The header's, both on Automatic: "Cohere nano + Haas" */
function modelLabel() {
  if (st.model_file) return ownLabel();
  const m = inUse();
  if (!m) return t("models.choose");
  return besideHere().reduce(
    (label, b) => t("models.pair", { label, other: labelOf(entryOf(b.name)) }),
    labelOf(m),
  );
}

/* a catalog model's name and what it transcribes, in the window's words;
   and its full name (Cohere Transcribe 2 Nano), the one a list of models
   gives it: the model menu's, Manage models' and the cards'. The short
   name (Cohere nano) is the header's button's and a sentence's. */
const labelOf = (m) => t(`catalog.${m.key}`);
const aboutOf = (m) => t(`catalog.${m.key}.about`);
const fullOf = (m) => t(`catalog.${m.key}.full`);
const entryOf = (name) => st.catalog.find((m) => m.name === name);

/* A model's name as the window gives it, by its catalog name: the
   catalog's; a retired one's, by its name (catalog.NAME: Parakeet v3,
   whose key is Ultra's); else a file's name without .pkf, for a file of
   the person's own. */
function nameOfModel(name) {
  const m = entryOf(name);
  if (m) return labelOf(m);
  const k = `catalog.${name}`;
  return k in WORDS ? t(k) : stemOf(name || "");
}
/* a file of the person's own, in use: by the model it is a copy of
   (st.model_file_is, model::choose_file), else by its file's name */
const ownLabel = () =>
  st.model_file_is ? nameOfModel(st.model_file_is) : stemOf(st.model_file);

/* A model's size as every list gives it, the same bytes the same words
   everywhere: GB to one place from 1 GB, else MB (2.2 GB, never 2,225 MB
   in one list and 2.2 GB in the next) */
const sizeOf = (bytes) =>
  bytes >= 1e9
    ? t("models.size_gb", { gb: num(bytes / 1e9, 1) })
    : t("models.size_mb", { mb: num(mb(bytes)) });

/* A download starts with what it already has; its first event follows at
   once. with, the models that come with m in the same download, setup's
   for a language of its own. */
async function startDownload(m, withThem = []) {
  const set = [m, ...withThem];
  const sum = (f) => set.reduce((n, x) => n + f(x), 0);
  // of several, one here is what the same download brought before it was
  // paused or the window closed (download.rs, Job::new)
  dl = {
    name: m.name,
    with: withThem.map((x) => x.name),
    step: "downloading",
    got: sum((x) => (x.have ? x.bytes : x.partial)),
    total: sum((x) => x.bytes),
    speed: 0,
    host: "",
    problem: null,
    retry: false,
    trying: false,
  };
  render();
  try {
    await downloadModel({ name: m.name, with: dl.with });
  } catch (e) {
    dl = null;
    render();
    toastErr(e);
  }
}

async function useOwnFile() {
  try {
    if (!(await invoke("use_model_file"))) return false;
    if (dl) await invoke("cancel_download");
    await refresh();
    return true;
  } catch (e) {
    toastErr(e);
    return false;
  }
}

/* A language's name in the window's language: langName as a sentence has
   it (French's "allemand"), langLabel as a menu, a chip or a row has it, on
   its own, its first letter a capital ("Allemand"). English's are the same. */
const langNames = (() => {
  try {
    return new Intl.DisplayNames([LANG, "en"], { type: "language" });
  } catch {
    return null;
  }
})();
/* The names Intl leaves out come from the app's own words, lang.<code>, so
   they are translated with the rest: WebView2's gives Bashkir back as "ba"
   (its add-language menu and GigaAM's languages, on the X Elite under
   Windows 11, 2026-12-19), the one code of the catalog's it could not name */
const langName = (c) => {
  const n = langNames && langNames.of(c);
  if (n && n !== c) return n;
  return typeof WORDS[`lang.${c}`] === "string" ? t(`lang.${c}`) : c;
};
const langLabel = (c) => {
  const n = langName(c);
  return n.charAt(0).toLocaleUpperCase(LANG) + n.slice(1);
};
const ownLang = () => (navigator.language || "en").slice(0, 2).toLowerCase();
const langsOf = (m) =>
  m.languages
    .map((c) => ({ c, n: langLabel(c) }))
    .sort((a, b) => a.n.localeCompare(b.n, LANG));

/* Automatic, the first choice in the model menu and in Manage models where
   models here divide the languages between them: the general one, m, that
   in use, else the catalog's first here, and those that take a
   language's recordings from it, its; null where none do. Each model is a
   choice of its own under it, for every recording. Before, the menu had
   Haas unticked under the general model's tick, "For recordings in
   Japanese": choosing it looked like turning it on, and sent English
   recordings to it too (2026-12-23). */
function automatic() {
  for (const m of [inUse(), ...st.catalog]) {
    const its = m && m.have ? (m.beside || []).filter((b) => b.here) : [];
    if (its.length) return { m, its };
  }
  return null;
}
/* Which model Automatic uses for which of the person's languages, "English:
   Cohere nano · Japanese: Haas"; the general one's as the other languages
   where they are more than three, or none of theirs; and those that neither
   has: with GigaAM here for Russian, the line had left Russian out, and its
   recordings go to nano, which lacks it (2026-12-23) */
function automaticLine({ m, its }) {
  const line = (langs, label) => {
    const said = listOf(langs.map(langName));
    return t("models.auto_lang", {
      langs: said.charAt(0).toLocaleUpperCase(LANG) + said.slice(1),
      label,
    });
  };
  const label = labelOf(m),
    own = its.map((b) => line([b.language], labelOf(entryOf(b.name)))),
    rest = myLangs().filter(
      (l) => m.languages.includes(l) && !its.some((b) => b.language === l),
    ),
    lacks = myLangs().filter(
      (l) => !m.languages.includes(l) && !its.some((b) => b.language === l),
    );
  return [
    ...(rest.length && rest.length <= 3
      ? [line(rest, label), ...own]
      : [...own, t("models.auto_rest", { label })]),
    ...(lacks.length
      ? [t("models.lacks", { langs: listOf(lacks.map(langName)) })]
      : []),
  ].join(DOT);
}
/* The model of that name in use, for every recording where Automatic is
   offered in its place; or, "" for the name, Automatic. Says which. */
async function useModel(name) {
  const auto = automatic();
  if (name) await invoke("choose_model", { name, alone: auto ? true : null });
  else await invoke("choose_model", { name: auto.m.name, alone: false });
  await refresh();
  toast(
    name
      ? t("models.using", { label: labelOf(entryOf(name)) })
      : t("models.auto_on"),
  );
}

/* The model menu: what the model in use is asked, the models here to
   choose from, Automatic first where models here divide the languages
   (automatic), and Manage models. Each model by its full name, its file's
   name its tooltip; the check is the model in use. A retired model in use
   is its successor's row (main.rs, status), and is here. A file of the
   person's own in use is a row of its own, named as the header names it,
   its path under that. */
function modelMenu(anchor, keys) {
  const using = st.model_file ? st.model_file_is : st.model;
  const row = (attrs, label, on, small = "") =>
    `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="${on}" ${attrs}><span>${esc(label)}</span>${small ? `<small class="pk-sub">${esc(small)}</small>` : ""}${on ? ICON.check : ""}</button>`;
  const sep = `<div class="pk-menu-sep" aria-hidden="true"></div>`;
  const items = [];
  // the Transcript choice, where the model in use writes both ways (the
  // catalog's clean, model.rs): one choice for every such model, verbatim
  // to begin with (model.rs, Prefs::clean)
  if (entryOf(using)?.clean) {
    items.push(
      `<div class="pk-menu-head" role="presentation">${esc(t("models.transcript"))}</div>` +
        row('data-clean="0"', t("models.verbatim"), !prefs.clean) +
        row('data-clean="1"', t("models.clean"), !!prefs.clean) +
        sep,
    );
  }
  // the models here: a menu of what can be chosen now. What each is for,
  // which Automatic uses for which language, the others to download and a
  // model file of the person's own are Manage models' (openManage), where
  // there is room to say so; here, only that a model is for one language.
  const auto = automatic();
  if (auto)
    items.push(
      row(
        'data-auto="1"',
        t("models.auto"),
        isAutomatic(),
        t("models.auto_by"),
      ),
    );
  const isOn = (m) => !st.model_file && !isAutomatic() && st.model === m.name;
  for (const m of st.catalog) {
    if (m.have || isOn(m))
      items.push(
        row(
          `data-model="${m.name}" title="${esc(m.name)}"`,
          fullOf(m),
          isOn(m),
          m.languages.length === 1 ? aboutOf(m) : "",
        ),
      );
  }
  if (st.model_file) {
    items.push(
      `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="true" data-model="">` +
        `<span>${esc(ownLabel())}</span><small title="${esc(st.model_file)}">${esc(st.model_file)}</small>${ICON.check}</button>`,
    );
  }
  items.push(
    sep +
      `<button class="pk-mi" type="button" role="menuitem" data-manage="1"><span>${esc(t("models.manage"))}</span></button>`,
  );
  openMenu(anchor, keys, items.join(""), "down right", (m) => {
    m.onclick = async (e) => {
      const b = e.target.closest(".pk-mi");
      if (!b) return;
      // Space's choice leaves the menu open, drawn again for it: a model's
      // may bring the Transcript choice or take it away
      const stay = menuStay && b.getAttribute("role") === "menuitemradio",
        again = () => stay && remenu(anchor, () => modelMenu(anchor, true));
      if (!stay) closeMenu();
      if (b.dataset.clean) {
        const clean = b.dataset.clean === "1";
        if (clean === !!prefs.clean) return;
        await setPref("clean", clean);
        again();
        return toast(t(clean ? "models.clean_on" : "models.verbatim_on"));
      }
      if (b.dataset.manage) {
        // the models folder as it is now, not at the last status: an NPU
        // run deletes the whole .pkf (editions::ran), and status puts a
        // waiting update in place (main.rs, settle_idle)
        await refresh().catch(toastErr);
        return openManage(anchor);
      }
      const entry = st.catalog.find((x) => x.name === b.dataset.model);
      if (b.getAttribute("aria-checked") === "true") return;
      if (!entry && !b.dataset.auto) return;
      if (entry && !entry.have) {
        closeMenu();
        return startDownload(entry);
      }
      try {
        await useModel(entry ? entry.name : "");
        again();
      } catch (err) {
        toastErr(err);
      }
    };
  });
}

/* ------------------------------------------------------------- models -- */

/* The person's languages, the first the one they speak most: those they
   chose that the catalog offers, else the system's where it is offered,
   else English. */
const myLangs = () => {
  const offered = new Set(st.catalog.flatMap((m) => m.languages));
  const mine = (prefs.languages || []).filter((l) => offered.has(l));
  if (mine.length) return mine;
  return [offered.has(ownLang()) ? ownLang() : "en"];
};

/* The catalog ranked for some languages by the core's rule (main.rs,
   ranked; editions::recommend, which the site's guide prints): the
   recommended model first, of those that cover the most of them the most
   accurate that runs well here (the fastest where none does), then the
   fastest, then the smaller download, and why (only, runs_well, fastest,
   accurate, faster, smaller); then
   those that cover more of them, the more accurate, the faster, the
   smaller. Each with its accuracy units in each language (dots, null
   where it is not offered for one), the languages it alone is offered
   for (only), its speed here in bolts and its download here. One ranking
   for every list, so that a recommendation never contradicts the meters
   under it: setup's, Manage models' and Add a model's are the person's
   languages' (st.ranked, asked with each status), Transcribe again's the
   transcript's language's. */
const rankedFor = (languages) => invoke("ranked", { languages });

/* whether a model of the list takes one of the languages it is ranked for:
   setup's and Add a model's leave out one that takes none (Haas for an
   English speaker), which would only be passed over */
const takes = (r) => r.dots.some(([, n]) => n != null);

/* the languages changed: the lists ranked for them again */
async function setLangs(list) {
  await setPref("languages", list);
  st.ranked = await rankedFor(myLangs()).catch(() => st.ranked);
}

/* Who made each model, its license and its page (the credits command, as
   About's Models lists them), for a card's details: asked once */
let modelCredits = null;
async function loadCredits() {
  if (modelCredits) return;
  try {
    modelCredits = JSON.parse(await invoke("credits"));
  } catch {
    modelCredits = [];
  }
}

const listOf = (xs) => {
  try {
    return new Intl.ListFormat(LANG, {
      style: "long",
      type: "conjunction",
    }).format(xs);
  } catch {
    return xs.join(", ");
  }
};
/* a list with no "and" in it, for one a count follows: "English, Chinese",
   with what the language puts between the first two of three. (Intl's own
   list without one, its "unit", is for "3 ft 7 in": Russian and Japanese
   have a space in it and no comma.) */
const listShort = (xs) => {
  try {
    const [, between] = new Intl.ListFormat(LANG).formatToParts([
      "1",
      "2",
      "3",
    ]);
    return xs.join(between.value);
  } catch {
    return xs.join(", ");
  }
};
/* what goes between two sentences: a space, but in the languages written
   without them */
const GAP = /^(ja|zh|th|lo|km|my)\b/.test(LANG) ? "" : " ";

/* Accuracy in a language as a meter of five units (editions::units): the
   part of a model's gap to the language's most accurate model that the
   everyday recordings are sure of, five within one more error in a hundred
   words, then 2.5, 5 and 10. Its words, "Accuracy in German: 4 of 5", are
   a screen reader's and a pointer's (the tooltip); one with none is a
   drawing alone. */
const named = (label) =>
  label
    ? ` role="img" aria-label="${esc(label)}" title="${esc(label)}"`
    : ' aria-hidden="true"';
const meterHtml = (n, label) =>
  `<span class="pk-meter"${named(label)}>` +
  [1, 2, 3, 4, 5]
    .map((i) => `<i${i <= n ? ' class="is-on"' : ""}></i>`)
    .join("") +
  `</span>`;

/* Speed on this computer as one to three bolts (Ranked.bolts): beside the
   list's fastest model where the speed probe has measured this computer
   (editions::hybrid_bolts), else 60x real time or more, 20x or more, under
   that; the unlit ones say it is out of three. Feather's zap, filled, the
   design system's speed mark. */
const BOLT = '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>';
const SPEED = ["", "models.speed_1", "models.speed_2", "models.speed_3"];
function boltsHtml(n, said = true) {
  if (!n) return "";
  return (
    `<span class="pk-bolts"${named(said && t(SPEED[n]))}>` +
    [1, 2, 3]
      .map(
        (i) =>
          `<svg viewBox="0 0 24 24" aria-hidden="true"${i <= n ? ' class="is-on"' : ""}>${BOLT}</svg>`,
      )
      .join("") +
    `</span>`
  );
}

/* What a model does in the languages asked for, in a row's line: the ones
   it alone is offered for in words ("The only model for Kazakh"), where a
   meter would compare it with nothing; its meter in each of the others it
   is offered for, named, in their order (only the name where it has no
   rate there); those it lacks together ("Lacks Chinese and Arabic"); then
   its speed here, where it is offered for one of them: a model that
   transcribes none of them is no choice for them, however fast. */
function rankHtml(r) {
  const only = r.only || [];
  const out = [];
  if (only.length)
    out.push(
      `<span class="pk-only">${esc(t("models.only", { langs: listOf(only.map(langName)) }))}</span>`,
    );
  for (const [l, n] of r.dots) {
    if (n == null || only.includes(l)) continue;
    const label = langLabel(l);
    out.push(
      `<span class="pk-dlang">` +
        (n
          ? meterHtml(
              n,
              t("models.accuracy_in", { language: langName(l), n }),
            ) + `<span aria-hidden="true">${esc(label)}</span>`
          : `<span>${esc(label)}</span>`) +
        `</span>`,
    );
  }
  const lacks = r.dots.filter(([, n]) => n == null).map(([l]) => langName(l));
  if (lacks.length)
    out.push(
      `<span>${esc(t("models.lacks", { langs: listOf(lacks) }))}</span>`,
    );
  if (r.dots.some(([, n]) => n != null)) out.push(boltsHtml(r.bolts));
  return out.join("");
}

/* the day or month its maker published it, as the language writes it */
function releasedOn(d) {
  const [y, mo, da] = d.split("-").map(Number);
  if (!y) return "";
  return new Date(y, (mo || 1) - 1, da || 1).toLocaleDateString(LANG, {
    year: "numeric",
    month: "long",
    ...(da ? { day: "numeric" } : {}),
  });
}

/* A card's details: every language the model transcribes, when it came
   out, its license and its page (About's Models has the same) */
function detailsHtml(m) {
  const c = (modelCredits || []).find((x) => x.name === m.name) || {};
  const row = (k, v) =>
    v ? `<span class="pk-det-k">${esc(t(k))}</span><span>${v}</span>` : "";
  return (
    `<span class="pk-det">` +
    row("models.languages", esc(listOf(langsOf(m).map((x) => x.n)))) +
    row("models.released", m.released ? esc(releasedOn(m.released)) : "") +
    row("models.license", c.license ? esc(c.license) : "") +
    row(
      "models.source",
      c.source
        ? `<a class="pk-ext" href="${esc(c.source)}"><span class="pk-nowrap">${esc(t("models.model_page"))}${ICON.external}</span></a>`
        : "",
    ) +
    `</span>`
  );
}

/* A button's words, and the same as its aria-label, for one inside a row's or
   a card's <label>: WebKit names a button there by the label's text, so
   VoiceOver read Download as "Parakeet Ultra 580 MB Faster on this Mac"
   (the accessibility tree on macOS 27.2, 2026-12-23). */
const btnWords = (words) => `aria-label="${esc(words)}">${esc(words)}</button>`;

/* A model as a card, setup's, Add a model's and Transcribe again's: its
   name, and its download's size or Downloaded; who made it and its
   catalog name; then o.line, or its meter in each language asked for and
   its speed here (rankHtml), with Recommended (not where o.noTag) and why
   under them where that says something the line doesn't; then its
   details where open. One of several has a radio (o.group): chosen
   (o.on), or not to be chosen (o.disabled). A Details button where
   o.details. */
function cardHtml(r, o = {}) {
  const m = entryOf(r.name);
  const id = `${o.group || "rec"}-${m.key}`;
  const tagged = (r.recommended || r.beside) && !o.noTag && o.line == null;
  const marks = tagged
    ? `<span class="pk-tag">${esc(t("models.recommended"))}</span>`
    : "";
  const why = tagged && !r.beside && !o.pair ? whyLine(r, true) : "";
  // its catalog name in the line's words, in the mono of the files'
  const by = esc(t("models.by", { by: m.by, name: "⁣" })).replace(
    "⁣",
    `<span class="pk-mono">${esc(m.name)}</span>`,
  );
  const tag = o.group ? "label" : "div";
  const stamp =
    o.stamp ??
    (m.have
      ? t("models.downloaded")
      : sizeOf(Math.max(0, r.bytes - (m.partial || 0))));
  return (
    `<${tag} class="pk-choice pk-card${o.group ? "" : " pk-rec"}${o.on ? " is-on" : ""}" data-card="${m.name}">` +
    (o.group
      ? `<input type="radio" name="${o.group}" value="${m.name}"${o.on ? " checked" : ""}${o.disabled ? " disabled" : ""} aria-describedby="${id}">`
      : "") +
    `<span class="pk-name">${esc(fullOf(m))}</span>` +
    `<span class="pk-stamp">${esc(stamp)}</span>` +
    `<span class="pk-desc" id="${id}"><span class="pk-by">${by}</span>` +
    `<span class="pk-l3">${o.line != null ? esc(o.line) : rankHtml(r)}${marks}</span>` +
    (why ? `<span class="pk-whyline">${esc(why)}</span>` : "") +
    `</span>` +
    (o.details
      ? `<button class="pk-linkbtn pk-chev" type="button" data-details="${m.name}" aria-expanded="${!!o.open}" ${btnWords(t("models.details"))}`
      : "") +
    (o.open ? detailsHtml(m) : "") +
    `</${tag}>`
  );
}

/* What setup's card says it covers: the person's languages it transcribes
   by name, then how many more it has ("Covers English, Chinese and 12
   more languages."), or theirs alone ("Covers English.") */
function coversLine(m, langs) {
  const mine = langs.filter((l) => m.languages.includes(l)).map(langName);
  const more = m.languages.length - mine.length;
  return more
    ? t("setup.covers_more", { langs: listShort(mine), n: more })
    : t("setup.covers", { langs: listOf(mine) });
}

/* and, of two recommended together, the languages neither transcribes,
   which the general one's card says ("Lacks Russian."): the sentence under
   the cards has which transcribes what (pairLine), where alone it says this
   (whyLine) */
function lacksLine(r) {
  const lacks = r.dots.filter(([, n]) => n == null).map(([l]) => langName(l));
  return lacks.length ? GAP + t("setup.lacks", { langs: listOf(lacks) }) : "";
}

/* Why the recommended model is the one, in a sentence: the languages it
   lacks, where none covers them all; else the rule's reason (editions::Why),
   said of the person's languages it covers, or of this computer where its
   speed here decided it. In a list (inList), nothing where the card's line
   says it already ("The only model for Kazakh", of every language), or where the core gave no
   reason (the catalog's order, setupList's). */
function whyLine(r, inList) {
  const has = r.dots.filter(([, n]) => n != null).map(([l]) => langName(l));
  const lacks = r.dots.filter(([, n]) => n == null).map(([l]) => langName(l));
  if (lacks.length) return t("setup.why_lacks", { langs: listOf(lacks) });
  // with several languages each reason holds among the models that cover
  // them all (editions.rs, recommend), and the sentence says so: "The most
  // accurate model for Russian and English" read as the most accurate in
  // each, where GigaAM has 4 units in English and nano 5
  const langs = listOf(has);
  const many = has.length > 1;
  switch (r.why) {
    case "only":
      // the card's line names the languages only it takes ("The only
      // model for Kazakh"), so the sentence adds nothing where those are
      // all of them; with Kazakh and English it says it covers both
      return inList && r.dots.every(([l]) => r.only.includes(l))
        ? ""
        : t(many ? "setup.why_only_several" : "setup.why_only", { langs });
    case "runs_well":
      return many
        ? t("setup.why_runs_well_several", { langs })
        : t("setup.why_runs_well");
    case "fastest":
      return many
        ? t("setup.why_fastest_several", { langs })
        : t("setup.why_fastest");
    case "accurate":
      return t(many ? "setup.why_accurate_several" : "setup.why_accurate", {
        langs,
      });
    case "faster":
      return many
        ? t("setup.why_faster_several", { langs })
        : t("setup.why_faster");
    case "smaller":
      return many
        ? t("setup.why_smaller_several", { langs })
        : t("setup.why_smaller");
  }
  return inList ? "" : t("setup.why", { langs });
}

/* How do I select a model?, under a list of models to choose from: a
   part's own link, 16 under it, which opens the sheet of the same title */
const rankHelpHtml = () =>
  `<p class="pk-rankhelp"><button class="pk-linkbtn" type="button" data-rankhelp="1" aria-haspopup="dialog">${esc(t("models.how"))}</button></p>`;

/* The person's languages, named in a line with Change; changed in place,
   setup's or Manage models' (where): each a chip with its ✕ (not the last
   one), Add a language… (addLangMenu), and Done, which folds them back
   into the line. lead is the line's words. */
let langsEditing = ""; // where they are being changed: "setup", "manage" or "add"
function langsHtml(where, lead) {
  const langs = myLangs();
  if (langsEditing !== where)
    return (
      `<div class="pk-spread pk-langs-line"><span class="pk-small">${esc(t(lead, { langs: listOf(langs.map(langName)) }))}</span>` +
      `<button class="pk-linkbtn" type="button" data-langs-edit="${where}">${esc(t("setup.change"))}</button></div>`
    );
  return (
    `<div class="pk-langchips"><span class="pk-small" id="langs-label">${esc(t("models.languages"))}</span>` +
    langs
      .map(
        (l) =>
          `<span class="pk-langchip">${esc(langLabel(l))}` +
          (langs.length > 1
            ? `<button class="pk-langchip-x" type="button" data-drop-lang="${l}" aria-label="${esc(t("models.drop_lang", { language: langName(l) }))}">${ICON.x}</button>`
            : "") +
          `</span>`,
      )
      .join("") +
    `<button class="pk-btn pk-btn-ghost pk-langchip-add" id="add-lang" type="button" aria-haspopup="menu" aria-expanded="false">${esc(t("models.add_lang"))}</button>` +
    `<button class="pk-linkbtn pk-langs-done" type="button" data-langs-done="1">${esc(t("models.langs_done"))}</button></div>`
  );
}

/* the screens the languages show on, drawn again for them */
function langsRedraw() {
  if (!$("manage").hidden) renderManage();
  if (!st.ready) {
    setupKey = "";
    renderSetup();
  } else {
    upgrade(); // the start screen's line, which may offer for them, and the kept one checked (keepOffer)
  }
}

/* A click in a place that shows the languages: Change, a chip's ✕, Add a
   language…, Done. True where it was one of them. */
async function langsClick(e) {
  const edit = e.target.closest("[data-langs-edit]");
  if (edit) {
    langsEditing = edit.dataset.langsEdit;
    langsRedraw();
    $("add-lang")?.focus({ preventScroll: true });
    return true;
  }
  if (e.target.closest("[data-langs-done]")) {
    const where = langsEditing;
    langsEditing = "";
    langsRedraw();
    document
      .querySelector(`[data-langs-edit="${where}"]`)
      ?.focus({ preventScroll: true });
    return true;
  }
  const add = e.target.closest("#add-lang");
  if (add) {
    addLangMenu(add, !e.detail);
    return true;
  }
  const x = e.target.closest("[data-drop-lang]");
  if (x) {
    const l = x.dataset.dropLang;
    await setLangs(myLangs().filter((c) => c !== l));
    langsRedraw();
    $("add-lang")?.focus({ preventScroll: true });
    return true;
  }
  return false;
}

function addLangMenu(anchor, keys) {
  const mine = myLangs();
  const items = redoLangs()
    .filter(({ c }) => !mine.includes(c))
    .map(
      ({ c, n }) =>
        `<button class="pk-mi" type="button" role="menuitem" data-lang="${c}"><span>${esc(n)}</span></button>`,
    );
  openMenu(anchor, keys, items.join(""), "down", (m) => {
    m.onclick = async (e) => {
      const b = e.target.closest(".pk-mi");
      if (!b) return;
      closeMenu();
      await setLangs([...mine, b.dataset.lang]);
      langsRedraw();
      $("add-lang")?.focus({ preventScroll: true });
    };
  });
}

/* Add a model's download, in Manage models' list: its row says how far it
   has got, and once it is in it is the model in use, the one before kept
   on this computer; or takes its language's recordings from the one in
   use (besides). */
let pickDl = null; // { name, step, got, total }

async function addModel(name) {
  const m = entryOf(name);
  if (!m) return;
  pickDl = { name, step: "downloading", got: m.partial || 0, total: m.bytes };
  manageView = "list";
  renderManage();
  focusManage();
  try {
    await downloadModel({ name, only: true });
  } catch (e) {
    pickDl = null;
    renderManage();
    toastErr(e);
  }
}

/* the download events of Add a model's */
async function pickDownload(s) {
  if (s.step === "done") {
    const { name } = pickDl;
    pickDl = null;
    // one that takes a language's recordings from the model in use leaves
    // that in use
    const its = besides().filter((b) => b.name === name);
    try {
      if (!its.length) await invoke("choose_model", { name });
      // and is for Automatic, where that one was for every recording
      else if (st.alone)
        await invoke("choose_model", { name: st.model, alone: false });
    } catch (e) {
      toastErr(e);
    }
    await refresh();
    if (!$("manage").hidden) renderManage();
    const m = entryOf(name);
    if (its.length)
      return toast(
        t("models.ready_for", {
          label: labelOf(m),
          lang: listOf(its.map((b) => langName(b.language))),
        }),
      );
    toast(t("models.ready", { label: m ? labelOf(m) : name }));
    return;
  }
  pickDl = s.step === "cancelled" ? null : { ...pickDl, ...s };
  if (s.step === "cancelled") await refresh();
  if (!$("manage").hidden) renderManage();
}

/* -------------------------------------------------------------- manage -- */

/* Manage models, in every edition's model menu (the approved review's):
   the person's languages; the models on this computer as one list of
   choices, Automatic first where they divide the languages (automatic),
   the chosen one what new transcriptions use, each model with its
   size, its meter in their languages and its speed here (rankHtml) and a
   ⋯ menu of Details and Delete…,
   and a file of the person's own in use; under them what this build
   offers for one of them (Faster on the NPU, an Update, a retired model's
   successor), and Add a model…, which opens setup's ranked list in the
   same dialog (manageView "add"), a back arrow in its header; then the
   speaker models; and what they all come to, with where they are, in its
   foot. A download under way of a model for setup has the window to
   itself (setup), so none is listed here.

   A model downloaded from Add a model shows how far it has got in the
   list and is the chosen one once it is in. What a stopped download kept
   is listed, to delete. Delete asks first, saying what it frees and what
   follows: the model in use gives way to another downloaded one, which
   the toast names, or, the last, to choosing one again (main.rs,
   delete_model). The speaker models are listed under the models and count
   in the total; their Delete waits while a find or a transcription with
   speakers has them (heldOf), and the names found already stay with their
   transcripts. */
let manageFrom = null; // the button it opened from, which gets the keyboard back
let manageView = "list"; // "list", or "add": Add a model
let manageOpen = new Set(); // the models whose details are open, by name
let addPick = null; // the model chosen in Add a model
let addLangs = null; // the languages it was chosen for

async function openManage(from, view = "list") {
  if (!$("manage").hidden) return;
  manageFrom = from;
  manageView = view;
  manageOpen = new Set();
  await loadCredits();
  $("manage").hidden = false;
  renderManage();
  focusManage();
}

/* Esc backs out one step: Add a model to the list (all, the dialog's ✕
   and a click outside it, closes it whatever it shows). False if it was
   not open. */
function closeManage(all) {
  if ($("manage").hidden) return false;
  if (manageView === "add" && !all) {
    manageView = "list";
    langsEditing = "";
    renderManage();
    $("manage-body")
      .querySelector("[data-add]")
      ?.focus({ preventScroll: true });
    return true;
  }
  $("manage").hidden = true;
  manageView = "list";
  if (langsEditing === "manage" || langsEditing === "add") langsEditing = "";
  if (manageFrom && manageFrom.isConnected)
    manageFrom.focus({ preventScroll: true });
  manageFrom = null;
  return true;
}

const focusManage = () =>
  (
    $("manage-body").querySelector(
      "input:checked:not([disabled]), button:not([disabled])",
    ) || $("manage-close")
  ).focus({ preventScroll: true });

/* a row's ⋯, its menu Details and Delete… (rowMenu) */
const moreBtn = (name, label, part) =>
  `<button class="pk-btn pk-btn-ghost pk-btn-ico pk-more" type="button" data-more="${name}"${part ? ' data-part="1"' : ""} aria-haspopup="menu" aria-expanded="false" ` +
  `title="${esc(t("manage.more", { label }))}" aria-label="${esc(t("manage.more", { label }))}">${ICON.dots}</button>`;

function renderManage() {
  const add = manageView === "add";
  $("manage-title").textContent = t(add ? "manage.add_title" : "manage.title");
  $("manage-back").hidden = !add;
  if (add) return renderAdd();
  const ranked = st.ranked || [];
  let used = 0;
  // Automatic, where models here divide the languages, and the models here,
  // in the ranked order, the one Add a model is downloading among them
  const auto = automatic();
  const rows = ranked
    .map((r) => ({ r, m: entryOf(r.name) }))
    .filter(({ m }) => m && (m.have || (pickDl && pickDl.name === m.name)))
    .map(({ r, m }) => {
      const d = pickDl && pickDl.name === m.name ? pickDl : null;
      const on = !d && !st.model_file && !isAutomatic() && st.model === m.name;
      const id = `here-${m.key}`;
      if (!d) used += m.bytes;
      const pct = d ? Math.floor((100 * d.got) / (d.total || 1)) : 0;
      const sub = d
        ? `<span class="pk-small">${esc(
            d.step === "failed"
              ? t("download.stopped_at", {
                  got: num(mb(d.got)),
                  total: num(mb(d.total)),
                })
              : d.step === "checking"
                ? t("download.checking")
                : t("models.downloading", { pct: num(pct) }),
          )}</span>` +
          (d.step !== "failed"
            ? `<span class="pk-bar pk-bar-sm" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}"><i style="width:${pct}%"></i></span>`
            : "")
        : rankHtml(r);
      const acts = d
        ? (d.step === "failed"
            ? `<button class="pk-btn" type="button" data-pick-retry="1" ${btnWords(t("download.try_again"))}`
            : "") +
          `<button class="pk-btn" type="button" data-pick-cancel="1" ${btnWords(t("download.cancel"))}`
        : moreBtn(m.name, fullOf(m));
      return (
        `<li><label class="pk-mrow${on ? " is-on" : ""}">` +
        `<input type="radio" name="here" value="${m.name}"${on ? " checked" : ""}${d ? " disabled" : ""} aria-describedby="${id}">` +
        `<span class="pk-name">${esc(fullOf(m))}</span>` +
        `<span class="pk-stamp">${esc(sizeOf(m.bytes))}</span>` +
        `<span class="pk-mrow-acts">${acts}</span>` +
        `<span class="pk-mrow-sub" id="${id}">${sub}</span>` +
        (d ? "" : offerLine(m)) +
        (manageOpen.has(m.name) ? detailsHtml(m) : "") +
        `</label></li>`
      );
    });
  if (auto)
    rows.unshift(
      `<li><label class="pk-mrow${isAutomatic() ? " is-on" : ""}">` +
        `<input type="radio" name="here" value="auto"${isAutomatic() ? " checked" : ""} aria-describedby="here-auto">` +
        `<span class="pk-name">${esc(t("models.auto"))}</span><span class="pk-stamp"></span><span class="pk-mrow-acts"></span>` +
        `<span class="pk-mrow-sub pk-small" id="here-auto"><span>${esc(t("models.auto_on"))}<br>${esc(automaticLine(auto))}</span></span></label></li>`,
    );
  // a file of the person's own, in use: named as the header names it, its
  // path under that; another chosen lets it go (main.rs, choose_model)
  if (st.model_file)
    rows.push(
      `<li><label class="pk-mrow is-on">` +
        `<input type="radio" name="here" value="" checked aria-describedby="here-own">` +
        `<span class="pk-name">${esc(ownLabel())}</span><span class="pk-stamp"></span><span class="pk-mrow-acts"></span>` +
        `<span class="pk-mrow-sub pk-small" id="here-own">${esc(st.model_file)}</span></label></li>`,
    );
  // what a stopped download kept, to delete
  for (const m of st.catalog) {
    if (!m.partial || m.have || (pickDl && pickDl.name === m.name)) continue;
    used += m.partial;
    const got = { got: num(mb(m.partial)), total: num(mb(m.bytes)) };
    rows.push(
      `<li><div class="pk-mrow is-part"><span class="pk-mrow-pad"></span>` +
        `<span class="pk-name">${esc(fullOf(m))}</span><span class="pk-stamp"></span>` +
        `<span class="pk-mrow-acts">${moreBtn(m.name, fullOf(m), true)}</span>` +
        `<span class="pk-mrow-sub pk-small">${esc(t("manage.paused", got))}</span></div></li>`,
    );
  }
  // the speaker models, a set, in the same folder and the same total, and
  // what a download of them that stopped kept; one under way is the
  // switch's to show
  const spk = [];
  const d = st.diarizer;
  if (d && d.have) {
    used += d.bytes;
    spk.push(
      `<li><div class="pk-mrow is-part is-plain">` +
        `<span class="pk-name">${esc(t("manage.speakers"))}</span><span class="pk-stamp">${esc(sizeOf(d.bytes))}</span>` +
        `<span class="pk-mrow-acts">${moreBtn(d.name, t("manage.speakers"))}</span></div></li>`,
    );
  }
  // some of the set here and not all, after an update of the app that
  // added a model to it: Speakers is off until the rest is downloaded,
  // which the set's row offers
  if (d && !d.have && d.need < d.bytes) {
    used += d.bytes - d.need;
    if ((!d.kept || enc?.name === d.name) && spkBusy !== "downloading")
      spk.push(
        `<li><div class="pk-mrow is-part is-plain">` +
          `<span class="pk-name">${esc(t("manage.speakers"))}</span><span class="pk-stamp">${esc(sizeOf(d.bytes))}</span>` +
          `<span class="pk-mrow-acts">${moreBtn(d.name, t("manage.speakers"))}</span>` +
          (jobLine(d.name, "manage.updating_row") ||
            rowLine(
              t("manage.speakers_more", { size: sizeOf(d.need) }),
              rowBtn('data-speakers-get="1"', "manage.update_get"),
            )) +
          `</div></li>`,
      );
  }
  if (d && d.kept && spkBusy !== "downloading") {
    used += d.kept;
    const got = { got: num(mb(d.kept)), total: num(mb(d.need)) };
    spk.push(
      `<li><div class="pk-mrow is-part is-plain">` +
        `<span class="pk-name">${esc(t("manage.speakers"))}</span><span class="pk-stamp"></span>` +
        `<span class="pk-mrow-acts">${moreBtn(d.name, t("manage.speakers"), true)}</span>` +
        `<span class="pk-mrow-sub pk-small">${esc(t("manage.paused", got))}</span></div></li>`,
    );
  }
  $("manage-body").innerHTML =
    langsHtml("manage", "setup.your_langs") +
    updatesBar() +
    `<h3 class="pk-gl" id="here-label">${esc(t("manage.here"))}</h3>` +
    (rows.length
      ? `<ul class="pk-mlist" role="radiogroup" aria-labelledby="here-label">${rows.join("")}</ul>`
      : `<p class="pk-small">${esc(t("manage.none"))}</p>`) +
    `<button class="pk-btn pk-btn-ghost pk-add" type="button" data-add="1">${ICON.plus}<span>${esc(t("manage.add"))}</span></button>` +
    (spk.length
      ? `<h3 class="pk-gl">${esc(t("manage.speakers_group"))}</h3><ul class="pk-mlist">${spk.join("")}</ul>`
      : "");
  // under the list: what they come to, and where they are, about 620 MB
  // each and the files the CLI takes with -m (in the model menu until
  // then, "not worthy of being a menu item"); not in the Store edition,
  // whose are in its package, which Explorer can't show
  const total =
    used >= 1e9
      ? t("manage.used_gb", { gb: num(used / 1e9, 1) })
      : t("manage.used_mb", { mb: num(mb(used)) });
  $("manage-foot").innerHTML =
    `<span class="pk-small">${used ? esc(total) : ""}</span>` +
    (st.reveal
      ? `<button class="pk-btn pk-btn-ghost" type="button" data-reveal="1">${esc(revealLabel())}</button>`
      : "");
  $("manage-foot").hidden = !used && !st.reveal;
}

/* Add a model (the approved review's): setup's list, ranked for the
   person's languages by the same rule, each model not here a card to
   choose, the recommended one chosen where it is not here, and How do I
   select a model? under them. The models already here are Manage
   models' list, the view before this one (Android's AddModel says why).
   Download returns to the list, where the model shows its progress and
   then becomes the chosen one (addModel); Open a model file… beside it.
   With nothing left to add, one line says so. */
function renderAdd() {
  const ranked = (st.ranked || []).filter((r) => entryOf(r.name));
  const all = ranked.filter((r) => !entryOf(r.name).have);
  const notHere = all.filter(takes);
  // chosen to begin with: one that would take a language's recordings from
  // the model in use, else the recommended one, else the first; where
  // every model for their languages is here already, a line says so,
  // Download waiting for a change of languages
  const none = !notHere.length;
  const mate = (r) => r.beside && besides().some((b) => b.name === r.name);
  // a choice lasts until the languages change, as Android's does: one
  // made for Russian stayed chosen, and Download stayed on, under a line
  // saying every model for the new languages was here
  const langs = myLangs().join(",");
  if (langs !== addLangs || !notHere.some((r) => r.name === addPick))
    addPick = (
      notHere.find(mate) ||
      notHere.find((r) => r.recommended) ||
      notHere[0] ||
      {}
    ).name;
  addLangs = langs;
  const card = (r, o) =>
    cardHtml(r, {
      ...o,
      details: true,
      open: manageOpen.has(r.name),
      pair: ranked.some((x) => x.beside),
    });
  // every model this build offers already here: one line says so
  if (!all.length) {
    $("manage-body").innerHTML =
      `<p class="pk-small pk-all-here">${esc(t("manage.add_all_here"))}</p>`;
    $("manage-foot").innerHTML =
      `<button class="pk-linkbtn" type="button" data-own="1">${esc(t("models.open_file"))}</button>`;
    $("manage-foot").hidden = false;
    return;
  }
  $("manage-body").innerHTML =
    langsHtml("add", "manage.ranked_for") +
    (none
      ? `<p class="pk-small pk-add-none">${esc(t("manage.add_have_langs", { langs: listOf(myLangs().map(langName)) }))}</p>`
      : `<div class="pk-cards" role="radiogroup" aria-label="${esc(t("manage.add_title"))}">` +
        notHere
          .map((r) => card(r, { group: "add", on: r.name === addPick }))
          .join("") +
        `</div>` +
        rankHelpHtml());
  const m = entryOf(addPick);
  const busy = !!pickDl || !!dl;
  const goWords = !m
    ? t("manage.get")
    : m.partial
      ? t("setup.download_rest", {
          size: sizeOf(ranked.find((r) => r.name === m.name).bytes - m.partial),
        })
      : t("setup.download", {
          size: sizeOf(ranked.find((r) => r.name === m.name).bytes),
        });
  const go = `<button class="pk-btn pk-btn-primary" type="button" data-add-go="1"${m && !busy ? "" : " disabled"}>${ICON.download}<span>${esc(goWords)}</span></button>`;
  const cancel = `<button class="pk-btn" type="button" data-add-cancel="1">${esc(t("ask.cancel"))}</button>`;
  // Cancel where the system's own dialogs put it: last on Windows
  $("manage-foot").innerHTML =
    `<button class="pk-linkbtn" type="button" data-own="1">${esc(t("models.open_file"))}</button>` +
    `<span class="pk-foot-btns">${isWin() ? go + cancel : cancel + go}</span>`;
  $("manage-foot").hidden = false;
}

/* Faster's or Update's download under way (download.rs keeps one at a
   time): a model's first download (dl) is the setup screen's. */
let enc = null;
/* The updates and Faster editions asked for, in order, each with the
   bytes it was offered at, and whether it is done: the one under way is
   enc's, the rest wait their turn. Before, a second Update while one ran
   failed as busy and dropped the first one's progress from the list, so
   that several updates (three after 1.0.0: nano, 2B and Ultra) were
   pressed one at a time, each after the last had finished. The job's
   bar says them as one download; it ends when the last is done, or at
   Stop. */
let job = [];
const queued = (name) => job.find((j) => j.name === name && !j.done);
const jobBar = () => job.length > 1;

/* What name's download in the job comes to, 0 where nothing is offered:
   a model's newer files or the NPU's edition, a retired model's successor
   whole, or the speaker models still to come. Each joins the one job: the
   speakers' or the successor's asked for while an update downloaded failed
   as busy, the backend's one download at a time (download.rs). */
function jobBytes(name) {
  const d = st.diarizer;
  if (d && name === d.name) return d.have ? 0 : d.need;
  const m = entryOf(name);
  if (!m) return 0;
  return m.faster || m.update || (name === st.upgrade && !m.have ? m.bytes : 0);
}
const isSpeakers = (name) => !!st.diarizer && name === st.diarizer.name;

/* name's download asked for: started where none is under way (or the one
   under way stopped, which this goes on with), else after those before it */
function getEncoder(name) {
  const bytes = jobBytes(name);
  if (!bytes) return;
  if (!enc) job = [];
  if (!job.some((j) => j.name === name)) job.push({ name, bytes, done: false });
  if (!enc || enc.step === "failed") nextEncoder();
  else renderManage();
}
/* Update all: every model's newer files, one after another */
function updateAll() {
  if (!enc) job = [];
  for (const m of st.catalog)
    if (m.update && !job.some((j) => j.name === m.name))
      job.push({ name: m.name, bytes: m.update, done: false });
  if (!enc || enc.step === "failed") nextEncoder();
  else renderManage();
}
async function nextEncoder() {
  const j = job.find((x) => !x.done);
  if (!j) {
    job = [];
    return renderManage();
  }
  enc = { name: j.name, step: "downloading", got: 0, total: j.bytes };
  renderManage();
  try {
    if (isSpeakers(j.name)) await invoke("download_diarizer");
    else await downloadModel({ name: j.name });
  } catch (e) {
    enc = null;
    job = [];
    renderManage();
    toastErr(e);
  }
}
/* the job's figure: the bytes done and in all, the one under way's rate */
function jobSizes() {
  const total = job.reduce((a, j) => a + j.bytes, 0);
  const got =
    job.reduce((a, j) => a + (j.done ? j.bytes : 0), 0) +
    (enc && queued(enc.name)
      ? Math.min(enc.got || 0, queued(enc.name).bytes)
      : 0);
  return { got, total };
}
/* the job's bytes in its total's unit: "0.4 GB of 3.3 GB", not "382 MB of
   3.3 GB" */
const inUnitOf = (b, total) =>
  total >= 1e9
    ? t("models.size_gb", { gb: num(b / 1e9, 1) })
    : t("models.size_mb", { mb: num(mb(b)) });

/* A row's line: words, and a small button where there is one */
const rowLine = (text, button) =>
  `<span class="pk-mrow-line"><span class="pk-small">${esc(text)}</span>${button || ""}</span>`;
/* A row's button: plume, the primary button's, for what the row offers or
   the step that goes on (Update, Get, Try again), where no bar over the
   list leads (barUp); Stop, and every row's under a bar, at rest in sunk.
   In sunk alone, Update was lost among the rows' gray (the S24's Manage
   models, 2026-12-16). */
const rowBtn = (attr, words, quiet) =>
  `<button class="pk-btn pk-btn-sm${quiet || barUp() ? "" : " pk-btn-primary"}" type="button" ${attr} ${btnWords(t(words))}`;

/* The line of who's download in the job, on its row: under way (in going's
   words), stopped, or waiting its turn; "" where it isn't in the job. Stop
   and Try again are the row's where the job is this one alone, else the
   bar's, which says the job as one (updatesBar). */
function jobLine(who, going) {
  const e = enc && enc.name === who ? enc : null;
  const j = queued(who);
  const bytes = j ? j.bytes : jobBytes(who);
  if (e) {
    const sizes = {
      got: num(mb(Math.min(e.got || 0, bytes))),
      total: num(mb(bytes)),
    };
    if (e.step === "failed")
      return rowLine(
        t("download.stopped_at", sizes),
        jobBar() ? "" : rowBtn(`data-encoder="${who}"`, "download.try_again"),
      );
    if (e.step === "checking") return rowLine(t("download.checking"));
    return rowLine(
      t(going, sizes),
      jobBar() ? "" : rowBtn('data-encoder-cancel="1"', "download.stop", true),
    );
  }
  if (j) return rowLine(t("manage.waiting_row", { size: sizeOf(bytes) }));
  return "";
}

/* What Manage models offers for a model here, on its own row (the
   approved PKT-69 review: the rows below the list repeated each model's
   name under a title and a button that both said Update): its newer files
   (editions::offer), the NPU's edition where the CPU's runs (Faster: on a
   Mac its Neural Engine's, on Windows on Arm the PC's NPU's; on a Mac whose
   GPU outruns its Neural Engine, the whole model for the GPU), or, for a
   retired model in use, its successor; and how the one asked for goes.
   Each only when asked for. */
function offerLine(m) {
  // a retired model in use (st.upgrade names its successor): offered on
  // its row even after Not now, and downloaded in the job as its own
  const up =
    !m.faster && !m.update && st.upgrade && st.model === m.name
      ? entryOf(st.upgrade)
      : null;
  const who = up ? up.name : m.name;
  const going = jobLine(
    who,
    m.update ? "manage.updating_row" : "manage.getting_row",
  );
  if (going) return going;
  const line = rowLine,
    btn = rowBtn;
  if (m.update)
    return line(
      t("manage.update_row", { size: sizeOf(m.update) }),
      btn(`data-encoder="${m.name}"`, "manage.update_get"),
    );
  if (m.faster)
    return line(
      t(isWin() ? "manage.faster_pc_row" : "manage.faster_row", {
        size: sizeOf(m.faster),
      }),
      btn(`data-encoder="${m.name}"`, "manage.get"),
    );
  if (
    up &&
    !up.have &&
    !up.partial &&
    !(dl && dl.name === up.name) &&
    !(pickDl && pickDl.name === up.name)
  )
    return line(
      t("manage.better_row", { label: labelOf(up), size: sizeOf(up.bytes) }),
      btn('data-upgrade="1"', "manage.get"),
    );
  return "";
}

/* Over the list: Update all with what the updates come to, where there
   are two or more; while a job of two or more goes, its one figure and
   Stop; stopped, where it stopped and Try again. */
function updatesBar() {
  if (jobBar() && enc) {
    const { got, total } = jobSizes();
    const n = job.length;
    let text, button;
    if (enc.step === "failed") {
      text = t("manage.updates_stopped", {
        got: inUnitOf(got, total),
        total: inUnitOf(total, total),
      });
      button = `<button class="pk-btn pk-btn-primary" type="button" data-encoder="${enc.name}">${esc(t("download.try_again"))}</button>`;
    } else {
      const left = enc.speed > 0 ? timeLeft((total - got) / enc.speed) : "";
      text = t(left ? "manage.updating_all_left" : "manage.updating_all", {
        n,
        got: inUnitOf(got, total),
        total: inUnitOf(total, total),
        left,
      });
      button = `<button class="pk-btn" type="button" data-encoder-cancel="1">${esc(t("download.stop"))}</button>`;
    }
    return `<div class="pk-upall" role="status"><span class="pk-ui">${esc(text)}</span>${button}</div>`;
  }
  // also while one downloads alone: gone, it took the list up 56 dp under
  // a finger going to the next row's Update (the S24)
  const ups = st.catalog.filter((m) => m.update);
  if (ups.length < 2) return "";
  const size = sizeOf(ups.reduce((a, m) => a + m.update, 0));
  return (
    `<div class="pk-upall"><span class="pk-ui">${esc(t("manage.updates_all", { n: ups.length, size }))}</span>` +
    `<button class="pk-btn pk-btn-primary" type="button" data-update-all="1">${esc(t("manage.update_all"))}</button></div>`
  );
}
/* whether updatesBar draws a bar, which then leads the rows (rowBtn) */
const barUp = () =>
  (jobBar() && !!enc) || st.catalog.filter((m) => m.update).length >= 2;

/* While a transcription runs, the Deletes of the model in use and of the
   one in use when it began wait: it transcribes with one of the two (it
   reads the settings once the file is read), and on Windows a file the
   engine has open can't be deleted. main.rs refuses the one it transcribes
   with in any case (delete_model). */
const held = (m) =>
  running &&
  (m.name === runningModel || (!st.model_file && m.name === st.model));
/* the same by a Delete's name, the speaker model's while a find or a
   transcription with speakers has it (main.rs, delete_diarizer) */
function heldOf(name) {
  if (st.diarizer && name === st.diarizer.name)
    return (
      spkBusy === "finding" ||
      (running && (!!prefs.speakers || files.some((f) => f.diarizing)))
    );
  const m = st.catalog.find((x) => x.name === name);
  return !!m && held(m);
}

/* a run starting or ending: the Delete of a row's menu open now waits, or
   no longer does */
function manageRunning() {
  const b = menuFor && $("manage").contains(menuFor) ? menuFor : null;
  const del = b && $("menu").querySelector('[data-act="delete"]');
  if (del && !b.dataset.part) del.disabled = heldOf(b.dataset.more);
}

/* A row's ⋯: Details, which opens the row's (not the speaker models',
   which About's Models has), and Delete… */
function rowMenu(anchor, keys, back = null) {
  const name = anchor.dataset.more,
    part = !!anchor.dataset.part;
  const model = !part && entryOf(name);
  const items = [
    model
      ? `<button class="pk-mi" type="button" role="menuitem" data-act="details"><span>${esc(t(manageOpen.has(name) ? "manage.details_hide" : "models.details"))}</span></button>`
      : "",
    `<button class="pk-mi" type="button" role="menuitem" data-act="delete"${!part && heldOf(name) ? " disabled" : ""}><span>${esc(t("manage.delete_more"))}</span></button>`,
  ];
  openMenu(anchor, keys, items.join(""), "down right", (m) => {
    m.onclick = (e) => {
      const b = e.target.closest(".pk-mi");
      if (!b || b.disabled) return;
      closeMenu();
      if (b.dataset.act === "details") {
        if (!manageOpen.delete(name)) manageOpen.add(name);
        renderManage();
        const more = $("manage-body").querySelector(`[data-more="${name}"]`),
          r = more?.closest(".pk-mrow")?.querySelector('input[name="here"]');
        // the list drawn again, the keys still on that row, not chosen
        if (r && !r.checked) r.dataset.rove = "1";
        return more?.focus({ preventScroll: true });
      }
      deleteKept(name, part, anchor);
    };
  });
  if (back && menuFor === anchor) menuBack = back;
}

async function deleteKept(name, part, from) {
  if (st.diarizer && name === st.diarizer.name)
    return deleteSpeakerModel(part, from);
  const m = st.catalog.find((x) => x.name === name);
  if (!m) return;
  const on = !part && !st.model_file && st.model === m.name;
  // the one model.rs (delete) puts in its place: the catalog's first other
  // one downloaded
  const other = on && st.catalog.find((x) => x.name !== m.name && x.have);
  const frees = sizeOf(part ? m.partial : m.bytes);
  const yes = part
    ? await ask(
        t("manage.ask_part_title"),
        t("manage.ask_part_text", { size: frees }),
        t("manage.delete"),
        from,
      )
    : await ask(
        t("manage.ask_title", { label: labelOf(m) }),
        t(
          other
            ? "manage.ask_text_switch"
            : on
              ? "manage.ask_text_last"
              : "manage.ask_text",
          { size: frees, other: other ? labelOf(other) : "" },
        ),
        t("manage.delete"),
        from,
      );
  if (!yes) return;
  try {
    const now = await invoke("delete_model", { name: m.name, part });
    manageOpen.delete(m.name);
    await refresh();
    // the last model gone: the setup screen, to choose one again
    if (!st.ready) return closeManage(true);
    renderManage();
    focusManage();
    const next = now && entryOf(now);
    if (next) toast(t("models.using", { label: labelOf(next) }));
  } catch (e) {
    toastErr(e);
  }
}

/* The speaker models' Delete: the names already found are the
   transcripts' own and stay; Speakers asks for the models again when it
   next needs them */
async function deleteSpeakerModel(part, from) {
  const d = st.diarizer;
  const frees = sizeOf(part ? d.kept : d.bytes - d.need);
  const yes = await ask(
    t(part ? "manage.ask_part_title" : "manage.ask_speakers_title"),
    t(part ? "manage.ask_speakers_part_text" : "manage.ask_speakers_text", {
      size: frees,
    }),
    t("manage.delete"),
    from,
  );
  if (!yes) return;
  try {
    await invoke("delete_model", { name: d.name, part });
    await refresh();
    renderManage();
    focusManage();
    const f = current();
    if (f && viewName() === "work") updateSpeakers(f, modeOf(f) === "review");
  } catch (e) {
    toastErr(e);
  }
}

/* A model here chosen, or Automatic: what new transcriptions use (main.rs,
   choose_model), a file of the person's own let go */
async function useHere(name) {
  if (name !== "auto" && !entryOf(name)) return;
  try {
    await useModel(name === "auto" ? "" : name);
    renderManage();
    $("manage-body")
      .querySelector("input:checked")
      ?.focus({ preventScroll: true });
  } catch (e) {
    toastErr(e);
  }
}

/* Manage models' list: the arrows move the keys from model to model
   without choosing, and Space or Enter makes the one they are on the
   model in use (useHere). Choosing there changes what the app uses, saved
   and said, and choosing as the arrows went made a model the one in use
   to reach its ⋯, so that deleting it then fell back to the first other
   model, not the person's. The row the keys are on (data-rove) is the
   list's Tab stop and its ⋯ the next (holdTab), until the keys leave the
   list, which they come back to on the chosen model. */
$("manage-body").addEventListener("keydown", (e) => {
  const r = e.target;
  if (r.name !== "here" || r.type !== "radio") return;
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  if (e.key === " " || e.key === "Enter") {
    e.preventDefault();
    if (!r.checked) r.click();
    return;
  }
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[
    e.key
  ];
  if (!step) return;
  e.preventDefault();
  const all = [
      ...$("manage-body").querySelectorAll(
        'input[name="here"]:not([disabled])',
      ),
    ],
    to = all[(all.indexOf(r) + step + all.length) % all.length];
  for (const x of all) delete x.dataset.rove;
  to.dataset.rove = "1";
  to.focus();
});
$("manage").addEventListener("focusin", (e) => {
  const at = $("manage-body").querySelector('input[name="here"][data-rove]');
  if (at && !at.closest(".pk-mrow").contains(e.target)) delete at.dataset.rove;
});

/* Shift+F10 or the context-menu key on a row, its radio, opens the row's
   ⋯ menu, as on a system's list, the keys going back to the radio */
$("manage-body").addEventListener("keydown", (e) => {
  if (e.key !== "ContextMenu" && !(e.key === "F10" && e.shiftKey)) return;
  const row = e.target.closest?.(".pk-mrow"),
    more = row && row.querySelector("[data-more]");
  if (!more || e.target === more) return;
  e.preventDefault();
  rowMenu(more, true, e.target);
});

$("manage-body").onchange = (e) => {
  const r = e.target;
  if (r.name === "here" && r.value) return useHere(r.value);
  if (r.name === "add") {
    addPick = r.value;
    renderManage();
    $("manage-body")
      .querySelector('input[name="add"]:checked')
      ?.focus({ preventScroll: true });
  }
};
$("manage-body").onclick = async (e) => {
  if (await langsClick(e)) return;
  const help = e.target.closest("[data-rankhelp]");
  if (help) return openRankHelp(help);
  const more = e.target.closest("[data-more]");
  if (more) {
    e.preventDefault();
    return rowMenu(more, !e.detail);
  }
  const det = e.target.closest("[data-details]");
  if (det) {
    e.preventDefault();
    const name = det.dataset.details;
    if (!manageOpen.delete(name)) manageOpen.add(name);
    renderManage();
    return $("manage-body")
      .querySelector(`[data-details="${name}"]`)
      ?.focus({ preventScroll: true });
  }
  const a = e.target.closest("a.pk-ext[href]");
  if (a) {
    e.preventDefault();
    return invoke("open_link", { url: a.href }).catch(toastErr);
  }
  if (e.target.closest("[data-add]")) {
    manageView = "add";
    addPick = null;
    langsEditing = "";
    renderManage();
    return focusManage();
  }
  if (e.target.closest("[data-pick-cancel]")) {
    e.preventDefault();
    invoke("cancel_download").catch(toastErr);
    pickDl = null;
    return renderManage();
  }
  if (e.target.closest("[data-pick-retry]") && pickDl) {
    e.preventDefault();
    return addModel(pickDl.name);
  }
  const g = e.target.closest("[data-encoder]");
  if (g) {
    e.preventDefault();
    getEncoder(g.dataset.encoder);
  }
  if (e.target.closest("[data-update-all]")) updateAll();
  if (e.target.closest("[data-encoder-cancel]")) {
    e.preventDefault();
    invoke("cancel_download").catch(toastErr);
  }
  if (e.target.closest("[data-upgrade]")) {
    e.preventDefault();
    getEncoder(st.upgrade);
    upgrade();
  }
  if (e.target.closest("[data-speakers-get]")) {
    e.preventDefault();
    getEncoder(st.diarizer.name);
    focusManage();
  }
};
$("manage-foot").onclick = async (e) => {
  if (e.target.closest("[data-reveal]")) invoke("reveal_model").catch(toastErr);
  if (e.target.closest("[data-add-go]") && addPick) addModel(addPick);
  if (e.target.closest("[data-add-cancel]")) closeManage();
  if (e.target.closest("[data-own]") && (await useOwnFile())) {
    manageView = "list";
    renderManage();
    focusManage();
  }
};
$("manage-close").onclick = () => closeManage(true);
$("manage-back").onclick = () => closeManage();

/* How do I select a model?: how the lists are ranked, each of the two
   ranks marked by its own drawing as a row shows it (a meter four of five,
   two bolts of three), so that the sheet says which is which; over setup
   or Add a model, the keyboard kept in it and given back to the link it
   came from. */
let rankHelpFrom = null;
function openRankHelp(from) {
  if (!$("rankhelp").hidden) return;
  rankHelpFrom = from;
  const mark = (html, key) =>
    `<li><span class="pk-rankhelp-mark" aria-hidden="true">${html}</span><span>${t(key)}</span></li>`;
  $("rankhelp-body").innerHTML =
    `<p>${esc(t("models.how_ranked"))}</p><ul>` +
    mark(meterHtml(4), "models.how_accuracy_html") +
    mark(boltsHtml(2, false), "models.how_speed_html") +
    `</ul><p>${esc(t("models.how_recommended"))}</p>`;
  $("rankhelp").hidden = false;
  $("rankhelp-close").focus({ preventScroll: true });
}
/* false if it was not open */
function closeRankHelp() {
  if ($("rankhelp").hidden) return false;
  $("rankhelp").hidden = true;
  if (rankHelpFrom && rankHelpFrom.isConnected)
    rankHelpFrom.focus({ preventScroll: true });
  rankHelpFrom = null;
  return true;
}
$("rankhelp-close").onclick = () => closeRankHelp();
$("rankhelp").addEventListener("click", (e) => {
  if (e.target === $("rankhelp")) closeRankHelp();
});
$("rankhelp").addEventListener("keydown", (e) => holdTab($("rankhelp"), e));

/* --------------------------------------------------------------- redo -- */

/* Transcribe again (the approved review's): the file's whole recording
   again with another model, for that run alone, the app's own model
   staying as it was; the transcript now kept as an earlier version of the
   new one, which the name's menu switches back to (nameMenu), as the
   line above the button says. The language is the transcript's words'
   (main.rs, language), and is told to a model that takes one only where
   the person chose another: a model left to hear it hears each chunk's
   own, which a recording that changes language needs (libpiquito's
   docs/COHERE.md). The models that transcribe it, as cards ranked for it
   by the rule setup's list goes by (rankedFor), but for the one that made
   the transcript; it starts on the first of them on this computer, else
   the first, and a model not here is downloaded in the dialog before it
   runs.

   From a mark, the dialog starts on its passage alone (This passage): the
   words there heard again by the model chosen and put in place of the
   transcript's, the rest as it was (main.rs, transcribe_passage); Whole
   recording runs the file again.

   The whole recording may be written the other way too, verbatim or
   clean, where a model offered for the language writes both (Transcript,
   on the language's line): it starts on the transcript's own way, and
   offers every model in either but the one that made the transcript in
   its own, so that the same model the other way is a choice, first in
   the list. A passage is heard in the transcript's way, which the rest of
   it is in (main.rs, rehear). */
let redo = null; // { f, from, mark, whole, lang, guess, clean, ranked, pick, more, dl, busy }

/* a transcript written clean, as its model was asked (format.rs, Made) */
const cleanOf = (f) => f.made?.asked?.style === "clean";

const redoLangs = () =>
  [...new Set(st.catalog.flatMap((m) => m.languages))]
    .map((c) => ({ c, n: langLabel(c) }))
    .sort((a, b) => a.n.localeCompare(b.n, LANG));

/* the models that transcribe redo's language, in the ranked order */
const redoTranscribe = () =>
  (redo.ranked || []).filter((r) => r.dots[0][1] != null && entryOf(r.name));

/* whether the dialog offers the Transcript choice: the whole recording,
   and a model for its language that writes clean */
const redoStyles = () =>
  redo.whole && redoTranscribe().some((r) => entryOf(r.name).clean);

/* the models offered: those that transcribe redo's language and write the
   way chosen, but the one that made the transcript where that is its own
   way; the same model the other way first */
function redoModels() {
  const f = redo.f;
  if (!redoStyles()) return redoTranscribe().filter((r) => r.name !== f.model);
  const same = redo.clean === cleanOf(f);
  const list = redoTranscribe().filter(
    (r) =>
      (!redo.clean || entryOf(r.name).clean) && !(same && r.name === f.model),
  );
  const own = list.findIndex((r) => r.name === f.model);
  if (own > 0) list.unshift(...list.splice(own, 1));
  return list;
}

/* the list for redo's language, asked for, and drawn when it comes */
async function redoRank() {
  const lang = redo.lang;
  const list = await rankedFor([lang]).catch(() => []);
  if (!redo || redo.lang !== lang) return false;
  redo.ranked = list;
  return true;
}

async function openRedo(f, from, mark) {
  if (!$("redo").hidden || redo) return;
  const langs = redoLangs().map((x) => x.c);
  const said = [f.language, ownLang(), "en"].find((l) => langs.includes(l));
  redo = {
    f,
    from,
    mark: mark || null,
    whole: !mark,
    lang: said,
    guess: said,
    clean: cleanOf(f),
    ranked: null,
    pick: null,
    more: false,
    dl: null,
  };
  if (!(await redoRank())) return;
  $("redo").hidden = false;
  renderRedo();
  const b = $("redo-body").querySelector("input:checked") || $("redo-close");
  b.focus({ preventScroll: true });
}

/* The Transcript switch beside the language where the line holds both,
   else a row of its own as on the phones (Again.kt): its name in the
   language's column, the switch at the chip's edge, and under the passage
   | whole recording switch, so that choosing Whole recording adds it
   below that switch, not over it (the sheet, centred, still moves by half
   of whatever height it gains or loses). On the line at 480 its name had
   been cut to "Tra" (WebView2, 2026-12-18). Fitted, not by a width: the
   names' lengths are the language's. */
function fitRedoStyle() {
  const row = $("redo-style-row");
  if (!row) return;
  const body = $("redo-body"),
    line = body.querySelector(".pk-redo-lang"),
    names = [line.querySelector(".pk-small"), row.querySelector(".pk-small")],
    had = row.contains(document.activeElement) ? document.activeElement : null;
  for (const n of names) n.style.minWidth = "";
  row.classList.remove("is-own");
  line.append(row);
  if (
    row.getBoundingClientRect().right >
    line.getBoundingClientRect().right + 0.5
  ) {
    row.classList.add("is-own");
    (body.querySelector(".pk-redo-scope") || line).after(row);
    const w = Math.max(...names.map((n) => n.getBoundingClientRect().width));
    for (const n of names) n.style.minWidth = `${Math.ceil(w)}px`;
  }
  if (had && document.activeElement !== had) had.focus({ preventScroll: true });
}
let redoWidth = 0;
new ResizeObserver(([e]) => {
  // its width alone: the row's move changes its height
  if (e.contentRect.width === redoWidth) return;
  redoWidth = e.contentRect.width;
  if (redo) fitRedoStyle();
}).observe($("redo-body"));

/* A switch's halves are one Tab stop, the half that is on, and the arrows
   move between them and choose, as in a radio group (WAI-ARIA's radio
   group pattern): the arrows had scrolled the models under Transcribe
   again's Verbatim | Clean, and Tab went half by half (WebView2,
   2026-12-18). The choosing is the half's own click. */
function half(on) {
  return on ? "" : ' tabindex="-1"';
}
document.addEventListener("keydown", (e) => {
  const b = e.target.closest?.('.pk-switch > [role="radio"]'),
    step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (!b || !step || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  e.preventDefault();
  const all = [
      ...b.parentElement.querySelectorAll(
        ':scope > [role="radio"]:not(:disabled)',
      ),
    ],
    to = all[(all.indexOf(b) + step + all.length) % all.length];
  if (to && to !== b) to.click();
});
/* Enter on a choice presses its sheet's primary button, as Enter (Return
   on a Mac) presses a system dialog's default one, where a model chosen by
   the arrows in Transcribe again, then Enter, had done nothing. A choice
   is a radio, a model card's or a switch's half, in Transcribe again, Add
   a model or setup. A real button keeps its own Enter, and in Manage
   models' list, which has no primary button, Enter chooses the model the
   keys are on (its list's keys). */
document.addEventListener("keydown", (e) => {
  if (e.key !== "Enter" || e.isComposing) return;
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const pick = e.target.closest?.(
      'input[type="radio"], .pk-switch > [role="radio"]',
    ),
    sheet = pick && pick.closest("#redo, #manage, #setup"),
    go =
      sheet &&
      sheet.querySelector(
        "#redo-foot .pk-btn-primary, #manage-foot .pk-btn-primary, #go",
      );
  if (!go || go.disabled || !go.getClientRects().length) return;
  e.preventDefault();
  go.click();
});

/* false if it was not open */
function closeRedo() {
  if ($("redo").hidden) return false;
  // a download it started goes with it, and what it had
  if (redo.dl) invoke("cancel_download").catch(() => {});
  $("redo").hidden = true;
  if (redo.from && redo.from.isConnected)
    redo.from.focus({ preventScroll: true });
  redo = null;
  return true;
}

function renderRedo() {
  const { f, lang } = redo;
  const models = redoModels();
  if (!models.some((r) => r.name === redo.pick)) {
    // the best of those here for the language, by the same rule, else the
    // best to download
    const here = models.find((r) => entryOf(r.name).have);
    redo.pick = (here || models[0] || {}).name || null;
  }
  // the pick among those shown, however many Show more would leave out
  const at = models.findIndex((r) => r.name === redo.pick);
  const shown = redo.more ? models : models.slice(0, Math.max(2, at + 1));
  const going = !!redo.dl || !!redo.busy;
  const rows = shown.map((r) =>
    cardHtml(r, {
      group: "redo-model",
      on: r.name === redo.pick,
      disabled: going,
      noTag: true,
    }),
  );
  const more = models.length - shown.length;
  // the mark's passage or the whole recording, as two halves of a switch
  const k = redo.mark;
  const range = k
    ? `<span class="pk-redo-range">${esc(clock(k.start))}–${esc(clock(k.end))}</span>`
    : "";
  const scope = k
    ? `<div class="pk-switch pk-redo-scope" role="radiogroup" aria-label="${esc(t("redo.scope"))}">` +
      `<button type="button" role="radio" aria-checked="${!redo.whole}"${half(!redo.whole)} data-scope="passage"${going ? " disabled" : ""}>` +
      esc(t("redo.passage", { range: "⁣" })).replace("⁣", range) +
      `</button><button type="button" role="radio" aria-checked="${redo.whole}"${half(redo.whole)} data-scope="whole"${going ? " disabled" : ""}>${esc(t("redo.whole"))}</button></div>`
    : "";
  // the way the whole recording is written, beside its language where the
  // line holds both (fitRedoStyle)
  const styles = redoStyles();
  const style = styles
    ? `<div class="pk-redo-style-row" id="redo-style-row"><span class="pk-small pk-redo-style-label" id="redo-style-label">${esc(t("models.transcript"))}</span>` +
      `<div class="pk-switch pk-redo-style" role="radiogroup" aria-labelledby="redo-style-label">` +
      `<button type="button" role="radio" aria-checked="${!redo.clean}"${half(!redo.clean)} data-style="verbatim"${going ? " disabled" : ""}>${esc(t("models.verbatim"))}</button>` +
      `<button type="button" role="radio" aria-checked="${redo.clean}"${half(redo.clean)} data-style="clean"${going ? " disabled" : ""}>${esc(t("models.clean"))}</button></div></div>`
    : "";
  // where the transcript there now goes: kept, as an earlier version, its
  // way said where it may be written the other
  const made = f.model ? nameOfModel(f.model) : "";
  const kept = !made
    ? t(redo.whole ? "redo.kept_any" : "redo.kept_passage_any")
    : !redo.whole
      ? t("redo.kept_passage", { model: made })
      : styles && entryOf(f.model)?.clean
        ? t(cleanOf(f) ? "redo.kept_clean" : "redo.kept_verbatim", {
            model: made,
          })
        : t("redo.kept", { model: made });
  $("redo-body").innerHTML =
    `<div class="pk-redo-lang"><span class="pk-small" id="redo-lang-label">${esc(t("redo.language"))}</span>` +
    `<button class="pk-btn pk-redo-chip" id="redo-lang" type="button" aria-haspopup="menu" aria-expanded="false" aria-describedby="redo-lang-label"${going ? " disabled" : ""}>${esc(langLabel(lang))}${ICON.down}</button>${style}</div>` +
    scope +
    `<h3 class="pk-gl" id="redo-models-label">${esc(t("redo.models"))}</h3>` +
    `<div class="pk-cards" role="radiogroup" aria-labelledby="redo-models-label">` +
    (rows.length
      ? rows.join("")
      : `<p class="pk-small">${esc(t("redo.none", { language: langName(lang) }))}</p>`) +
    (more > 0 && !going
      ? `<button class="pk-linkbtn pk-redo-more" type="button" data-more="1">${esc(t("redo.more", { n: num(more) }))}</button>`
      : "") +
    `</div><p class="pk-small pk-redo-kept">${esc(kept)}</p>`;
  fitRedoStyle();
  const r = models.find((x) => x.name === redo.pick);
  const m = r && entryOf(r.name);
  let foot;
  if (redo.busy) {
    foot = `<span class="pk-small pk-redo-state" role="status">${esc(t("redo.hearing"))}</span>`;
  } else if (going) {
    const d = redo.dl;
    const sizes = { got: num(mb(d.got)), total: num(mb(d.total)) };
    const failed = d.step === "failed";
    foot =
      `<span class="pk-small pk-redo-state" role="status">${esc(t(failed ? "download.stopped_at" : d.step === "checking" ? "download.checking" : "download.progress", sizes))}</span>` +
      `<button class="pk-btn" type="button" data-cancel="1">${esc(t("download.cancel"))}</button>` +
      (failed
        ? `<button class="pk-btn pk-btn-primary" type="button" data-go="1">${esc(t("download.try_again"))}</button>`
        : "");
  } else {
    const cancel = `<button class="pk-btn" type="button" data-close="1">${esc(t("ask.cancel"))}</button>`;
    const go = `<button class="pk-btn pk-btn-primary" type="button" data-go="1"${m ? "" : " disabled"}>${esc(t(m && !m.have ? "redo.download_go" : "redo.go"))}</button>`;
    // Cancel where the system's own dialogs put it: last on Windows
    foot = isWin() ? go + cancel : cancel + go;
  }
  $("redo-foot").innerHTML = foot;
}

$("redo-close").onclick = () => closeRedo();
/* the keyboard stays in it, as in Manage models: Tab past Cancel went on to
   the transcript's buttons behind it (the keyboard audit, 2026-12-17) */
$("redo").addEventListener("keydown", (e) => holdTab($("redo"), e));
$("redo").addEventListener("click", (e) => {
  if (e.target === $("redo")) return closeRedo();
  const b = e.target.closest("button");
  if (!b) return;
  if (b.id === "redo-lang") return redoLangMenu(b, !e.detail);
  if (b.dataset.style) {
    redo.clean = b.dataset.style === "clean";
    // the same model the other way, where it is offered: the change of
    // mind the choice is for
    if (redoModels().some((r) => r.name === redo.f.model))
      redo.pick = redo.f.model;
    redo.more = false;
    renderRedo();
    return $("redo-body")
      .querySelector(`[data-style="${b.dataset.style}"]`)
      ?.focus({ preventScroll: true });
  }
  if (b.dataset.scope) {
    redo.whole = b.dataset.scope === "whole";
    renderRedo();
    return $("redo-body")
      .querySelector(`[data-scope="${b.dataset.scope}"]`)
      ?.focus({ preventScroll: true });
  }
  if (b.dataset.more) {
    redo.more = true;
    renderRedo();
    return $("redo-body")
      .querySelector("input:checked")
      ?.focus({ preventScroll: true });
  }
  if (b.dataset.close) return closeRedo();
  if (b.dataset.cancel) {
    invoke("cancel_download").catch(toastErr);
    redo.dl = null;
    return renderRedo();
  }
  if (b.dataset.go) redoGo();
});
$("redo").addEventListener("change", (e) => {
  if (e.target.name !== "redo-model") return;
  redo.pick = e.target.value;
  renderRedo();
  $("redo-body").querySelector("input:checked")?.focus({ preventScroll: true });
});

function redoLangMenu(anchor, keys) {
  const items = redoLangs().map(
    ({ c, n }) =>
      `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="${c === redo.lang}" data-lang="${c}"><span>${esc(n)}</span>${c === redo.lang ? ICON.check : ""}</button>`,
  );
  openMenu(anchor, keys, items.join(""), "down", (m) => {
    m.onclick = async (e) => {
      const b = e.target.closest(".pk-mi");
      if (!b) return;
      const stay = menuStay;
      if (!stay) closeMenu();
      redo.lang = b.dataset.lang;
      redo.more = false;
      if (!(await redoRank())) return;
      renderRedo();
      // the sheet drawn again has a new language button, which the menu
      // left open goes with
      if (stay) remenu(anchor, () => redoLangMenu($("redo-lang"), true));
      else $("redo-lang").focus({ preventScroll: true });
    };
  });
}

/* The model here: the dialog closes and the file runs again with it.
   Not here: its download first, in the dialog (redoDownload). */
async function redoGo() {
  const m = entryOf(redo.pick);
  if (!m) return;
  if (!m.have) {
    redo.dl = {
      name: m.name,
      step: "downloading",
      got: m.partial || 0,
      total: m.bytes,
    };
    renderRedo();
    try {
      await downloadModel({ name: m.name, only: true });
    } catch (e) {
      if (redo) {
        redo.dl = null;
        renderRedo();
      }
      toastErr(e);
    }
    return;
  }
  const { f, lang, guess } = redo;
  const clean = redoStyles() && redo.clean;
  redo.dl = null;
  if (!redo.whole) return redoPassage(m, lang !== guess ? lang : null);
  // the whole recording is read from its original (main.rs, job), which
  // may have gone since: said so, and the transcript open left as it is
  if (!(await invoke("original_here", { id: f.recentId }).catch(() => true))) {
    closeRedo();
    return toast(t("redo.moved"), { err: true });
  }
  closeRedo();
  // speakers as the transcript has them, not the ready screen's switch: a
  // run again is a better version of the same transcript
  f.redo = {
    model: m.name,
    language: lang !== guess ? lang : null,
    keep: true,
    speakers: spkShown(f),
    clean,
  };
  again(f);
}

/* The passage alone, the dialog open and still while it is heard: a mark
   is a minute or two, a few seconds' work. The transcript comes back with
   the passage's new words in it and the one before kept (main.rs,
   transcribe_passage). */
async function redoPassage(m, language) {
  const { f, mark } = redo;
  redo.busy = true;
  renderRedo();
  try {
    const o = await invoke("transcribe_passage", {
      passage: {
        id: f.recentId,
        start: mark.start,
        end: mark.end,
        model: m.name,
        language,
      },
    });
    Object.assign(f, opened(o));
    if (redo && redo.f === f) {
      redo.busy = false;
      closeRedo();
    }
    mainKey = "";
    render();
    recent = unparted(await invoke("recent_list").catch(() => recent));
    if (sideMode() === "open") renderReady();
  } catch (err) {
    if (redo) {
      redo.busy = false;
      renderRedo();
    }
    toastErr(err);
  }
}

async function redoDownload(s) {
  if (s.step === "cancelled") {
    if (redo) {
      redo.dl = null;
      renderRedo();
    }
    return refresh();
  }
  if (s.step === "done") {
    await refresh();
    if (!redo) return;
    redo.dl = null;
    return redoGo();
  }
  redo.dl = s;
  renderRedo();
}

/* The versions of the transcript shown, where Transcribe again kept an
   earlier one: its model's name after the file's, whose menu shows each
   with when it was made, and switches (main.rs, use_version). */
const madeWhen = (secs) =>
  new Date(secs * 1000).toLocaleString(navigator.language, {
    day: "numeric",
    month: "short",
    hour: "numeric",
    minute: "2-digit",
  });

/* that another model heard passages of a version again, and which: "partly
   by Cohere 2B". Each passage with its times, "Cohere 2B for 3:24-4:36", made
   the line under the version's model several times as long as the model's
   name once two or three were heard again; where they are is the
   transcript's to show. */
const heardAgain = (passages) => {
  const by = [...new Set((passages || []).map((p) => nameOfModel(p.model)))];
  return by.length ? [t("versions.partly", { models: listOf(by) })] : [];
};

/* a version's model, and Clean where it was written so (recent.rs, Shown):
   two versions of one model may differ in that alone */
const madeBy = (model, clean) =>
  clean
    ? `${nameOfModel(model)}${DOT}${t("models.clean")}`
    : nameOfModel(model);

/* Beside a finished transcript's name, its menu: Transcribe again, and
   under it the versions Transcribe again kept, the one shown checked, to
   switch between (the phones' Made has them so too). Transcribe again was
   a button in the header, the widest there, between Copy and Save as, for
   something done seldom: at 480 px it put Save as past the window's edge,
   and it left the name less room. */
function nameMenu(anchor, keys) {
  const f = current();
  if (!f || !f.recentId) return;
  const again = `<button class="pk-mi" type="button" role="menuitem" data-again="1"><span>${esc(t("redo.open"))}</span></button>`;
  const kept = f.earlier && f.earlier.length ? versionItems(f) : [];
  const items = kept.length
    ? [again, `<div class="pk-menu-sep" aria-hidden="true"></div>`, ...kept]
    : [again];
  openMenu(anchor, keys, items.join(""), "down", (m) => {
    m.onclick = async (e) => {
      const b = e.target.closest(".pk-mi");
      if (!b) return;
      const stay = menuStay && !b.dataset.again;
      if (!stay) closeMenu();
      if (b.dataset.again) return openRedo(f, anchor);
      const n = Number(b.dataset.n);
      if (n < 0) return;
      try {
        const o = await invoke("use_version", { id: f.recentId, n });
        Object.assign(f, opened(o));
        mainKey = "";
        render();
        recent = unparted(await invoke("recent_list").catch(() => recent));
        if (sideMode() === "open") renderReady();
        if (stay) remenu(anchor, () => nameMenu(anchor, true));
      } catch (err) {
        toastErr(err);
      }
    };
  });
}

/* the versions of f, the one shown first and checked, then the others,
   newest first */
function versionItems(f) {
  return [
    `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="true" data-n="-1">` +
      `<span>${esc(madeBy(f.model, cleanOf(f)))}</span><small class="pk-sub">${esc([t("versions.now"), ...heardAgain(f.passages)].join(DOT))}</small>${ICON.check}</button>`,
    ...f.earlier
      .map((v, n) => ({ v, n }))
      .sort((a, b) => b.v.finished - a.v.finished)
      .map(
        ({ v, n }) =>
          `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="false" data-n="${n}">` +
          `<span>${esc(madeBy(v.model, v.style === "clean"))}</span><small class="pk-sub">${esc([madeWhen(v.finished), ...heardAgain(v.passages)].join(DOT))}</small></button>`,
      ),
  ];
}
$("made").onclick = (e) => nameMenu(e.currentTarget, !e.detail);
/* Manage models, where each is offered: on Add a model, its choice the
   recommended model, where that is the one thing offered */
$("upgrade-yes").onclick = async () => {
  await refresh().catch(toastErr);
  const all = offers();
  openManage($("upgrade-yes"), all.length === 1 && all[0].add ? "add" : "list");
};
$("upgrade-no").onclick = async () => {
  await setPref(
    "offers_seen",
    offers().map((o) => o.key),
  );
  await setPref("pending_offer", null);
  upgrade();
  $("side-choose").focus({ preventScroll: true });
};
$("manage").addEventListener("click", (e) => {
  if (e.target === $("manage")) closeManage();
});
/* the keyboard stays in it (holdTab) */
$("manage").addEventListener("keydown", (e) => holdTab($("manage"), e));

/* Tab and Shift+Tab kept in a dialog, from one of its controls in sight to
   the next: its buttons, its links and its fields, and of each group of
   choices the chosen one, or the first that can be where none is, which
   the arrow keys move from. Those out of sight are passed over: Manage
   models' back arrow, hidden in its list, took the keys and kept them, so
   that Tab past Show in Finder went nowhere and never reached Close (the
   keyboard audit, 2026-12-17). A group's stop is the radio the keys are
   on where they move without choosing (Manage models', data-rove), else
   the chosen one. Of a list whose rows each have a radio (Manage models',
   Add a model's), the buttons and links of the stop's row alone, after
   it, as WAI-ARIA's radio group makes a list one stop:
   every row's ⋯ and Details had been one, Tab going row by row; a row
   whose radio can't be chosen (On this computer) keeps its own. A box inside another (a sheet over About)
   keeps the keys first: the outer one leaves a Tab already taken. */
function holdTab(box, e) {
  if (e.key !== "Tab" || e.defaultPrevented) return;
  e.preventDefault();
  const stop = (name) =>
    box.querySelector(`input[name="${name}"][data-rove]:not([disabled])`) ||
    box.querySelector(`input[name="${name}"]:checked`) ||
    box.querySelector(`input[name="${name}"]:not([disabled])`);
  const inOtherRow = (el) => {
    const r = el
      .closest(".pk-mrow, .pk-choice")
      ?.querySelector(':scope > input[type="radio"]');
    return !!r && !r.disabled && r !== stop(r.name);
  };
  const all = [
      ...box.querySelectorAll(
        "button:not([disabled]), a[href], input:not([disabled]), [tabindex]",
      ),
    ].filter(
      (el) =>
        el.tabIndex >= 0 &&
        el.getClientRects().length &&
        (el.type === "radio" ? el === stop(el.name) : !inOtherRow(el)),
    ),
    i = all.indexOf(document.activeElement),
    n = all.length;
  if (n) all[i < 0 ? 0 : (i + (e.shiftKey ? n - 1 : 1)) % n].focus();
}

/* --------------------------------------------------------------- setup -- */

let setupKey = "";

function setupMode() {
  if (!dl) return "choose";
  return dl.step === "checking" ? "downloading" : dl.step;
}

function renderSetup() {
  const mode = setupMode();
  // the choice drawn again whenever what it shows changes: the languages,
  // their ranking, what is here, the list or its details opened
  const key =
    mode === "failed"
      ? `failed ${dl.problem && dl.problem.key} ${dl.retry}`
      : mode === "choose"
        ? [
            mode,
            setupAll,
            setupOpen,
            langsEditing,
            myLangs(),
            JSON.stringify(st.ranked),
            st.catalog.map((m) => `${m.have}${m.partial}`),
          ].join(" ")
        : mode;
  if (key === setupKey)
    return mode === "choose" ? updateChoose() : updateDownload();
  setupKey = key;
  const body = $("setup-body");
  if (mode === "choose") {
    body.innerHTML = chooseHtml();
    for (const r of body.querySelectorAll('input[name="model"]'))
      r.onchange = () => {
        setupPicked = { langs: myLangs().join(","), name: r.value };
        setupKey = "";
        renderSetup();
        $("setup-body")
          .querySelector("input:checked")
          ?.focus({ preventScroll: true });
      };
    $("go").onclick = go;
    if ($("have-file")) $("have-file").onclick = useOwnFile;
    for (const b of body.querySelectorAll("[data-show]"))
      b.onclick = () => {
        setupAll = b.dataset.show === "all";
        setupKey = "";
        renderSetup();
        $("setup-body")
          .querySelector(`[data-show="${b.dataset.show}"]`)
          ?.focus({ preventScroll: true });
      };
    return updateChoose();
  }
  body.innerHTML = mode === "failed" ? failedHtml() : downloadHtml();
  $("dl-cancel").onclick = () =>
    invoke("cancel_download").catch((e) => toastErr(e));
  if (mode === "failed") {
    $("dl-retry").onclick = () =>
      downloadModel({ name: dl.name, with: dl.with }).catch((e) => toastErr(e));
    $("dl-file").onclick = useOwnFile;
  } else {
    $("dl-pause").onclick = () =>
      (dl.step !== "paused"
        ? invoke("pause_download")
        : dl.speakers
          ? invoke("download_diarizer")
          : downloadModel({ name: dl.name, with: dl.with })
      ).catch((e) => toastErr(e));
  }
  updateDownload();
}

/* First run (the approved review's): the model the core recommends for
   the person's languages on this computer (st.ranked's first,
   editions::recommend) as one card, who made it and the languages it
   covers, its details a click away, and under it why it is the one; the
   primary button downloads it. The switch over it, Recommended or All
   models, lists every model as a card in the same order, each with its
   meter in each of their languages and its speed here, the chosen one's
   details open. Under either, How do I select a model? opens the sheet
   that says how the list is ranked (openRankHelp). The choice follows the
   recommendation when the languages change, unless the person chose in
   the list since (setupPicked). Change changes the languages in place. */
let setupAll = false;
let setupOpen = ""; // the recommended model whose details are shown, by name
let setupPicked = null; // { langs, name }: chosen in the list, for those languages

/* the list for the person's languages, or, where the core's could not be
   asked, the catalog in its order, so that setup always has a model */
function setupList(langs) {
  if (st.ranked && st.ranked.length) return st.ranked.filter(takes);
  return st.catalog.map((m, i) => ({
    name: m.name,
    recommended: i === 0,
    why: null,
    dots: langs.map((l) => [l, m.languages.includes(l) ? 0 : null]),
    only: [],
    bolts: 0,
    bytes: m.bytes,
  }));
}

/* The recommended model and those beside it for a language of their own,
   in a sentence: which transcribes what */
const pairLine = (rec, withThem) =>
  t("setup.why_pair", {
    label: labelOf(entryOf(rec.name)),
    other: listOf(withThem.map((r) => labelOf(entryOf(r.name)))),
    lang: listOf(withThem.map((r) => langName(r.beside))),
  });

/* The models setup's button downloads: the one chosen in the list, or the
   recommended one and those beside it */
function setupSet() {
  const list = setupList(myLangs());
  const names = setupAll ? [] : list.filter((r) => r.beside).map((r) => r.name);
  return [choice, ...names]
    .map((name) => ({ m: entryOf(name), r: list.find((x) => x.name === name) }))
    .filter(({ m }) => m);
}

function chooseHtml() {
  const langs = myLangs();
  const list = setupList(langs);
  const rec = list.find((r) => r.recommended) || list[0];
  const key = langs.join(",");
  const picked =
    setupAll &&
    setupPicked &&
    setupPicked.langs === key &&
    list.some((r) => r.name === setupPicked.name)
      ? setupPicked.name
      : null;
  choice = picked || rec.name;
  const withThem = list.filter((r) => r.beside);
  const cards = !setupAll
    ? `<div class="pk-cards">` +
      [rec, ...withThem]
        .map((r) =>
          cardHtml(r, {
            line:
              coversLine(entryOf(r.name), langs) +
              (withThem.length && r === rec ? lacksLine(r) : ""),
            details: true,
            open: setupOpen === r.name,
            noTag: true,
          }),
        )
        .join("") +
      `</div><p class="pk-small pk-why">${esc(withThem.length ? pairLine(rec, withThem) : whyLine(rec, false))}</p>`
    : `<fieldset class="pk-choices"><legend>${esc(t("setup.legend"))}</legend>` +
      list
        .map((r) =>
          cardHtml(r, {
            group: "model",
            on: r.name === choice,
            open: r.name === choice,
            pair: withThem.length > 0,
          }),
        )
        .join("") +
      `</fieldset>`;
  // the recommendation alone or every model, as two halves of a switch over
  // the list they choose between
  const show =
    `<div class="pk-switch" role="radiogroup" aria-label="${esc(t("setup.legend"))}">` +
    [
      ["rec", "setup.show_recommended", !setupAll],
      ["all", "setup.show_all", setupAll],
    ]
      .map(
        ([v, k, on]) =>
          `<button type="button" role="radio" aria-checked="${on}"${half(on)} data-show="${v}">${esc(t(k))}</button>`,
      )
      .join("") +
    `</div>`;
  return `${WORDMARK()}
    <div class="pk-intro"><h1 class="pk-lead" tabindex="-1">${esc(t("setup.title"))}</h1></div>
    ${langsHtml("setup", "setup.your_langs")}${show}${cards}${rankHelpHtml()}
    <div class="pk-foot-col">
      <button class="pk-btn pk-btn-primary pk-btn-lg pk-wide" id="go" type="button"></button>
      <div class="pk-spread">
        ${setupAll ? `<button class="pk-linkbtn" id="have-file" type="button">${esc(t("models.open_file"))}</button>` : ""}
        <span class="pk-small" id="go-note"></span>
      </div>
    </div>`;
}

function updateChoose() {
  const m = entryOf(choice);
  if (!m) return;
  const get = setupSet().filter(({ m }) => !m.have);
  const kept = get.reduce((n, { m }) => n + (m.partial || 0), 0);
  const bytes = get.reduce((n, { m, r }) => n + (r ? r.bytes : m.bytes), 0);
  const go = !get.length
    ? t("setup.use", { label: labelOf(m) })
    : kept
      ? t("setup.download_rest", { size: sizeOf(bytes - kept) })
      : t("setup.download", { size: sizeOf(bytes) });
  $("go").innerHTML = `${get.length ? ICON.download : ICON.check}${esc(go)}`;
  const w = waiting();
  $("go-note").textContent = w
    ? t("setup.waiting", { n: w })
    : get.length && wantSpeakers()
      ? t("setup.then_speakers", { size: sizeOf(st.diarizer.need) })
      : "";
}

/* setup's clicks that are not its buttons': the languages' (langsClick),
   the recommendation's card, which opens and closes its details, and a
   link in them */
$("setup-body").addEventListener("click", async (e) => {
  if (setupMode() !== "choose") return;
  if (await langsClick(e)) return;
  const help = e.target.closest("[data-rankhelp]");
  if (help) return openRankHelp(help);
  const a = e.target.closest("a.pk-ext[href]");
  if (a) {
    e.preventDefault();
    return invoke("open_link", { url: a.href }).catch(toastErr);
  }
  const card = e.target.closest(".pk-rec");
  if (card && !setupAll) {
    const name = card.dataset.card;
    setupOpen = setupOpen === name ? "" : name;
    setupKey = "";
    renderSetup();
    $("setup-body")
      .querySelector(`[data-details="${name}"]`)
      ?.focus({ preventScroll: true });
  }
});

async function go() {
  const m = st.catalog.find((x) => x.name === choice);
  const set = setupSet().map((x) => x.m);
  if (set.some((x) => !x.have)) {
    speakersNext = wantSpeakers();
    return startDownload(
      m,
      set.filter((x) => x !== m),
    );
  }
  try {
    // two are for Automatic
    const alone = set.length > 1 ? false : null;
    await invoke("choose_model", { name: m.name, alone });
    await refresh();
  } catch (e) {
    toastErr(e);
  }
}

/* What setup's progress shows of dl: its model and the speaker models
   after it (speakersNext) as one download, from their bytes together, the
   speakers' counted on from the model's whole (dl.after), so that the
   figure goes on where the model's ended rather than starting again under
   another title (PKT-67) */
function shownDl() {
  if (dl.after)
    return { got: dl.after.bytes + dl.got, total: dl.after.bytes + dl.total };
  if (!dl.speakers && speakersNext && wantSpeakers())
    return {
      got: dl.got + st.diarizer.kept,
      total: dl.total + st.diarizer.need,
    };
  return { got: dl.got, total: dl.total };
}

function downloadHtml() {
  const name = dl.after ? dl.after.name : dl.name;
  const others = ((dl.after || dl).with || []).map(nameOfModel);
  const title =
    dl.speakers && !dl.after
      ? t("download.title_speakers")
      : others.length
        ? t("download.title_pair", {
            label: nameOfModel(name),
            other: listOf(others),
          })
        : t("download.title", { label: nameOfModel(name) });
  return `${WORDMARK()}
    <div class="pk-intro"><h1 class="pk-lead" tabindex="-1">${esc(title)}</h1>
      <p class="pk-text">${t("download.from_html", { file: esc(listOf([dl.name, ...(dl.with || [])])), host: '<span id="dl-host"></span>' })}</p></div>
    <div class="pk-dl">
      <div class="pk-spread" id="dl-spread"><span class="pk-figure" id="dl-pct"></span><span class="pk-stamp" id="dl-nums"></span></div>
      <div class="pk-bar" id="dl-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-label="${esc(t("download.bar"))}"><i></i></div>
    </div>
    <div class="pk-foot-row">
      <button class="pk-btn pk-btn-lg" id="dl-pause" type="button"></button>
      <button class="pk-btn pk-btn-ghost pk-btn-lg" id="dl-cancel" type="button">${esc(t("download.cancel"))}</button>
      <span class="pk-small" id="dl-next"></span>
    </div>`;
}

/* What stopped it in a few words, what it has kept, and the particulars
   folded away */
function failedHtml() {
  const shown = shownDl();
  const stopped = dl.got
    ? t("download.stopped_at", { got: mb(shown.got), total: mb(shown.total) })
    : t("download.nothing_yet");
  const detail = (dl.problem && dl.problem.detail) || "";
  return `${WORDMARK()}
    <div class="pk-intro"><h1 class="pk-lead" tabindex="-1">${esc(words(dl.problem))}</h1></div>
    <div class="pk-stopped">
      <div class="pk-bar is-paused" id="dl-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-label="${esc(t("download.bar_stopped"))}"><i></i></div>
      <div class="pk-spread"><span class="pk-small pk-err">${ICON.alert}${esc(stopped)}</span>
        ${dl.retry ? `<span class="pk-small" id="dl-auto"></span>` : ""}</div>
    </div>
    ${detail ? `<details class="pk-details"><summary class="pk-ui">${ICON.down}${esc(t("download.details"))}</summary><p class="pk-stamp">${esc(detail)}</p></details>` : ""}
    <div class="pk-foot-row">
      <button class="pk-btn pk-btn-primary pk-btn-lg" id="dl-retry" type="button">${esc(t("download.try_again"))}</button>
      <button class="pk-btn pk-btn-lg" id="dl-file" type="button">${esc(t("models.open_file"))}</button>
      <button class="pk-btn pk-btn-ghost pk-btn-lg" id="dl-cancel" type="button">${esc(t("download.cancel"))}</button>
    </div>`;
}

/* The figures under the percentage from the start where at their widest
   (the total for what has come, three figures of speed and of minutes
   left, 888.8 MB/s and 999 min, beside 100%) they would not stand beside
   it: beside it, they went under it as the speed and time left came, and
   back as they went (the Android sweep, 2026-12-07). A gigabit line passes
   100 MB/s and a slow one 100 minutes (Copilot's review of PR #26); the
   stamp's figures are of one width. Measured on one line in place, and put
   back before it is drawn (app.css, .is-measuring) */
function fitDl() {
  const s = $("dl-spread");
  if (!s?.dataset.widest) return;
  const pct = $("dl-pct"),
    nums = $("dl-nums"),
    was = [pct.textContent, nums.textContent];
  s.classList.remove("is-under");
  s.classList.add("is-measuring");
  pct.textContent = "100%";
  nums.textContent = s.dataset.widest;
  const under = s.scrollWidth > s.clientWidth;
  s.classList.remove("is-measuring");
  [pct.textContent, nums.textContent] = was;
  s.classList.toggle("is-under", under);
}
addEventListener("resize", fitDl);

function updateDownload() {
  const mode = setupMode();
  const shown = shownDl();
  const p = shown.total ? shown.got / shown.total : 0;
  const bar = $("dl-bar");
  bar.firstElementChild.style.width = `${(p * 100).toFixed(1)}%`;
  bar.setAttribute("aria-valuenow", percent(p));
  bar.classList.toggle("is-paused", mode !== "downloading");
  if (mode === "failed") {
    $("dl-retry").disabled = dl.trying;
    $("dl-retry").textContent = t(
      dl.trying ? "download.trying" : "download.try_again",
    );
    if ($("dl-auto"))
      $("dl-auto").textContent = dl.trying ? "" : t("download.retrying");
    return;
  }
  $("dl-host").textContent = dl.host || "models.piquito.net";
  $("dl-pct").textContent = `${percent(p)}%`;
  const sizes = { got: mb(shown.got), total: mb(shown.total) };
  let nums = t("download.progress", sizes);
  if (dl.step === "checking") nums = t("download.checking");
  else if (dl.step === "paused") nums = t("download.progress_paused", sizes);
  else if (dl.speed > 0)
    nums = t("download.progress_speed", {
      ...sizes,
      speed: num(dl.speed / 1e6, 1),
      left: timeLeft((shown.total - shown.got) / dl.speed),
    });
  $("dl-nums").textContent = nums;
  const widest = t("download.progress_speed", {
    got: sizes.total,
    total: sizes.total,
    speed: num(888.8, 1),
    left: timeLeft(999 * 60),
  });
  if ($("dl-spread").dataset.widest !== widest) {
    $("dl-spread").dataset.widest = widest;
    fitDl();
  }
  const pause = $("dl-pause");
  pause.textContent = t(
    dl.step === "paused" ? "download.resume" : "download.pause",
  );
  pause.classList.toggle("pk-btn-primary", dl.step === "paused");
  pause.disabled = dl.step === "checking";
  const w = waiting();
  $("dl-next").textContent = w ? t("setup.waiting", { n: w }) : "";
}

/* a model just downloaded being made ready for this computer's Neural
   Engine or NPU (main.rs, ready): said, and a transcription waiting on it
   says so in place of loading */
let preparing = false,
  preparedAt = 0;
listen("preparing", (e) => {
  if (preparing !== !!e.payload) preparedAt = performance.now();
  preparing = !!e.payload;
  toast(t(preparing ? "model.preparing" : "model.prepared"), {
    going: preparing,
  });
  // each file waiting on it, its row and its view, says so, its count
  // starting again
  tickLoading();
});
/* the speed probe's answer landed, read back or measured after the models
   folder's records (probe.rs; main.rs emits "speeds"): every list ranked
   again by it, setup's, Manage models' and Add a model's for the person's
   languages and Transcribe again's for its own, and drawn, so that a list
   and its recommendation drawn before it are not left on models.json's
   figures. Never waited for: until it comes the lists keep those. */
listen("speeds", async () => {
  if (!st) return;
  st.ranked = await rankedFor(myLangs()).catch(() => st.ranked);
  if (redo && !$("redo").hidden && (await redoRank())) renderRedo();
  render();
});
/* Core ML ran the model on the processor without saying so: its run took
   over twice the least it has on this Mac (main.rs, neural), until a
   restart */
listen("slow_npu", () => toast(t("model.slow_npu"), { err: true }));
listen("download", async (e) => {
  const s = e.payload;
  // Transcribe again's, in its dialog
  if (redo && redo.dl && s.name === redo.dl.name) return redoDownload(s);
  // a model chosen for a language in Manage models, in its row
  if (pickDl && s.name === pickDl.name) return pickDownload(s);
  // Manage models' job (Faster's, Update's, the successor's, the speaker
  // models'), before the speaker models' own: done, the next the job
  // holds; Stop ends the job
  if (enc && enc.name === s.name) {
    const over = s.step === "done" || s.step === "cancelled";
    enc = over ? null : s;
    const j = queued(s.name);
    if (s.step === "done" && j) j.done = true;
    const next = s.step === "done" && job.some((x) => !x.done);
    const n = job.length;
    if (over) await refresh();
    if (over && isSpeakers(s.name)) updateReadySpk();
    if (next) return nextEncoder();
    if (over) job = [];
    if (!$("manage").hidden) renderManage();
    if (s.step === "done") {
      const m = entryOf(s.name);
      toast(
        n > 1
          ? t("manage.updated_all", { n })
          : isSpeakers(s.name)
            ? t("speakers.ready")
            : t("models.ready", { label: m ? labelOf(m) : s.name }),
      );
    }
    return;
  }
  if (st.diarizer && s.name === st.diarizer.name) return diarizerDownload(s);
  if (s.step === "done" || s.step === "cancelled") {
    // the first model in: the speaker model next, the setup still up, so
    // that the files waiting are transcribed with their speakers
    if (s.step === "done" && speakersNext && wantSpeakers()) {
      speakersNext = false;
      dl = {
        name: st.diarizer.name,
        step: "downloading",
        got: st.diarizer.kept,
        total: st.diarizer.need,
        // the model's last rate, until the speakers' own is known (a
        // second or more: download.rs), for a time left that holds
        speed: s.speed,
        host: s.host,
        problem: null,
        retry: false,
        trying: false,
        speakers: true,
        after: { name: s.name, with: s.with, bytes: s.total },
      };
      setupKey = "";
      renderSetup();
      return invoke("download_diarizer").catch(async (e) => {
        dl = null;
        setupKey = "";
        await refresh();
        toastErr(e);
      });
    }
    speakersNext = false;
    dl = null;
    setupKey = "";
    await refresh();
    if (s.step === "done")
      toast(
        (s.with || []).length
          ? t("models.ready_pair", {
              label: nameOfModel(s.name),
              other: listOf(s.with.map(nameOfModel)),
            })
          : t("models.ready", { label: nameOfModel(s.name) }),
      );
    return;
  }
  dl = s;
  if (viewName() === "setup") renderSetup();
});

/* --------------------------------------------------------------- ready -- */

/* What is still open when the window went back to the start heads its
   recent list and leads back to it: a lone file under way, as the batch
   screen shows a file, or a batch as one row. */
function renderReady() {
  // its name in a span, which app.css ends in an ellipsis where the side
  // is narrower than it
  $("ready-model").innerHTML = `<span>${esc(modelLabel())}</span>${ICON.down}`;
  for (const b of [$("choose"), $("side-choose")]) {
    b.innerHTML = `${ICON.plus}${esc(t("ready.choose"))}`;
    b.title = tip(t("ready.choose_tip"), "O");
  }
  updateReadySpk();
  $("recent").hidden = !recent.length && !files.length;
  $("ready").classList.toggle("has-recent", !$("recent").hidden);
  $("clear-recent").hidden = !recent.length;
  // beside the side, the row of what is open marked: a file's, or the
  // batch's; a file is its transcript's row once the list has it
  const v = viewName(),
    f = v === "work" ? current() : null,
    at = (yes) => (yes ? ' aria-current="true"' : "");
  // each with the × that takes it off the list, over its date under the
  // pointer; from the keyboard, Delete
  $("recent-list").innerHTML =
    (batch
      ? batchRowHtml(v === "batch")
      : files
          .filter((x) => !recent.some((r) => r.id === x.recentId))
          .map((x) => liveHtml(x, x === f))
          .join("")) +
    recent
      .map(
        (r) =>
          `<li class="pk-qi"><button class="pk-row" type="button" data-recent="${esc(r.id)}" title="${esc(r.path)}" aria-keyshortcuts="Delete"${at(f && f.recentId === r.id)}>` +
          `${ICON.file}<span class="pk-name pk-cut">${cutName(r.name)}</span><span class="pk-stamp">${lengthHms(r.duration)}</span>` +
          `<span class="pk-small pk-when">${esc(when(r.finished))}</span></button><button class="pk-x" type="button" tabindex="-1" ` +
          `data-forget="${esc(r.id)}" aria-label="${esc(t("recent.remove", { name: r.name }))}" title="${esc(t("recent.remove_tip"))}">${ICON.x}</button></li>`,
      )
      .join("");
  dateColumn();
}

/* The recent list's date column, the same in every row so that the lengths
   beside it stay in line: 72px, which "Yesterday" and "Dec 21" are in, or
   the widest date's where one is wider, as a date of another year is ("Dec
   23, 2025", "2025年11月12日", which broke onto a second line). */
function dateColumn() {
  const ul = $("recent-list"),
    text = document.createRange();
  let w = 72;
  for (const e of ul.querySelectorAll(".pk-when")) {
    text.selectNodeContents(e);
    w = Math.max(w, Math.ceil(text.getBoundingClientRect().width));
  }
  ul.style.setProperty("--when", `${w}px`);
}

const liveHtml = (f, open = false) =>
  `<li><button class="pk-row" type="button" data-live="${f.id}" title="${esc(f.path)}"${open ? ' aria-current="true"' : ""}>${rowBody(f)}</button></li>`;

/* A batch on the start screen, under way or done since: how far it has
   got, all its files counted, and their length once every one is read. A
   transcript opened from the list beside it is no part of it (a batch of two counted three, its bar with them). */
function batchRowHtml(open = false) {
  const of = files.filter((x) => !x.lone),
    n = of.length,
    done = of.filter((f) => f.step === "done").length,
    over = of.filter((f) => !live(f)).length;
  const f = of.find((x) => x.step === "transcribing");
  const length = of.every((x) => x.duration != null)
    ? lengthHms(of.reduce((t, x) => t + x.duration, 0))
    : "";
  const status = of.some(live)
    ? `<span class="pk-bar pk-mini"><i style="width:${(((over + (f ? f.done : 0)) / n) * 100).toFixed(1)}%"></i></span>` +
      `<span class="pk-status pk-num">${esc(t("batch.transcribing", { i: Math.min(n, over + 1), n }))}</span>`
    : done === n
      ? `<span class="pk-status pk-ok">${ICON.check}${esc(t("status.done"))}</span>`
      : `<span class="pk-status pk-num">${esc(t("batch.done_of", { done, n }))}</span>`;
  return (
    `<li><button class="pk-row" type="button" data-batch title="${esc(of.map((x) => x.name).join("\n"))}"${open ? ' aria-current="true"' : ""}>${ICON.folder}` +
    `<span class="pk-name">${esc(fileCount(n))}</span><span class="pk-stamp">${length}</span>${status}</button></li>`
  );
}

/* the width the recent list's scrollbar takes from it, for app.css to give
   back: Windows' does; macOS's float over the list and take none. And its
   dates measured, which a list not shown has no width of */
new ResizeObserver(() => {
  const ul = $("recent-list");
  ul.style.setProperty("--sb", `${ul.offsetWidth - ul.clientWidth}px`);
  dateColumn();
}).observe($("recent-list"));

function updateLive(f) {
  const at = batch ? "[data-batch]" : `[data-live="${f.id}"]`,
    row = $("recent-list").querySelector(at);
  if (!row) return renderReady();
  // The row stays and what is in it changes: made again whole with each
  // of a transcription's events, several a second, it was gone between a
  // click's press and its release, which then clicked nothing, and the
  // file under way could not be gone back to until it was done (Peter's
  // 9950X, 2026-12-04). What is in it takes no click of its own (app.css).
  const open = row.getAttribute("aria-current") === "true",
    made = document.createElement("template");
  made.innerHTML = batch ? batchRowHtml(open) : liveHtml(f, open);
  const next = made.content.querySelector(".pk-row");
  row.title = next.title;
  row.innerHTML = next.innerHTML;
}

async function openRecent(id) {
  const there = files.find((f) => f.recentId === id);
  if (there) {
    sel = there.id;
    home = false;
    return render();
  }
  try {
    const t = await invoke("open_recent", { id });
    // beside a batch it is no part of it: back from it is the start
    const f = Object.assign(newFile(t.path), opened(t), {
      name: t.name,
      step: "done",
      done: 1,
      duration: t.duration,
      peaks: t.peaks,
      audio: t.audio,
      recentId: t.id,
      fps: t.fps || 0,
      lone: batch,
    });
    joinRecognizedIn(f);
    files.push(f);
    sel = f.id;
    home = false;
    render();
    if (!f.audio) reloadAudio(f);
  } catch (e) {
    toastErr(e);
  }
}

/* What a transcript kept (main.rs, Opened) says of its words: the part
   that switching versions changes. */
const opened = (t) => ({
  segments: t.segments,
  names: t.names || [],
  stretches: t.stretches || [],
  marks: t.marks || [],
  hidden: !!t.hidden,
  diarizer: t.diarizer || "",
  took: t.took,
  transcribed: t.transcribed || 0,
  model: t.model,
  language: t.language || "",
  earlier: t.earlier || [],
  passages: t.passages || [],
  proposed: t.proposed || [],
  // what made it, for its JSON (format.rs, Made)
  made: t.made || null,
  undo: null,
});

/* The cache let its audio go: read it again from the original, if it is
   there. Until then, or if it cannot be, the play button says why, and
   the transcript reads as ever. */
async function reloadAudio(f) {
  f.audioWhy = t("play.reading");
  if (current() === f) setPlayIcon();
  try {
    f.audio = await invoke("reload_audio", { id: f.recentId });
    f.audioWhy = "";
  } catch (e) {
    f.audioWhy = words(e);
  }
  if (current() === f) {
    mainKey = "";
    showMain();
  }
}

/* A transcript off the recent list, and its audio from the cache; the
   file it came from stays where it is. */
/* A transcript off the recent list, by its x or Delete: off the list at
   once, and gone, with its copy of the recording, when its toast's Undo is
   (6 s), which puts it back where it was. They had gone for good with a
   key, Backspace among them, and nothing to take it back (the keyboard
   audit, 2026-12-17). The app told, it is gone too if the app quits before
   then (main.rs, forget_recent). */
const parting = new Map();
const unparted = (list) => list.filter((r) => !parting.has(r.id));
function forget(id) {
  const i = recent.findIndex((r) => r.id === id);
  if (i < 0) return;
  const gone = recent[i];
  recent = recent.filter((r) => r.id !== id);
  // its transcript, if open, closes, as Clear's do: it plays the copy that
  // goes with it. The view goes where Back would take it: from a file of a
  // batch to the next, from anything else to the start.
  const f = files.find((x) => x.recentId === id && !live(x));
  if (f) {
    const shown = current() === f;
    dropFile(f);
    if (batch && !files.length) closeFiles();
    if (shown && (!batch || f.lone)) {
      home = true;
      sel = null;
    }
    mainKey = "";
  }
  // the side, which goes with the list's last row
  render();
  // the keyboard on the row that took its place
  const rows = $("recent-list").querySelectorAll("[data-recent]");
  if (rows.length)
    rows[Math.min(Math.max(0, i), rows.length - 1)].focus({
      preventScroll: true,
    });
  else landKeys(viewName());
  invoke("forget_recent", { id, later: true }).catch(() => {});
  parting.set(
    id,
    setTimeout(async () => {
      parting.delete(id);
      try {
        await invoke("forget_recent", { id });
      } catch (e) {
        toastErr(e);
      }
    }, 6500),
  );
  toast(t("recent.deleted", { name: gone.name }), {
    undo: () => {
      if (!parting.has(id)) return;
      clearTimeout(parting.get(id));
      parting.delete(id);
      invoke("keep_recent", { id }).catch(() => {});
      recent.splice(Math.min(i, recent.length), 0, gone);
      render();
      $("recent-list")
        .querySelector(`[data-recent="${CSS.escape(id)}"]`)
        ?.focus({ preventScroll: true });
    },
  });
}

$("recent-list").addEventListener("keydown", (e) => {
  const b = e.target.closest("[data-recent]");
  if (!b || (e.key !== "Delete" && e.key !== "Backspace")) return;
  e.preventDefault();
  forget(b.dataset.recent);
});

$("recent-list").onclick = (e) => {
  const x = e.target.closest("[data-forget]");
  if (x) return forget(x.dataset.forget);
  const b = e.target.closest("[data-recent], [data-live], [data-batch]");
  if (!b || b.getAttribute("aria-current") === "true") return;
  if (sideMode() === "open") leave();
  if (b.dataset.recent) return openRecent(b.dataset.recent);
  sel = b.dataset.live ? Number(b.dataset.live) : null;
  home = false;
  render();
};
/* Clearing the list asks first, in the window, as deleting a model does: the
   system's dialog makes its first button the default, so Enter or Space
   there cleared the list (the Windows test, 2026-10-22). Here Cancel is the
   default, Esc and a click outside are Cancel too, and yes, the button that
   says what it destroys, wants its own click, or Tab and Enter. The
   keyboard goes back to from. */
let answer = null,
  askFrom = null;

function ask(title, text, yes, from, { safe = false, no = "" } = {}) {
  $("ask-title").textContent = title;
  $("ask-text").textContent = text;
  $("ask-yes").textContent = yes;
  // Cancel, unless the question's no has words of its own
  $("ask-no").textContent = no || t("ask.cancel");
  // a yes that destroys nothing, such as a download, is the default
  $("ask-yes").classList.toggle("pk-btn-del", !safe);
  $("ask-yes").classList.toggle("pk-btn-primary", safe);
  $("ask-no").classList.toggle("pk-btn-primary", !safe);
  askFrom = from;
  $("ask").hidden = false;
  $(safe ? "ask-yes" : "ask-no").focus({ preventScroll: true });
  return new Promise((r) => (answer = r));
}

/* false if it was not open */
function closeAsk(yes = false) {
  if ($("ask").hidden) return false;
  $("ask").hidden = true;
  if (askFrom && askFrom.isConnected) askFrom.focus({ preventScroll: true });
  answer(yes);
  return true;
}

$("ask-yes").onclick = () => closeAsk(true);
$("ask-no").onclick = () => closeAsk(false);
$("ask").addEventListener("click", (e) => {
  if (e.target === $("ask")) closeAsk(false);
});
/* the keyboard stays on its two buttons */
$("ask").addEventListener("keydown", (e) => {
  if (e.key !== "Tab") return;
  e.preventDefault();
  (document.activeElement === $("ask-no") ? $("ask-yes") : $("ask-no")).focus();
});
$("clear-recent").onclick = async (e) => {
  const yes = await ask(
    t("ask.clear_title"),
    t("ask.clear_text"),
    t("ask.clear"),
    e.currentTarget,
  );
  if (!yes) return;
  try {
    await invoke("clear_recent");
    recent = [];
    // those leaving the list went with it: nothing to undo or delete
    for (const timer of parting.values()) clearTimeout(timer);
    parting.clear();
    // and the transcripts open go with the list they were on: one left
    // open was a row of a list that said it was empty, saved nowhere
    // (Peter's 9950X, 2026-12-04: "it confuses the UI and sticks around
    // and stays open"). What is waiting or under way goes on.
    if (batch) {
      if (!files.some(live)) closeFiles();
    } else for (const f of files.filter((x) => !live(x))) dropFile(f);
    if (!files.length || (!batch && !current())) {
      home = true;
      sel = null;
    }
    mainKey = "";
    render();
  } catch (e) {
    toastErr(e);
  }
};
$("choose").onclick = () => chooseFiles();
$("side-choose").onclick = () => chooseFiles();
$("ready-model").onclick = (e) => modelMenu(e.currentTarget, !e.detail);

/* the side's edge: held, it follows the pointer a frame at a time, and the
   width is kept when it is let go */
$("side-edge").addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  e.preventDefault();
  const edge = e.currentTarget,
    from = e.clientX,
    was = sideWidth();
  let w = was,
    frame = 0;
  edge.setPointerCapture(e.pointerId);
  edge.classList.add("is-held");
  document.documentElement.classList.add("is-sizing");
  const move = (m) => {
    w = was + m.clientX - from;
    frame ||= requestAnimationFrame(() => {
      frame = 0;
      showSide(w);
    });
  };
  const done = () => {
    edge.removeEventListener("pointermove", move);
    edge.removeEventListener("pointerup", done);
    edge.removeEventListener("pointercancel", done);
    cancelAnimationFrame(frame);
    edge.classList.remove("is-held");
    document.documentElement.classList.remove("is-sizing");
    const px = showSide(w);
    if (px !== was) setPref("side", px);
  };
  edge.addEventListener("pointermove", move);
  edge.addEventListener("pointerup", done);
  edge.addEventListener("pointercancel", done);
});
/* a double-click: the width the longest name needs, wider or narrower,
   each name's own width against the room its row gives it */
$("side-edge").addEventListener("dblclick", () => {
  let over = -Infinity;
  for (const el of $("recent-list").querySelectorAll(".pk-name")) {
    const r = document.createRange();
    r.selectNodeContents(el);
    over = Math.max(
      over,
      Math.ceil(r.getBoundingClientRect().width) - el.clientWidth,
    );
  }
  if (over > -Infinity) setPref("side", showSide(sideWidth() + over));
});
/* from the keyboard: the arrows 16 px a press, Home and End its least and
   most */
$("side-edge").addEventListener("keydown", (e) => {
  const w = sideWidth(),
    to = {
      ArrowLeft: w - 16,
      ArrowRight: w + 16,
      Home: SIDE_MIN,
      End: sideMax(),
    }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  setPref("side", showSide(to));
});

/* --------------------------------------------------------------- files -- */

function newFile(path) {
  return {
    id: nextId++,
    path,
    name: baseName(path),
    kind: kindOf(path),
    step: "waiting",
    done: 0,
    eta: -1,
    duration: null,
    peaks: null,
    audio: null,
    audioWhy: "",
    pos: 0,
    segments: [],
    names: [],
    stretches: [],
    diarizer: "",
    made: null,
    undo: null,
    fps: 0,
    took: 0,
    transcribed: 0,
    model: "",
    recentId: null,
    problem: null,
    // its speakers whose names were proposed (voicesShown)
    proposed: [],
  };
}

async function chooseFiles() {
  if (!st) return;
  try {
    await addPaths(await invoke("pick_files"));
  } catch (e) {
    toastErr(e);
  }
}

/* Files dropped or chosen, from any screen, if they are audio or video
   and there: a name typed into the Open dialog can name nothing. With
   nothing under way they take the window, what was open closing (a
   finished transcript is on the recent list): one is shown, and several
   are a batch, its screen shown. Any that come while files are under way
   join them as a batch, and so do any added on a batch's screen or one of
   its files, done or not: added there, one alone replaced the batch, Save
   all and all (the Windows test, 2026-10-22). */
async function addPaths(paths) {
  // files dropped or picked while the window asks: Cancel, and on to them
  closeAsk();
  const media = paths.filter(isMedia);
  let here = media;
  try {
    if (media.length) here = await invoke("existing", { paths: media });
  } catch {
    // the transcription says so, of one that is not there
  }
  if (here.length) {
    const v = viewName(),
      into = batch && (v === "batch" || (v === "work" && !current().lone));
    if (!into && !files.some(live)) closeFiles();
    for (const f of files.filter((x) => x.lone)) dropFile(f);
    for (const p of here) files.push(newFile(p));
    batch = files.length > 1;
    sel = batch ? null : files[0].id;
    home = false;
    mainKey = "";
    closeAbout();
  }
  const gone = media.filter((p) => !here.includes(p)).map(baseName),
    other = paths.filter((p) => !isMedia(p)).map(baseName);
  const say = [
    gone.length && t("files.not_found", { names: gone.join(", ") }),
    other.length && t("files.not_media", { names: other.join(", ") }),
  ];
  if (gone.length || other.length)
    toast(say.filter(Boolean).join(DOT), { err: true });
  render();
  pump();
}

async function pump() {
  if (running || viewName() === "setup") return;
  const f = files.find((x) => x.step === "waiting");
  if (!f) return;
  running = true;
  runningModel = f.redo ? f.redo.model : st.model_file ? null : st.model;
  manageRunning();
  f.step = "reading";
  update(f);
  try {
    await invoke("transcribe", {
      id: f.id,
      path: f.path,
      again: f.redo || null,
    });
  } catch (e) {
    f.step = "error";
    f.problem =
      e && e.key
        ? e
        : { key: "problem.unexpected", args: {}, detail: String(e) };
    update(f);
  }
  running = false;
  runningModel = null;
  manageRunning();
  pump();
}

listen("job", (e) => {
  const j = e.payload;
  const f = files.find((x) => x.id === j.id);
  if (!f) return;
  // a voice held and the speakers heard again (main.rs, JobEvent): the
  // transcription waits, which the pace's place says, until it goes on
  if (j.step === "rechecking") {
    f.rechecking = true;
    return update(f);
  }
  f.rechecking = false;
  if (j.step === "loading" && f.step !== "loading")
    f.loadingSince = performance.now();
  f.step = j.step;
  if (j.step === "loading") tickLoading();
  // whether this run finds the speakers as it goes, as the event with the
  // outline says (main.rs, JobEvent)
  if (j.step === "reading") {
    f.diarizing = f.quiet = f.findAfter = false;
    // read again from the start (main.rs, job: AVFoundation stopped part
    // way and ffmpeg reads the file instead): what it showed is forgotten
    if (f.segments.length)
      Object.assign(f, { segments: [], done: 0, peaks: [] });
  }
  if (j.speakers && !f.quiet) f.diarizing = true;
  // turned off while it ran (spkWhileRunning): the sentences still to come
  // without the speakers they were found with
  if (f.quiet) for (const s of j.segments) s.speaker = null;
  if (j.duration) f.duration = j.duration;
  if (j.peaks.length) f.peaks = j.peaks;
  if (j.audio) f.audio = j.audio;
  if (j.fps) f.fps = j.fps;
  if (j.step === "transcribing") {
    f.done = j.done;
    f.eta = j.eta;
    f.transcribed = j.transcribed;
    paceNow(f);
  }
  f.segments.push(...j.segments);
  // done: the transcript as it ended, made again from the speakers as they
  // ended, a voice held late in the recording "other" (main.rs, JobEvent)
  if (j.step === "done" && j.whole) f.segments = j.whole;
  if (j.step === "done") f.marks = j.marks || [];
  if (j.step === "error") f.problem = j.problem;
  if (j.step === "done") {
    Object.assign(f, {
      done: 1,
      took: j.took,
      transcribed: j.transcribed,
      model: j.model,
      recentId: j.recent,
      stretches: j.stretches || [],
      // the names its speakers had in the file's transcript of before
      names: j.names || [],
      diarizer: j.diarizer || "",
      made: j.made || null,
      language: j.language || "",
      passages: [],
      earlier: j.earlier || [],
      // Transcribe again's choice is done with
      redo: null,
    });
    finished(f);
    // turned on while it ran: its speakers from its recording, once the
    // model is here (diarizerDownload finds them if it comes after)
    if (f.findAfter && st.diarizer && st.diarizer.have) {
      f.findAfter = false;
      findSpeakers(f);
    }
  }
  update(f, j.segments);
  tell(f, j.step);
  // nothing of the batch still to come: what Save all chose for the rest is done
  if (!files.some(live)) batchSave = null;
});

/* What a screen reader is told of a file transcribed alone: that it has
   started, that a quarter more is done where the last thing told was 20 s
   ago or more, and that it is done or failed, politely, never over what is
   being read (#say). A progress bar's every move is told by none of them
   unless it has the keys, and would be too much if it were: a short file
   is told its start and its end. A batch's files are its count, which
   says each one done (renderBatch, #tally). A failure on its screen is
   told by it (#fail, an alert). */
let toldAt = 0;
function say(text) {
  const el = $("say");
  // emptied first, for the same words twice to be told twice
  el.textContent = "";
  setTimeout(() => (el.textContent = text), 50);
  toldAt = performance.now();
}
function tell(f, step) {
  if (batch && !f.lone) return;
  // read from the start, as Start again does: told again
  if (step === "reading") f.told = null;
  else if (step === "transcribing" && f.told == null) {
    f.told = 0;
    say(t("say.transcribing", { name: f.name }));
  } else if (step === "transcribing") {
    const q = Math.floor(f.done * 4);
    if (q > f.told && q < 4 && performance.now() - toldAt >= 20000) {
      f.told = q;
      say(t("say.part", { pct: q * 25 }));
    }
  } else if (step === "done") say(t("say.done", { name: f.name }));
  else if (step === "error" && !(shown() === "work" && current() === f))
    say(t("say.failed", { name: f.name }));
}

async function finished(f) {
  // what Save all chose for the rest of the batch, as it was when f finished
  const plan = batch && !f.lone ? batchSave : null;
  try {
    recent = unparted(await invoke("recent_list"));
  } catch {
    // the list shows what it had
  }
  // a lone file finished while the start screen was shown is on the recent list now
  if (home && !batch) dropFile(f);
  if (viewName() === "ready" || sideMode() === "open") renderReady();
  if (plan && f.segments.length) await saveTo([f], plan.kind, plan.dir);
}

/* Show what changed in f where it shows. */
function update(f, segs = []) {
  const v = viewName();
  if (v === "setup") return renderSetup();
  if (v === "ready") return updateLive(f);
  if (sideMode(v) === "open") updateLive(f);
  if (v === "batch") return updateRow(f);
  if (v === "work" && f.id === sel) showMain(segs);
}

/* f closed, and out of the player if it is there */
function dropFile(f) {
  const i = files.indexOf(f);
  if (i < 0) return;
  files.splice(i, 1);
  if (playId === f.id) {
    pausePlayback();
    player.removeAttribute("src");
    playId = playAudio = null;
    nowPlaying(null);
  }
  if (sel === f.id)
    sel = files.length ? files[Math.min(i, files.length - 1)].id : null;
}

/* f off the batch, from its row; the keyboard, if it was on the list, on
   the row that took its place. The batch's last file closes it. */
function removeFile(f) {
  if (busy(f)) return toast(t("batch.stop_first"), { err: true });
  const i = files.indexOf(f),
    keys = !!document.activeElement.closest("#queue");
  dropFile(f);
  if (!files.length) closeFiles();
  mainKey = "";
  render();
  const rows = $("queue").querySelectorAll("[data-id]");
  if (keys && rows.length)
    rows[Math.min(i, rows.length - 1)].focus({ preventScroll: true });
}

/* Every file closed, and the batch with them: their transcripts are on the
   recent list. */
function closeFiles() {
  for (const f of files.slice()) dropFile(f);
  batch = false;
  batchSave = null;
}

/* Back one screen: from a file of a batch to the batch, from a file opened
   beside it to the start, and from the batch or a lone file to the start. */
function back() {
  const f = viewName() === "work" ? current() : null;
  if (f && batch && !f.lone) {
    closeMenu();
    sel = null;
    mainKey = "";
    render();
    // the keyboard back on the file's row
    const row = $("queue").querySelector(`[data-id="${f.id}"]`);
    if (row) row.focus();
    return;
  }
  if (f && f.lone) dropFile(f);
  goHome();
}

/* What another of the side's rows leaves, as going back to the start and
   choosing it there would: a file opened beside a batch closes, and so does
   a lone file finished, stopped or failed, a finished transcript staying on
   the recent list; one under way goes on, and a batch does too, unless it
   is left done from its own screen. */
function leave() {
  const v = viewName(),
    f = v === "work" ? current() : null;
  closeMenu();
  if (f && f.lone) dropFile(f);
  else if (!batch) for (const x of files.filter((x) => !live(x))) dropFile(x);
  else if (v === "batch" && !files.some(live)) closeFiles();
  mainKey = "";
}

/* Back to the start. A lone file finished, stopped or failed is closed, a
   finished transcript staying on the recent list; one waiting or being
   transcribed goes on, and heads the list there. A batch goes on there as
   one row while any of it is to come, and after, until it is left done. */
function goHome() {
  const v = viewName();
  if (v !== "work" && v !== "batch") return;
  closeMenu();
  if (!batch) for (const f of files.filter((x) => !live(x))) dropFile(f);
  else if (v === "batch" && !files.some(live)) closeFiles();
  home = true;
  sel = null;
  mainKey = "";
  render();
}

function again(f) {
  // the player off the audio this run replaces, which main.rs deletes once
  // the new transcript takes its place: Windows keeps a file open in the
  // player from being deleted
  if (playId === f.id) {
    pausePlayback();
    player.removeAttribute("src");
    playId = playAudio = null;
    nowPlaying(null);
  }
  Object.assign(f, {
    step: "waiting",
    done: 0,
    eta: -1,
    peaks: null,
    audio: null,
    audioWhy: "",
    pos: 0,
    segments: [],
    names: [],
    stretches: [],
    diarizer: "",
    made: null,
    undo: null,
    took: 0,
    transcribed: 0,
    recentId: null,
    problem: null,
  });
  mainKey = "";
  render();
  pump();
}

/* ---------------------------------------------------------------- work -- */

function renderWork() {
  if (!current()) sel = files[0].id;
  showMain();
}

/* A file's row on the batch screen: its name and how far it has got. The
   start screen draws the same for a lone file still under way. */
function rowBody(f) {
  let status;
  if (f.step === "waiting")
    status = `<span class="pk-status">${esc(t("status.waiting"))}</span>`;
  else if (f.step === "reading")
    status = `<span class="pk-status">${esc(t("status.reading"))}</span>`;
  else if (f.step === "loading")
    status = `<span class="pk-status pk-num">${esc(loadingText(f))}</span>`;
  else if (f.step === "transcribing") {
    status =
      `<span class="pk-bar pk-mini"><i style="width:${(f.done * 100).toFixed(1)}%"></i></span>` +
      `<span class="pk-status pk-num">${esc(t("status.transcribing", { pct: percent(f.done) }))}${f.eta > 0 ? `${DOT}${esc(timeLeft(f.eta))}` : ""}</span>`;
  } else if (f.step === "done")
    status = `<span class="pk-status pk-ok">${ICON.check}${esc(t("status.done"))}</span>`;
  else if (f.step === "stopped")
    status = `<span class="pk-status">${esc(t("status.stopped_at", { pct: percent(f.done) }))}</span>`;
  else
    status = `<span class="pk-status pk-err"${detailOf(f) ? ` title="${esc(detailOf(f))}"` : ""}>${esc(failure(f))}</span>`;
  return (
    `${f.kind === "video" ? ICON.film : ICON.music}<span class="pk-name pk-cut">${cutName(f.name)}</span>` +
    `<span class="pk-stamp">${f.duration == null ? "" : lengthHms(f.duration)}</span>${status}`
  );
}

/* why f failed, in words, and the particulars of it */
const failure = (f) => (f.problem ? words(f.problem) : t("transcribe.failed"));
const detailOf = (f) => (f.problem && f.problem.detail) || "";

/* --------------------------------------------------------------- batch -- */

/* A row of the batch, which opens its file, and the × that shows over it
   under the pointer, except while it is transcribed; from the keyboard,
   Delete. */
function rowHtml(f) {
  return (
    `<li${busy(f) ? "" : ' class="pk-qi"'}><button class="pk-row" type="button" data-id="${f.id}" aria-keyshortcuts="Delete" title="${esc(f.path)}">` +
    `${rowBody(f)}</button>` +
    (busy(f)
      ? ""
      : `<button class="pk-x" type="button" tabindex="-1" data-x="${f.id}" ` +
        `aria-label="${esc(t("batch.remove", { name: f.name }))}" title="${esc(t("batch.remove_tip"))}">${ICON.x}</button>`) +
    "</li>"
  );
}

function renderBatch() {
  const at = document.activeElement.closest("#queue [data-id]");
  $("batch-title").textContent = fileCount(files.length);
  $("queue").innerHTML = files.map(rowHtml).join("");
  const row = at && $("queue").querySelector(`[data-id="${at.dataset.id}"]`);
  if (row) row.focus({ preventScroll: true });
  batchHead();
}

/* One row anew, in place: progress comes every chunk, and a list redrawn
   under the pointer would lose clicks. */
function updateRow(f) {
  const row = $("queue").querySelector(`[data-id="${f.id}"]`);
  if (!row) return renderBatch();
  const focused = document.activeElement === row;
  row.parentNode.outerHTML = rowHtml(f);
  if (focused) $("queue").querySelector(`[data-id="${f.id}"]`).focus();
  batchHead();
}

/* How far the batch has got, and what Save all does with the rest as it
   finishes; its pace so far; Stop while any of it is to come. */
function batchHead() {
  const going = files.some(live),
    p = going && batchSave;
  const saving = !p
    ? ""
    : `${DOT}${
        p.kind === "folder"
          ? t("batch.saving_folder", { folder: baseName(p.dir) })
          : p.dir
            ? t("batch.saving_ext_folder", {
                ext: p.kind,
                folder: baseName(p.dir),
              })
            : t("batch.saving_beside", { ext: p.kind })
      }`;
  // set only when it changes: a status, told by a screen reader each time
  const tally =
    t("batch.done_of", {
      done: files.filter((f) => f.step === "done").length,
      n: files.length,
    }) + saving;
  if ($("tally").textContent !== tally) $("tally").textContent = tally;
  $("batch-pace").textContent = batchPace();
  $("batch-stop").hidden = !going;
  // the spinner while no row's progress moves, as beside a file's name
  // (updateRunning): between files, not through each one
  $("batch-spin").hidden =
    !going || files.some((f) => f.step === "transcribing" && f.done > 0);
  $("save-all").disabled = !files.some(
    (f) => live(f) || (f.step === "done" && f.segments.length),
  );
}

/* The audio the batch's files have had transcribed over the time that took,
   as the strip's pace says of one (updateRunning): the file under way so
   far and those done, so that it doesn't start again with each file. */
function batchPace() {
  let audio = 0,
    secs = 0;
  for (const f of files)
    if ((f.step === "transcribing" || f.step === "done") && f.transcribed > 0) {
      audio += f.done * f.duration;
      secs += f.transcribed;
    }
  // from STEADY seconds of work, as a file's (updateRunning)
  return secs >= STEADY ? realTime(audio, secs) : "";
}

$("queue").addEventListener("click", (e) => {
  const x = e.target.closest("[data-x]");
  if (x) return removeFile(files.find((f) => f.id === Number(x.dataset.x)));
  const row = e.target.closest("[data-id]");
  if (!row) return;
  closeMenu();
  sel = Number(row.dataset.id);
  render();
});
/* the arrow keys from row to row; Delete takes one off */
$("queue").addEventListener("keydown", (e) => {
  const row = e.target.closest("[data-id]");
  if (!row) return;
  const rows = [...$("queue").querySelectorAll("[data-id]")],
    i = rows.indexOf(row);
  if (e.key === "ArrowDown" || e.key === "ArrowUp")
    rows[
      Math.min(
        rows.length - 1,
        Math.max(0, i + (e.key === "ArrowDown" ? 1 : -1)),
      )
    ].focus();
  else if (e.key === "Delete" || e.key === "Backspace")
    removeFile(files.find((f) => f.id === Number(row.dataset.id)));
  else return;
  e.preventDefault();
});
/* The file under way stops where it is, and those waiting come off the
   list; what is done stays, to be saved. */
$("batch-stop").onclick = () => {
  for (const f of files.filter((x) => x.step === "waiting")) dropFile(f);
  const f = files.find(busy);
  if (f) invoke("stop", { id: f.id }).catch(() => {});
  if (!files.length) closeFiles();
  render();
};
$("add").onclick = () => chooseFiles();
$("back").onclick = () => back();
$("batch-back").onclick = () => goHome();

/* The selected file: waiting, running, its transcript to review, or why it failed. */
function modeOf(f) {
  if (f.step === "waiting") return "waiting";
  if (busy(f)) return "running";
  return f.step === "error" ? "error" : "review";
}

/* The spinner beside the name: from the file's start until its ring has
   progress to show, and not through the rest of the job. Its frames, drawn
   by WebKit, the window and the desktop's compositor, took three quarters
   of a core from the transcription on a Pi 5: chapter 1 at 8.0x real time
   to the command line's 13.4x (Peter's Pi, 2026-10-27, a 1066 px window). */
const spins = (f, mode) =>
  mode === "running" && !(f.step === "transcribing" && f.done > 0);

/* Where the file is and what made its transcript, for its name's tooltip:
   the window keeps both out of sight. */
const fileTip = (f) =>
  f.model
    ? `${f.path}\n${t("work.made_by", { model: f.model, time: clock(f.took) })}`
    : f.path;
const playable = (f) => !!f.audio && !f.audioWhy;

let mainKey = "";

function showMain(segs = []) {
  const f = current();
  if (!f) return;
  const mode = modeOf(f);
  const key = `${f.id} ${mode} ${f.step}`;
  if (key !== mainKey) return buildMain(f, mode, key);
  if (mode === "running") {
    updateRunning(f);
    if (segs.length) appendSegs(f, segs);
  }
}

function buildMain(f, mode, key) {
  const tr = $("transcript");
  // The same file in a new mode keeps the reader's place, except that a
  // transcript just finished starts at its top for a reader who was
  // following its end as it came.
  const [was, wasMode] = mainKey.split(" ");
  const atEnd = tr.scrollHeight - tr.scrollTop - tr.clientHeight < 48;
  const top =
    was !== String(f.id) ||
    (wasMode === "running" && mode === "review" && atEnd)
      ? 0
      : tr.scrollTop;
  mainKey = key;
  pausePlayback();
  $("title").innerHTML = cutName(f.name);
  $("title").title = fileTip(f);
  $("find").value = "";
  query = "";
  who = 0;
  hits = [];
  hitTimes = [];
  findCount();
  $("stop").disabled = false;
  updateHead(f, mode);
  const review = mode === "review";
  $("strip-wrap").hidden = mode === "error";
  $("transport").hidden = $("time").hidden = $("vol-box").hidden = !review;
  $("prog").hidden = $("pace").hidden = review;
  if (review) showRecognizing(f);
  $("dur").textContent = f.duration == null ? "" : lengthOf(f);
  const wave = $("wave");
  if (review) {
    wave.removeAttribute("role");
    $("wavebtn").setAttribute("aria-label", t("wave.jump"));
  } else {
    wave.setAttribute("role", "progressbar");
    wave.setAttribute("aria-label", t("wave.progress"));
    wave.setAttribute("aria-valuemin", "0");
    wave.setAttribute("aria-valuemax", "100");
    $("wavebtn").removeAttribute("aria-label");
  }
  $("wavebtn").disabled = !review || !playable(f);
  updateSpeakers(f, review);
  // a transcript whose audio is gone: its waveform dims with the play button
  wave.classList.toggle("is-off", review && !playable(f));
  renderTranscript(f, mode);
  tr.scrollTop = top;
  drawMainWave();
  if (review) {
    loadAudio(f);
    showTime(f.pos);
    if (f.finding) showFinding(f);
  } else if (mode === "running") updateRunning(f);
}

/* A file's name for a line it may not fill: its start and its end, the
   extension and the four characters before it, which stay when the start
   gives way (app.css, .pk-cut), as the phones' apps cut a name in the middle */
function cutName(name) {
  const dot = name.lastIndexOf("."),
    ext = dot > 0 && name.length - dot <= 6 ? name.length - dot : 0,
    at = Math.max(0, name.length - ext - 4);
  // read whole: the two halves were read as two words, "Kitchen conversa
  // tion.wav" (the keyboard audit, 2026-12-17)
  return at < 4
    ? `<span>${esc(name)}</span>`
    : `<span aria-hidden="true">${esc(name.slice(0, at))}</span><span aria-hidden="true">${esc(name.slice(at))}</span><span class="pk-sr">${esc(name)}</span>`;
}

/* Find, with Only matches, in the header beside the name, or on the line
   under the strip after the speakers' names, where the header hasn't the
   room for it beside its buttons and 160 of the name: the floor the
   phones' apps keep their name's (the out-of-space rules, 2026-10-31).
   Its room is what it needs with a search in it, so that it stays where
   it is as one starts: the field's 304 px with its count and arrows
   (app.css, .pk-find.has-query), and Only matches beside it. And the name
   itself on a line of its own under the row, on the strip's edge, where
   even without Find it would keep under 160 beside the buttons, as the
   phones' apps put it: at 480 px on a Mac, beside Start again, Copy and
   Save as, the name kept 69 px, "c…-one.flac" (the layout audit,
   2026-11-01). Measured by the buttons alone, Speakers among
   them, which stay where they are, so that where Find and the name are
   doesn't change where they go. */
const NAME_FLOOR = 160;
function placeFind() {
  const head = $("head"),
    box = $("find-row"),
    line = $("spk-line"),
    nameLine = $("head-name"),
    cs = getComputedStyle(head),
    shown = ["back", "made", "spk", "copy", "save-as", "stop"]
      .map($)
      .filter((b) => b.offsetWidth > 0),
    gap = parseFloat(cs.columnGap) || 10,
    // Windows' caption buttons, at the row's end (app.css, --caption)
    caption =
      parseFloat(
        getComputedStyle(document.documentElement).getPropertyValue(
          "--caption",
        ),
      ) || 0,
    // the buttons with the name under them, and its menu with it: a gap
    // between each two, one more at the space that pushes them apart, and
    // Back's arrow on the edge. Counted with them, the menu, on every
    // finished transcript, put the buttons under Windows' at 480 px.
    beside = shown.filter((b) => b.id !== "made"),
    alone =
      beside.reduce((n, b) => n + b.offsetWidth, 0) +
      gap * beside.length +
      (parseFloat(getComputedStyle($("back")).marginLeft) || 0);
  // the row under the caption buttons where its buttons alone do not fit
  // beside them (app.css, data-head-under)
  document.documentElement.toggleAttribute(
    "data-head-under",
    caption > 0 &&
      alone > head.clientWidth - parseFloat(cs.paddingLeft) - caption,
  );
  const room =
      head.clientWidth -
      parseFloat(cs.paddingLeft) -
      parseFloat(cs.paddingRight),
    // the buttons, and a gap each between them, the name and the space that pushes them apart
    buttons =
      shown.reduce((n, b) => n + b.offsetWidth, 0) + gap * (shown.length + 1),
    // the header's gap, and Only matches: 110 px in English
    find = 304 + 10 + 110,
    under = buttons + gap + find + NAME_FLOOR > room,
    stacked = buttons + NAME_FLOOR > room;
  if (under && box.parentElement !== line) line.append(box);
  else if (!under && box.parentElement === line)
    head.insertBefore(box, $("spk"));
  if (stacked && $("title").parentElement !== nameLine)
    nameLine.append($("title"), $("made"), $("spin"));
  else if (!stacked && $("title").parentElement === nameLine) {
    for (const id of ["title", "made", "spin"])
      head.insertBefore($(id), head.querySelector(".pk-grow"));
  }
  nameLine.hidden = !stacked;
  // beside Find the name keeps what the field's 304 px leave it, and the
  // field gives way: with a speaker found the field asks for 400 px, and
  // the name, which shrinks first, was "yT… kbzI.mp3" at 1312 px (the
  // harness's lay-8-1312-find)
  const title = $("title");
  title.style.minWidth = "";
  if (!stacked && !under)
    title.style.minWidth =
      Math.min(room - buttons - gap - find, title.scrollWidth) + "px";
}
new ResizeObserver(placeFind).observe($("head"));

/* The strip, the speakers' line, the note and the message under it over
   the transcript's top in a short window, going up with its rows (app.css,
   .pk-lift): in review, with rows, where in the column they would leave
   the rows less room than they take, or less than ROWS_FLOOR, the floor
   the phones keep the rows as they make room for the keyboard (Screens.kt,
   makeRoom). At 480x480 with speakers the rows had 164 px under their 196,
   two rows; going up as far as Find, they give the rows 306. Measured in
   the column each time, the transcript's first row where it was there: its
   top under them, by a margin under them, and their room as padding over
   the row. While they are over it, the rows' place in sight starts under
   them: the playing row followed and a match gone to (scrollIntoView,
   scroll-padding), a row in sight (inSight). The phones keep the strip in
   sight as it plays; here, in a window this short, the rows following it
   take it up with them, and Space, or a scroll back, still reaches it. */
const ROWS_FLOOR = 160;
// while they are over the transcript: how far they go up, how tall they
// are, how far they are up and how much of the rows' box they cover, and
// how far up they may be while a control in them has the focus (focusin)
let lifted = null; // { most, h, up, cover, cap }
function fitLift() {
  const el = $("lift"),
    main = el.parentElement,
    tr = $("transcript"),
    y = tr.scrollTop;
  main.classList.remove("is-short");
  el.style.marginBottom = tr.style.paddingTop = tr.style.scrollPaddingTop = "";
  el.style.removeProperty("--lifted");
  // a control's hold on them kept across a fit (focusin)
  const lifted0 = lifted;
  lifted = null;
  // the rows' room read only in review: while a file is transcribed its
  // rows are drawn again and again, and a read lays them out each time
  const rows =
    !$("work").hidden &&
    mainKey.split(" ")[1] === "review" &&
    tr.querySelector(".pk-seg")
      ? tr.clientHeight
      : 0;
  if (rows > 0) {
    const row = tr.getBoundingClientRect().top;
    main.classList.add("is-short");
    const top = el.getBoundingClientRect().top,
      room = row - top;
    if (rows >= Math.max(ROWS_FLOOR, room)) main.classList.remove("is-short");
    else {
      const find = $("find-row"),
        h = el.offsetHeight;
      el.style.marginBottom = `${top - tr.getBoundingClientRect().top}px`;
      tr.style.paddingTop = `${room}px`;
      lifted = {
        h,
        // as far as 8 px over Find, on the speakers' line; else all the way
        most:
          find.parentElement === $("spk-line") && find.offsetHeight
            ? Math.max(0, find.getBoundingClientRect().top - top - 8)
            : h,
        up: 0,
        cover: h,
        cap: lifted0 && lifted0.cap != null ? lifted0.cap : null,
      };
    }
  }
  // A place in the rows is the same scrollTop in the column and under them
  // (the transcript and its padding grow alike), so it is put back: WebKit,
  // between the two, kept the rows' place one way and not the other, 266 px
  // lost at each of the strip's frames as a found speaker's line grew under
  // the waveform, until Find's match was out of sight (the desktop sweep).
  if (tr.scrollTop !== y) tr.scrollTop = y;
  liftTo(tr.scrollTop);
}
function liftTo(y) {
  if (!lifted) return;
  const up = Math.min(Math.max(y, 0), lifted.most, lifted.cap ?? Infinity);
  lifted.up = up;
  lifted.cover = lifted.h - up;
  $("lift").style.setProperty("--lifted", `${up}px`);
  $("transcript").style.scrollPaddingTop = `${lifted.cover}px`;
  // a menu of theirs, speed's or a time's, goes with its button, and closes
  // where the button has gone up out of sight, as a menu does where what
  // holds its button scrolls (the document's scroll, which the transcript's
  // scroll, not holding the button, passes by; Copilot's review of PR #27)
  if (menuFor && $("lift").contains(menuFor)) {
    if (
      menuFor.getBoundingClientRect().bottom <=
      $("transcript").getBoundingClientRect().top
    )
      closeMenu();
    else placeMenu();
  }
}
$("transcript").addEventListener("scroll", (e) => liftTo(e.target.scrollTop), {
  passive: true,
});
// a wheel or a trackpad over them scrolls the rows they are over
$("lift").addEventListener(
  "wheel",
  (e) => {
    if (!lifted || !e.deltaY) return;
    e.preventDefault();
    const line = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 400 : 1;
    $("transcript").scrollBy({ top: e.deltaY * line });
    onlyMoved();
  },
  { passive: false },
);
// A control in them reached by Tab where they have gone up out of sight,
// play's or the speakers', brings them down over the rows as far as it, 8
// px under their top; the rows stay where the reader had them. A control
// clicked was in sight.
$("lift").addEventListener("focusin", (e) => {
  if (!lifted) return;
  const hid =
    $("transcript").getBoundingClientRect().top -
    e.target.getBoundingClientRect().top;
  if (hid <= 0) return;
  lifted.cap = Math.max(0, lifted.up - hid - 8);
  liftTo($("transcript").scrollTop);
});
// until the focus is somewhere else than in them or in a menu of theirs
// opened from the keys: on its way into the menu, outside them, it took
// them up again under it (Copilot's review of PR #27)
document.addEventListener("focusin", (e) => {
  if (
    !lifted ||
    lifted.cap == null ||
    $("lift").contains(e.target) ||
    ($("menu").contains(e.target) && $("lift").contains(menuFor))
  )
    return;
  lifted.cap = null;
  liftTo($("transcript").scrollTop);
});
{
  const watch = new ResizeObserver(() => fitLift());
  for (const id of [
    "head",
    "head-name",
    "strip-wrap",
    "spk-line",
    "recognized",
  ])
    watch.observe($(id));
  watch.observe($("lift").parentElement);
}

function updateHead(f, mode) {
  const review = mode === "review",
    has = f.segments.length > 0;
  $("find-box").hidden = !review || !has;
  // one action at a time: at work only Stop, copying once it is finished
  $("copy").hidden = !review;
  // its icon, which everyone reads, and its words for tooltip and reader
  $("copy").innerHTML = ICON.copy;
  $("copy").title = t("copy.text");
  $("copy").setAttribute("aria-label", $("copy").title);
  $("copy").disabled = !has;
  $("spin").hidden = !spins(f, mode);
  // saving is what a finished transcript is for
  $("save-as").classList.add("pk-btn-primary");
  $("save-as").hidden = !review;
  $("save-as").innerHTML = `${esc(t("save.as"))}${ICON.down}`;
  $("save-as").disabled = !has;
  // beside "Stopped at 42%" (renderTranscript); a failure has its own,
  // under what to do about it (failHtml)
  $("again").hidden = f.step !== "stopped";
  $("stop").hidden = mode !== "running";
  // the name's menu, Transcribe again and the versions it kept, for a
  // transcript on the recent list, whose recording the app has (main.rs,
  // Again): it reads the transcript's language, the likeliest cause of a
  // bad transcript and the first choice Transcribe again offers, or the
  // model where it is not known (the phones' Made)
  const made = $("made");
  made.hidden = !(review && f.step === "done" && f.recentId);
  if (!made.hidden) {
    const one = entryOf(f.model)?.languages;
    const lang = f.language || (one && one.length === 1 ? one[0] : "");
    const words = lang ? langLabel(lang) : nameOfModel(f.model);
    made.innerHTML = `${esc(words)}${ICON.down}`;
    made.setAttribute(
      "aria-label",
      t(lang ? "work.language_label" : "work.model_label", { name: words }),
    );
    made.title =
      f.earlier && f.earlier.length
        ? `${t("redo.open")}${DOT}${t("versions.tip")}`
        : t("redo.open");
  }
  placeFind();
}

function updateRunning(f) {
  const going = f.step === "transcribing";
  $("pct").textContent = `${percent(going ? f.done : 0)}%`;
  $("prog").style.setProperty("--done", `${(going ? f.done : 0) * 100}%`);
  $("spin").hidden = !spins(f, "running");
  // under the waveform the step, and once the first audio is done, the pace so far
  $("pace").textContent =
    f.step === "reading"
      ? t("status.reading")
      : f.step === "loading"
        ? loadingText(f)
        : going && f.rechecking
          ? t("status.rechecking")
          : going && f.done > 0 && f.pace > 0 && f.transcribed >= STEADY
            ? realTime(f.pace, 1)
            : "";
  $("prog").title = going && f.eta > 0 ? timeLeft(f.eta) : "";
  $("dur").textContent = f.duration == null ? "" : lengthOf(f);
  const wave = $("wave");
  if (wave._peaks !== f.peaks) drawMainWave();
  else {
    setHead(wave, going ? f.done : 0);
    drawBar(f);
  }
  wave.setAttribute("aria-valuenow", percent(going ? f.done : 0));
}

/* ---------------------------------------------------------- transcript -- */

/* A segment; its time plays from there once the transcript is finished. */
function segHtml(s, i, filling, turn = -1, dot = false, spk = false) {
  // a turn's name opens its text (app.css, .pk-speaker), and with speakers
  // each sentence's mark ends its times (dotBtn)
  const f = turn >= 0 || dot || spk ? current() : null;
  const start = tc(s.start);
  // the turn's line beside the text, in its speaker's colour: where the
  // turn starts and ends it stops short of the row's edge (app.css,
  // .pk-seg[data-spk]); with one voice no line, but the sentence's button
  // in its colour (data-dot)
  let line = "";
  if ((spk || dot) && s.speaker != null) {
    line = ` style="--spk:var(--speaker-${slotOf(s.speaker)})"`;
    if (spk) {
      const next = f.segments[i + 1];
      line +=
        ` data-spk="${s.speaker}"` +
        (turn >= 0 || i === 0 ? " data-first" : "") +
        (!next || next.speaker !== s.speaker ? " data-last" : "");
    } else line += " data-dot";
  }
  return (
    `<div class="pk-seg${turn >= 0 && i > 0 ? " pk-turn" : ""}" data-i="${i}" data-t="${s.start}"${line}><div class="pk-seg-times"><button class="pk-seg-t" type="button" tabindex="-1" ` +
    `aria-label="${esc(t("seg.play_from", { time: start }))}" aria-describedby="seg-${i}"${filling ? "" : ` title="${esc(t("seg.play_here"))}"`}>${start}</button>` +
    (dot ? dotBtn(f, i) : "") +
    `</div><p id="seg-${i}">${turn >= 0 ? nameBtn(f, turn) : ""}${bodyHtml(s, i)}</p></div>`
  );
}

/* Row i's text: each timed word in a span of its own, for the playhead,
   and with a search its matches marked, in the words' spans and between
   them. A search's marks once took the spans' place, and no word lit while
   one was open. A match across words is a mark in each
   piece: the first carries its place in the text (data-at), every piece its
   number (data-hit), so that the current one lights whole. */
/* Row s's matches of the search, each [start, end) in its text and at a
   word's start (startsWord). Each row's lowercase is kept: a search runs
   on every key typed, over every row. */
const lowered = new WeakMap();
function matchesIn(s) {
  // with a speaker found, words are sought in their sentences alone
  if (!query || (who && s.speaker !== who)) return [];
  let l = lowered.get(s);
  if (!l) {
    const low = s.text.toLowerCase();
    // a lowercase that changes the length would put the marks in the wrong
    // places: such a row is searched as written
    l =
      low.length === s.text.length
        ? { low, as: false }
        : { low: s.text, as: true };
    lowered.set(s, l);
  }
  const q = l.as ? query : query.toLowerCase(),
    found = [];
  for (let from = 0, j; (j = l.low.indexOf(q, from)) >= 0; )
    if (startsWord(l.low, j, q)) {
      found.push([j, j + q.length]);
      from = j + q.length;
    } else from = j + 1;
  return found;
}

/* Whether a match of q at j in text starts a word, as every search's match
   must: "cat" finds "Cat" and "cats", not "concatenate" or "scat" (Android's and iOS's Find the same). At the text's start or
   after a character that is no letter, digit or mark, an apostrophe too
   ("neill" finds "O'Neill", "homme" "l'homme"); a search that itself begins
   with no letter or digit ("'s", "-19") matches anywhere. */
const wordChar = /[\p{L}\p{N}\p{M}]/u;
function startsWord(text, j, q) {
  return j === 0 || !wordChar.test(q[0]) || !wordChar.test(text[j - 1]);
}

function bodyHtml(s, i) {
  const text = s.text,
    words = [],
    found = [];
  let at = 0;
  (s.words || []).forEach((w, k) => {
    const j = text.indexOf(w.text, at);
    if (j < 0) return;
    words.push([j, j + w.text.length, k]);
    at = j + w.text.length;
  });
  found.push(...matchesIn(s));
  // the text cut wherever a word or a match starts or ends
  const cuts = [
    ...new Set([
      0,
      text.length,
      ...words.flatMap((w) => [w[0], w[1]]),
      ...found.flat(),
    ]),
  ].sort((a, b) => a - b);
  let out = "",
    wi = 0,
    hi = 0,
    open = -1;
  for (let c = 0; c + 1 < cuts.length; c++) {
    const a = cuts[c],
      b = cuts[c + 1];
    while (wi < words.length && words[wi][1] <= a) wi++;
    while (hi < found.length && found[hi][1] <= a) hi++;
    const word = wi < words.length && words[wi][0] <= a ? words[wi][2] : -1;
    if (word !== open) {
      out +=
        (open >= 0 ? "</span>" : "") +
        (word >= 0 ? `<span data-w="${word}">` : "");
      open = word;
    }
    const piece = esc(text.slice(a, b));
    out +=
      hi < found.length && found[hi][0] <= a
        ? `<mark class="pk-hit" data-hit="${i}.${hi}"${found[hi][0] === a ? ` data-at="${a}"` : ""}${found[hi][1] === b ? " data-end" : ""}>${piece}</mark>`
        : piece;
  }
  return out + (open >= 0 ? "</span>" : "");
}

function renderTranscript(f, mode) {
  const tr = $("transcript");
  tr.classList.toggle("is-live", mode === "running");
  // every row drawn: a search kept shows only its matches again (runFind)
  tr.classList.remove("is-only");
  tr._spk = turnsShown(f);
  // the times' column as wide as the file's times (app.css, .pk-seg)
  tr.style.setProperty("--time-chars", timeChars(f));
  tr.innerHTML =
    rowsHtml(f, f.segments, 0, mode === "running") +
    (mode === "review" ? statsHtml(f) : "");
  curSeg = curWord = null;
  watchRows(mode === "review" ? f.segments : []);
  if (mode === "running") markLive();
  let msg = "";
  if (mode === "waiting") msg = t("status.waiting");
  else if (mode === "review" && !f.segments.length)
    msg = t(
      f.step === "stopped" ? "status.no_speech_stopped" : "status.no_speech",
    );
  // stopped partway, the transcript says so over itself: Start again's
  // tooltip was all that told it from a whole one
  else if (mode === "review" && f.step === "stopped")
    msg = t("status.stopped_at", { pct: percent(f.done) });
  $("msg").textContent = msg;
  $("msg").hidden = !msg;
  // drawn once, so that Details stays open and is not read out again while
  // the screen is drawn over
  const fail = mode === "error" ? failHtml(f) : "";
  if ($("fail")._html !== fail) $("fail").innerHTML = $("fail")._html = fail;
  $("fail").hidden = !fail;
  fitLift();
}

/* Where the guide says what opens a file the OS can't */
const OPENING = "https://piquito.net/guide/files#when-a-file-wont-open";

/* What to do about a file that could not be read, under the words for what
   happened: why, in a sentence; the command that installs ffmpeg and where
   Piquito looked for it, where ffmpeg would open the file and the app could
   run it; or a link to the guide. Nothing for what the headline covers. */
function remedyFor(p) {
  const key = p && p.key;
  const install = {
    say: t(isMac() ? "fail.paste_mac" : "fail.paste_windows"),
    command: isMac() ? "brew install ffmpeg" : "winget install Gyan.FFmpeg",
    looked: isMac() ? t("fail.looked_mac_html") : esc(t("fail.looked_windows")),
  };
  switch (key) {
    case "decode.install_ffmpeg":
      return {
        why: esc(
          t(isMac() ? "fail.install_mac" : "fail.install_windows", p.args),
        ),
        ...install,
      };
    case "decode.cant_open":
      return sandboxed()
        ? { why: esc(t("fail.damaged_mac_store")), formats: true }
        : { why: esc(t("fail.damaged")), ...install };
    case "decode.needs_media_foundation":
      return { why: esc(t("fail.media_foundation")), ...install };
    case "decode.unsupported_mac":
      return { why: esc(t("fail.unsupported_mac")), formats: true };
    case "decode.ffmpeg_failed":
      return { why: esc(t("fail.ffmpeg_failed")) };
    case "decode.cant_start_ffmpeg":
      return { why: t("fail.cant_start_html", { path: esc(p.args.path) }) };
    case "decode.not_media":
      return { why: esc(t("fail.not_media")) };
  }
  return {};
}

/* Whether the same file could go better: not one gone from its place (added
   again from where it is now, it is a new row), one that is not media, or
   one only a copy in another format would open */
const canRetry = (f) =>
  !["decode.not_found", "decode.not_media"].includes(
    f.problem && f.problem.key,
  ) && !remedyFor(f.problem).formats;

/* A file's failure, as a download's is told: what happened as the screen's
   heading, then what to do, and the particulars folded away, but where the
   OS can't open the file, since its "Cannot Open" adds nothing */
function failHtml(f) {
  const r = remedyFor(f.problem);
  const link = (key) =>
    `<a class="pk-linkbtn" href="${OPENING}">${esc(t(key))}</a>`;
  const detail = r.command || r.formats ? "" : detailOf(f);
  return (
    `<div class="pk-intro"><h2 class="pk-lead">${ICON.alert}<span>${esc(failure(f))}</span></h2>` +
    (r.why ? `<p class="pk-text">${r.why}</p>` : "") +
    (r.formats ? link("fail.formats") : "") +
    `</div>` +
    (r.command
      ? `<div class="pk-fail-do"><p class="pk-text">${esc(r.say)}</p>` +
        `<div class="pk-cmd"><code id="fail-cmd">${esc(r.command)}</code>` +
        `<button class="pk-btn pk-btn-ground" type="button" data-act="copy">${ICON.copy}${esc(t("fail.copy"))}</button></div>` +
        `${link("fail.other_ways")}</div><p class="pk-small">${r.looked}</p>`
      : "") +
    (detail
      ? `<details class="pk-details"><summary class="pk-ui">${ICON.down}${esc(t("work.details"))}</summary><p class="pk-stamp">${esc(detail)}</p></details>`
      : "") +
    (canRetry(f)
      ? `<button class="pk-btn pk-btn-primary pk-btn-lg" type="button" data-act="again">${esc(t("download.try_again"))}</button>`
      : "")
  );
}
$("fail").addEventListener("auxclick", (e) => {
  if (e.target.closest("a[href]")) e.preventDefault();
});
$("fail").onclick = async (e) => {
  const a = e.target.closest("a[href]");
  if (a) {
    e.preventDefault();
    return invoke("open_link", { url: a.href }).catch(toastErr);
  }
  const b = e.target.closest("[data-act]");
  if (!b) return;
  if (b.dataset.act === "again") return current() && again(current());
  try {
    await navigator.clipboard.writeText($("fail-cmd").textContent);
    toast(t("copy.done"));
  } catch (err) {
    toast(t("copy.failed"), { err: true, detail: String(err) });
  }
};

/* What a transcript cost, after its last row and quiet: the model, the
   transcription's time and its pace (the model here because the pace means
   little without it, nano and 2B being some 3x apart), and Clean where it
   was written so. A transcript from before that was kept says what it
   took in all. */
function statsHtml(f) {
  if (!f.took || !f.segments.length) return "";
  const secs = (x) =>
    x < 60 ? t("time.seconds", { s: num(x, x < 10 ? 2 : 1) }) : clock(x);
  const line =
    f.transcribed > 0
      ? t("stats.transcribed", {
          model: nameOfModel(f.model),
          time: secs(f.transcribed),
          pace: realTime(f.duration, f.transcribed),
        })
      : t("stats.took", { time: secs(f.took) });
  const clean = cleanOf(f) ? `${DOT}${t("models.clean")}` : "";
  return `<p class="pk-stats">${esc(line + clean)}</p>`;
}

/* While transcribing, the newest segment is current and its last word is
   the one just decoded. */
function markLive() {
  const tr = $("transcript");
  for (const el of tr.querySelectorAll(".is-current, .pk-now"))
    el.classList.remove("is-current", "pk-now");
  const last = tr.lastElementChild;
  if (!last) return;
  last.classList.add("is-current");
  const words = last.querySelectorAll("[data-w]");
  if (words.length) words[words.length - 1].classList.add("pk-now");
}

function appendSegs(f, segs) {
  const tr = $("transcript");
  const atEnd = tr.scrollHeight - tr.scrollTop - tr.clientHeight < 48;
  const base = f.segments.length - segs.length;
  // a length heard only now can give the times their hours
  tr.style.setProperty("--time-chars", timeChars(f));
  // a second speaker just came: the names go on the turns before too
  if (tr._spk !== turnsShown(f)) renderTranscript(f, "running");
  else tr.insertAdjacentHTML("beforeend", rowsHtml(f, segs, base, true));
  markLive();
  if (atEnd) tr.scrollTop = tr.scrollHeight;
  updateHead(f, "running");
}

/* A row plays from its time stamp, or for a finger from anywhere on it: the
   stamp is too small a target for one (Peter, on his phone, 2026-10-26),
   on a touchscreen as much as there. A mouse keeps the words for selecting,
   and a tap that comes while a selection is up only puts it away. */
let tapClears = false;
$("transcript").addEventListener("pointerdown", (e) => {
  tapClears = e.pointerType === "touch" && !!String(getSelection());
});
$("transcript").addEventListener("click", (e) => {
  const touch = e.pointerType === "touch",
    t = e.target.closest(touch ? ".pk-seg" : ".pk-seg-t"),
    f = current();
  const nb = e.target.closest(".pk-speaker, .pk-sdot");
  if (nb) return openWho(nb);
  // a mark's other model: Transcribe again, on its passage
  const tryIt = e.target.closest(".pk-unheard-try");
  if (tryIt) {
    const at = Number(tryIt.closest(".pk-unheard").dataset.t);
    return (
      f &&
      openRedo(
        f,
        tryIt,
        (f.marks || []).find((k) => k.start === at),
      )
    );
  }
  // a mark plays from where its passage starts
  const mk = e.target.closest(".pk-unheard");
  if (mk && f && modeOf(f) === "review")
    return seek(Number(mk.dataset.t), true);
  if (!t || !f || modeOf(f) !== "review") return;
  if (touch && tapClears) return getSelection().removeAllRanges();
  seek(f.segments[Number(t.closest(".pk-seg").dataset.i)].start, true);
});

/* The transcript from the keyboard (the keyboard audit, 2026-12-17): one
   stop for Tab, where each line's name and time had been one, 1,704 times
   a turn in a 3-hour book, and no line could be played from but with the
   mouse. Its stop is a line's time: the line last gone to, or while it
   plays the line playing. Up and Down go from line to line, Page Up and
   Page Down a screen at a time, Home and End to the first and the last;
   Enter plays from the line and Space plays and pauses, as anywhere; Right
   goes along the line to its speakers, a sentence's and its turn's, or to
   the other model a mark offers, which Enter opens, and Left back. A screen reader reads
   the time, then the line (segHtml, aria-describedby). */
let roveAt = null; // Tab's line: its row, as rowKey says it
/* a row said so that no other is: a mark can start where the line after
   it does */
const rowKey = (row) =>
  row.classList.contains("pk-unheard")
    ? `.pk-unheard[data-t="${row.dataset.t}"]`
    : `.pk-seg[data-i="${row.dataset.i}"]`;
function rove() {
  const tr = $("transcript"),
    f = current();
  for (const b of tr.querySelectorAll('.pk-seg-t[tabindex="0"]'))
    b.tabIndex = -1;
  if (!f || modeOf(f) !== "review") return;
  const seen = (b) => (b && b.getClientRects().length ? b : null);
  const pick =
    seen(
      roveAt != null &&
        tr.querySelector(`${roveAt} > .pk-seg-times > .pk-seg-t`),
    ) ||
    seen(curSeg && curSeg.querySelector(".pk-seg-t")) ||
    [...tr.querySelectorAll(".pk-seg-t")].find(
      (b) => b.getClientRects().length,
    );
  if (pick) pick.tabIndex = 0;
}
// rows drawn again, as a speaker is renamed or a search shows its matches
let roving = false;
new MutationObserver(() => {
  if (roving) return;
  roving = true;
  queueMicrotask(() => {
    roving = false;
    rove();
  });
}).observe($("transcript"), { childList: true, subtree: true });
$("transcript").addEventListener("focusin", (e) => {
  const b = e.target.closest(".pk-seg-t");
  if (!b || b.tabIndex === 0) return;
  roveAt = rowKey(b.closest("[data-t]"));
  rove();
});
/* the next line's time shown from row, d = 1, or the one before, d = -1 */
function lineFrom(row, d) {
  for (
    let x = d > 0 ? row.nextElementSibling : row.previousElementSibling;
    x;
    x = d > 0 ? x.nextElementSibling : x.previousElementSibling
  ) {
    const b = x.querySelector(":scope > .pk-seg-times > .pk-seg-t");
    if (b && b.getClientRects().length) return b;
  }
  return null;
}
/* the keys to line b, its row in sight */
function toLine(b) {
  if (!b) return false;
  b.focus({ preventScroll: true });
  b.closest("[data-t]").scrollIntoView({ block: "nearest" });
  return true;
}
function lineKeys(e) {
  const row = e.target.closest?.(".pk-seg, .pk-unheard"),
    f = current();
  if (!row || !f || modeOf(f) !== "review") return;
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const time = row.querySelector(":scope > .pk-seg-times > .pk-seg-t"),
    onTime = e.target === time;
  let to = null;
  if (e.key === "ArrowDown" || e.key === "ArrowUp")
    to = lineFrom(row, e.key === "ArrowDown" ? 1 : -1) || time;
  else if ((e.key === "Home" || e.key === "End") && onTime) {
    const all = $("transcript").getElementsByClassName("pk-seg-t");
    if (e.key === "Home")
      to = [...all].find((b) => b.getClientRects().length) || null;
    else
      for (let k = all.length - 1; k >= 0 && !to; k--)
        if (all[k].getClientRects().length) to = all[k];
  } else if ((e.key === "PageDown" || e.key === "PageUp") && onTime) {
    // the line a screen on: the last one whose top is within it
    const d = e.key === "PageDown" ? 1 : -1,
      reach = $("transcript").clientHeight * 0.9,
      top = row.getBoundingClientRect().top;
    for (let b = lineFrom(row, d); b; b = lineFrom(b.closest("[data-t]"), d)) {
      if (
        Math.abs(b.closest("[data-t]").getBoundingClientRect().top - top) >
        reach
      )
        break;
      to = b;
    }
  } else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
    // along the line: its time, a sentence's speaker, its turn's name
    const along = [
        ...row.querySelectorAll(
          ".pk-seg-t, .pk-sdot, .pk-speaker, .pk-unheard-try",
        ),
      ],
      k = along.indexOf(e.target);
    to = along[k + (e.key === "ArrowRight" ? 1 : -1)] || null;
  }
  if (to && toLine(to)) e.preventDefault();
}
$("transcript").addEventListener("keydown", lineKeys);

/* ------------------------------------------------------------ waveform -- */

/* A bar and the gap after it, 2 px and 1: fine enough to find a word by.
   At the frame's 8 px, a bar of an 800 px strip held 3 s of a 5-minute
   file; at 3 it holds 1.1 s. */
const BAR = 3;
/* the bars across el: the last needs no gap after it */
const barsIn = (el) => Math.max(1, Math.floor((el.clientWidth + 1) / BAR));

/* The outline's own range: its 10th percentile the strip's floor and its
   99.5th its top. The outline is each slice's loudness over the 48 dB
   below the loudest (src-tauri/src/audio.rs), and narration as even as
   most is within a few dB of its top throughout: drawn on all 48 dB its
   bars were a solid block, its pauses lost (Peter's file, 2026-10-21).
   A recording quieter for minutes at a time puts more than a tenth of it
   under that floor, where it drew as silence: AliceBench's 12 chapters
   as one file (2:58:51) have chapter 4, 11% of it, 13 dB under the rest.
   So the floor goes 3 dB under the quietest stretch of the file where
   that is lower: each stretch a tenth of the file or 5 minutes long,
   whichever is longer, by its median, leaving out stretches more than
   36 dB under the top, which are silence and drew right. A file at one
   level keeps its floor (chapter 1 alone, 10:40, draws as before).
   The range is that of the part read so far: while a recording is read
   the slices still to come are 0 (audio.rs, Rising), and left in they
   were the outline's lowest tenth until nine tenths of it were read, so
   the floor was 0 and every bar stood near the top, then dropped at the
   end (a 65-minute episode: 0.94 of the height on average until 90% was
   read, 0.57 once it all was; by the part read, 0.50 to 0.58 from a tenth
   on; 2026-12-05). The part read is the outline up to its last slice
   over 0, its length that share of seconds.
   Kept on the array, which its file keeps. */
function rangeOf(all, seconds) {
  if (!all._range) {
    let read = all.length;
    while (read > 0 && !all[read - 1]) read--;
    if (!read) return (all._range = [0, 255]);
    const peaks = read < all.length ? all.slice(0, read) : all;
    seconds = (seconds * read) / all.length;
    const s = Float64Array.from(peaks).sort();
    let lo = s[Math.floor(s.length * 0.1)];
    const hi = s[Math.min(s.length - 1, Math.floor(s.length * 0.995))];
    const n = peaks.length;
    const half = Math.max(n / 20, seconds ? (150 * n) / seconds : 0) | 0;
    for (
      let c = half;
      half > 0 && 2 * half < n && c + half <= n;
      c += Math.max(1, (half / 5) | 0)
    ) {
      const w = Float64Array.from(peaks.slice(c - half, c + half)).sort();
      const median = w[w.length >> 1];
      if (median > 64) lo = Math.min(lo, median - 16);
    }
    all._range = [lo, Math.max(hi, lo + 16)];
  }
  return all._range;
}

/* Bars across el from the outline (0-255 a slice) of a recording seconds
   long, the playhead at bar k; no outline draws the empty strip. A bar is
   the mean of the slices under it: their loudest hid every pause shorter
   than a bar. Each bar's height is its share of the waveform's (--v, app.css,
   .pk-wave i), so that the bars follow the waveform's height as the speaker
   bar's place is given or taken, with nothing drawn again. */
function drawWave(el, peaks, at, seconds) {
  const n = barsIn(el);
  const [lo, hi] = peaks && peaks.length ? rangeOf(peaks, seconds) : [0, 255];
  const h = [];
  for (let i = 0; i < n; i++) {
    let v = 0;
    if (peaks && peaks.length) {
      const a = Math.floor((i * peaks.length) / n),
        b = Math.max(a + 1, Math.floor(((i + 1) * peaks.length) / n));
      for (let j = a; j < b; j++) v += peaks[j];
      v = Math.min(1, Math.max(0, (v / (b - a) - lo) / (hi - lo)));
    }
    h.push(v);
  }
  Object.assign(el, { _peaks: peaks, _n: n, _k: -1 });
  el.classList.toggle("is-idle", !peaks);
  el.innerHTML =
    h.map((v) => `<i style="--v:${v.toFixed(4)}"></i>`).join("") +
    `<b class="head"></b>`;
  setHead(el, at);
}

/* the playhead at at (0 to 1) of el, the bars before it played. The
   playhead alone reaches the top, centred on its time as a match's tick
   and a found speaker's turn are (app.css, .pk-wave b.head): drawn as the
   bar it fell in, from that bar's edge, it stood up to 1.5 px off the tick
   of the same time (Peter, Android's on the S25, 2026-11-18). */
function setHead(el, at) {
  if (!el._n) return;
  at = Math.max(0, Math.min(1, at || 0));
  el.lastChild.style.left = `${(at * 100).toFixed(4)}%`;
  const k = Math.max(0, Math.min(el._n - 1, Math.floor(at * el._n)));
  if (k === el._k) return;
  const bars = el.children;
  const [a, b] =
    el._k < 0 ? [0, el._n - 1] : [Math.min(el._k, k), Math.max(el._k, k)];
  for (let i = a; i <= b; i++) bars[i].className = i < k ? "on" : "";
  el._k = k;
}

function drawMainWave() {
  const f = current();
  if (!f || viewName() !== "work") return;
  const mode = modeOf(f),
    wave = $("wave");
  if (mode === "error") return drawBar(f);
  const n = barsIn(wave);
  const at =
    mode === "review"
      ? f.finding
        ? f.finding.done
        : f.duration
          ? f.pos / f.duration
          : 0
      : f.step === "transcribing"
        ? f.done
        : 0;
  drawWave(wave, mode === "waiting" ? null : f.peaks, at, f.duration);
  drawBar(f);
}

/* The drop's strip: a made-up phrase, louder in the middle */
function drawDecor(el) {
  const n = barsIn(el);
  let seed = 11;
  const rnd = () => (seed = (seed * 9301 + 49297) % 233280) / 233280;
  el.innerHTML = Array.from(
    { length: n },
    (_, i) =>
      `<i style="height:${Math.round(6 + Math.sin((Math.PI * (i + 0.5)) / n) * (14 + rnd() * 50))}px"></i>`,
  ).join("");
}

/* The strip redrawn when its width changes: the window resized, or its
   screen shown again. A change of height alone draws nothing: the bars are
   shares of it (drawWave). */
let waveWidth = 0;
const resized = new ResizeObserver(() => {
  const w = $("wave").clientWidth;
  if (w === waveWidth) return;
  waveWidth = w;
  if (viewName() === "work") drawMainWave();
});
resized.observe($("wave"));

/* ------------------------------------------------------------ playback -- */

const player = $("audio");
let playId = null; // the file the player holds
let playing = false;
let curSeg = null,
  curWord = null;

/* Playback's speed, kept between runs (prefs.speed). The player keeps the
   voice's pitch at any of them (preservesPitch, the web views' default), and
   the playhead, the underline and the waveform follow the recording's own
   time, which the speed leaves as it is. */
const SPEEDS = [0.75, 1, 1.25, 1.5, 1.75, 2];
const speed = () => (SPEEDS.includes(prefs.speed) ? prefs.speed : 1);

function showSpeed() {
  const s = speed();
  // 1× is played as 1.0001: at exactly 1 AVFoundation leaves out its
  // time-stretcher, and taking it out or putting it back resets the audio
  // queue, a gap in the sound; between other speeds there is none (the Mac,
  // 2026-10-23: resets at 1.5→1, 1→1.25 and 1→1.0001, none at 1.25→1.5,
  // 1.25→1.0001 or 1.0001→0.75). The default too, which a new file's load
  // sets the speed back to; each only when it differs, and the pitch left
  // as the web view has it, since every one set reconfigures the item.
  const rate = s === 1 ? 1.0001 : s;
  if (player.defaultPlaybackRate !== rate) player.defaultPlaybackRate = rate;
  if (player.playbackRate !== rate) player.playbackRate = rate;
  $("speed").textContent = `${s}×`;
  $("speed").classList.toggle("is-on", s !== 1);
  $("speed").setAttribute("aria-label", t("speed.label", { s }));
  for (const c of $("menu").querySelectorAll("[data-speed]")) {
    c.classList.toggle("is-on", Number(c.dataset.speed) === s);
    c.setAttribute("aria-checked", String(Number(c.dataset.speed) === s));
  }
}

function setSpeed(s) {
  if (s === speed()) return;
  prefs.speed = s;
  showSpeed();
  setPref("speed", s);
}

/* Playback's volume, kept between runs (prefs.volume); muting is for now,
   the slider at 0 while it lasts. Muted, or at 0, the speaker's button
   brings the sound back: at 0, at full. */
let muted = false;
const volume = () =>
  prefs.volume >= 0 && prefs.volume <= 1 ? prefs.volume : 1;

function showVolume() {
  const v = muted ? 0 : volume();
  player.volume = volume();
  player.muted = muted;
  $("vol").value = v;
  $("vol").style.setProperty("--v", `${v * 100}%`);
  $("mute").innerHTML = v === 0 ? ICON.volX : v < 0.5 ? ICON.vol1 : ICON.vol2;
  $("mute").classList.toggle("is-silent", v === 0);
  $("mute").title = t(v === 0 ? "volume.unmute" : "volume.mute");
  $("mute").setAttribute("aria-label", $("mute").title);
}

$("mute").onclick = () => {
  if (muted || volume() === 0) {
    muted = false;
    if (volume() === 0) setPref("volume", 1);
  } else muted = true;
  showVolume();
};
// moved, it is heard at once; let go, it is kept
$("vol").oninput = (e) => {
  muted = false;
  prefs.volume = Number(e.target.value);
  showVolume();
};
$("vol").onchange = (e) => setPref("volume", Number(e.target.value));

const stepSpeed = (d) =>
  setSpeed(
    SPEEDS[
      Math.max(0, Math.min(SPEEDS.length - 1, SPEEDS.indexOf(speed()) + d))
    ],
  );

/* The speeds as chips, then Slower and Faster with their keys: a step
   keeps the menu open, for the next one */
function speedMenu(anchor, keys) {
  const chip = (x) =>
    `<button class="pk-rate" type="button" role="menuitemradio" aria-checked="${x === speed()}" data-speed="${x}">${x}×</button>`;
  const html =
    `<div class="pk-rates" role="group" aria-label="${esc(t("speed.group"))}">${SPEEDS.map(chip).join("")}</div>` +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    `<button class="pk-mi" type="button" role="menuitem" data-step="-1"><span>${esc(t("speed.slower"))}</span><span class="pk-key">&lt;</span></button>` +
    `<button class="pk-mi" type="button" role="menuitem" data-step="1"><span>${esc(t("speed.faster"))}</span><span class="pk-key">&gt;</span></button>`;
  openMenu(anchor, keys, html, "down", (m) => {
    m.onclick = (e) => {
      const c = e.target.closest("[data-speed]"),
        b = e.target.closest("[data-step]");
      if (c) {
        setSpeed(Number(c.dataset.speed));
        if (menuStay) remenu(anchor, () => speedMenu(anchor, true));
        else closeMenu();
      } else if (b) stepSpeed(Number(b.dataset.step));
    };
  });
  showSpeed();
}

/* The player kept for the file it has, unless that file's audio is another
   now: a run again's is saved under the new transcript's name and the one
   before deleted (main.rs, the recent list's gone), and a player left on it
   failed its next seek where WebView2 reads the file again (Windows, a
   line's time clicked after Transcribe again: Play dimmed) */
let playAudio = null; // the audio the player's source was made from
function loadAudio(f) {
  setPlayIcon();
  if (
    playId === f.id &&
    playAudio === f.audio &&
    (player.getAttribute("src") || coming === f.id)
  )
    return;
  playId = f.id;
  playToken++; // a play waiting on the last file's seek stays there
  audioSrc(f);
}

/* The player's source: the cached audio's file by the asset protocol, or on
   Linux by HTTP from the app's own server on 127.0.0.1, since WebKitGTK's
   player can't read media by the asset protocol (serve.rs). */
let coming = null; // the file whose address is on its way
function audioSrc(f) {
  playAudio = f.audio;
  nowPlaying(f.audio ? f : null);
  if (!f.audio) return player.removeAttribute("src");
  if (!isLinux()) return (player.src = T.core.convertFileSrc(f.audio));
  const id = f.id;
  coming = id;
  invoke("audio_url", { path: f.audio }).then(
    (url) => {
      if (coming === id) coming = null;
      if (playId === id) player.src = url;
    },
    (e) => {
      if (coming === id) coming = null;
      f.audioWhy = words(e);
      if (current() === f) setPlayIcon();
    },
  );
}

/* The play button for the file shown; when it cannot play, its tooltip
   says why. */
function setPlayIcon() {
  const f = current(),
    what = t(playing ? "play.pause" : "play.play");
  $("play").innerHTML = playing ? ICON.pause : ICON.play;
  $("play").setAttribute("aria-label", what);
  $("play").title = (f && f.audioWhy) || keyTip(what, t("key.space"));
  $("play").disabled =
    $("speed").disabled =
    $("mute").disabled =
    $("vol").disabled =
      !f || !playable(f);
  nowBtn();
}

function togglePlay() {
  const f = current();
  if (!f || modeOf(f) !== "review" || !playable(f) || playId !== f.id) return;
  if (f.finding) return;
  if (!player.paused) return pausePlayback();
  if (f.pos >= f.duration - 0.05) f.pos = 0;
  playFrom(f.pos);
}

/* Play from t, once the player is there. Asked to seek and play at once,
   WebKit on macOS 27 starts the player at its old place and seeks it while
   it plays; with the old place's bytes still on their way, its GPU process
   deadlocked and the window hung (the Mac, 2026-10-23: a seek to 1187 s,
   then play). The seek finishes first, then the play. */
let playToken = 0; // the latest play asked for; a pause, or a newer one, cancels the rest
function playFrom(pos) {
  const start = () =>
    player
      .play()
      .catch((e) => toast(t("play.cant"), { err: true, detail: e.message }));
  const mine = ++playToken;
  if (Math.abs(player.currentTime - pos) < 0.01 && !player.seeking)
    return start();
  player.currentTime = pos;
  const go = () => {
    if (mine === playToken && player.seeking) return; // a later seek's seeked comes next
    player.removeEventListener("seeked", go);
    if (mine === playToken) start();
  };
  player.addEventListener("seeked", go);
}

/* The player stops and its file keeps its place, at once: the pause event
   comes later, maybe after another file has taken the player. */
function pausePlayback() {
  playToken++;
  if (player.paused) return;
  const f = files.find((x) => x.id === playId);
  if (f) f.pos = player.currentTime;
  playing = false;
  player.pause();
  setPlayIcon();
}

function seek(t, play) {
  const f = current();
  if (!f || !playable(f) || f.finding) return;
  onlyMoved();
  f.pos = Math.max(0, Math.min(f.duration, t));
  showTime(f.pos, true);
  if (play && player.paused) playFrom(f.pos);
  else player.currentTime = f.pos;
}

player.addEventListener("play", () => {
  playing = true;
  setPlayIcon();
  requestAnimationFrame(tick);
});
player.addEventListener("pause", () => {
  playing = false;
  setPlayIcon();
});
player.addEventListener("ended", () => {
  playing = false;
  setPlayIcon();
  const f = files.find((x) => x.id === playId);
  if (!f) return;
  f.pos = f.duration;
  if (current() === f) showTime(f.pos);
});
/* a window out of sight gets no animation frames; the player's own few
   updates a second keep the place there */
player.addEventListener("timeupdate", () => {
  const f = current();
  if (playing && f && playId === f.id) {
    f.pos = player.currentTime;
    showTime(f.pos, "smooth");
  }
});
/* What the system shows as playing (the Mac's Now Playing, Windows's media
   controls): the recording's name over the app's, with its icon, where it
   showed the app's name over a dash. Its buttons go through the app's own
   play, pause and seek, so that the place a file keeps follows them: the
   player's own skip, taken while paused, would move the player and not that
   place (timeupdate keeps it only while playing), and the next play would
   go back to it. A web view without a media session shows what it did. */
const session = "mediaSession" in navigator ? navigator.mediaSession : null;
function nowPlaying(f) {
  if (!session) return;
  session.metadata = f
    ? new MediaMetadata({
        title: f.name,
        artist: "Piquito",
        artwork: [
          { src: "now-playing.png", sizes: "512x512", type: "image/png" },
        ],
      })
    : null;
}
if (session) {
  const on = (action, fn) => {
    try {
      session.setActionHandler(action, fn);
    } catch {
      // an action this web view doesn't offer
    }
  };
  // the system's skip buttons say 15 s, where the arrow keys move 5
  const skip = (by) => {
    const f = current();
    if (f) seek(f.pos + by);
  };
  on("play", () => player.paused && togglePlay());
  on("pause", pausePlayback);
  on("seekbackward", (d) => skip(-(d.seekOffset || 15)));
  on("seekforward", (d) => skip(d.seekOffset || 15));
  on("seekto", (d) => seek(d.seekTime));
}
player.addEventListener("error", () => {
  const f = files.find((x) => x.id === playId);
  if (!f || !f.audio) return;
  f.audioWhy = t("play.cant");
  if (current() !== f) return;
  setPlayIcon();
  $("wavebtn").disabled = true;
  $("wave").classList.add("is-off");
});

function tick() {
  if (!playing) return;
  const f = current();
  if (f && playId === f.id) {
    f.pos = player.currentTime;
    showTime(f.pos, "smooth");
  }
  requestAnimationFrame(tick);
}

function inSight(el) {
  const r = el.getBoundingClientRect(),
    box = $("transcript").getBoundingClientRect();
  // under the strip, where it is over the rows' top (fitLift)
  return r.bottom > box.top + (lifted ? lifted.cover : 0) && r.top < box.bottom;
}

/* The playing row brought into sight, its middle a third of the way down
   the rows in sight (under the strip where it is over them, as inSight has
   it): a listener reads ahead, and the rows' middle sits below the
   window's, under the strip, the speakers and Find, so a row centred in
   them looked low in the window (rc2 centred it). A row taller than two
   thirds of them comes to their top. Where the strip is over the rows it
   goes up as they scroll (liftTo), so the top of the rows in sight depends
   on where the scroll lands: the landing is found by halves, since the row
   rises a pixel for each pixel scrolled and its goal by at most that. */
function bringRow(seg, behavior) {
  // a row Only matches hides has no box: its rect is all zeros, which put
  // the row at the rows' top and scrolled there; it stays where it is, as
  // scrollIntoView left it
  if (!seg.getClientRects().length) return;
  const tr = $("transcript"),
    box = tr.getBoundingClientRect(),
    r = seg.getBoundingClientRect(),
    // the row's top in the rows, and the rows' height in the window
    at = r.top - box.top + tr.scrollTop,
    h = box.height;
  // how much of the rows the strip covers at a scroll of y (liftTo)
  const cover = (y) =>
    lifted
      ? lifted.h - Math.min(Math.max(y, 0), lifted.most, lifted.cap ?? Infinity)
      : 0;
  // how far the row's top would be under where it should be, at y
  const off = (y) => {
    const c = cover(y);
    return at - y - Math.max(c, c + (h - c) / 3 - r.height / 2);
  };
  let lo = -h,
    hi = tr.scrollHeight;
  for (let k = 0; k < 40 && hi - lo > 0.5; k++) {
    const mid = (lo + hi) / 2;
    if (off(mid) > 0) lo = mid;
    else hi = mid;
  }
  tr.scrollTo({ top: Math.max(0, hi), behavior });
}

/* last index whose start is at or before t, or -1 */
function at(list, t) {
  let lo = 0,
    hi = list.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (list[mid].start <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

/* The reader's place in the transcript as drawn: row if it is in sight,
   else the first row in sight (where stays is given, the first it keeps,
   by index); its time (data-t, so that it holds whatever rows the file has now)
   and where it is in the window. toPlace puts the row of that time there
   again once the transcript is drawn anew: in the window, not in the
   transcript, so that the text stays still while the names over it come or
   go (eight of them took two lines) and the pointer stays on the mark it
   clicked. */
function placeOf(row, stays = null) {
  const tr = $("transcript"),
    box = tr.getBoundingClientRect(),
    // under the strip, where it is over the rows' top, as inSight has it
    top = box.top + (lifted ? lifted.cover : 0),
    rows = tr.getElementsByClassName("pk-seg");
  let el = row && row.isConnected && !row.hidden && inSight(row) ? row : null;
  if (!el) {
    // the first row in sight: by halves where every row shows, else in
    // turn, since hidden rows have no place to search by
    let i = 0;
    if (!tr.classList.contains("is-only")) {
      let hi = rows.length;
      while (i < hi) {
        const mid = (i + hi) >> 1;
        if (rows[mid].getBoundingClientRect().bottom <= top) i = mid + 1;
        else hi = mid;
      }
    }
    for (; i < rows.length; i++) {
      const r = rows[i],
        b = r.getBoundingClientRect();
      if (r.hidden || b.bottom <= top) continue;
      if (b.top >= box.bottom) break;
      if (!stays || stays(i)) {
        el = r;
        break;
      }
    }
  }
  return el
    ? {
        t: Number(el.dataset.t),
        y: el.getBoundingClientRect().top,
        top: tr.scrollTop === 0,
      }
    : null;
}
/* A transcript read from its start stays at its start: kept in the window,
   its first row went out of sight under a line that came above it (the
   recognized names' note, 48 px at 820x760; the desktop sweep, 2026-12-07). */
function toPlace(f, place) {
  const el = place && rowEl(at(f.segments, place.t));
  if (place && place.top) $("transcript").scrollTop = 0;
  else if (el && !el.hidden)
    $("transcript").scrollTop += el.getBoundingClientRect().top - place.y;
}

/* The playhead at t: the time, the waveform, and the segment and word
   under it, brought into sight when follow says how: "smooth" while it
   plays, at once after a jump. */
/* reduced motion: playback's scroll jumps to the row instead of gliding */
const calm = matchMedia("(prefers-reduced-motion: reduce)");
function showTime(t, follow = false) {
  const f = current();
  if (!f) return;
  $("time").textContent = tc(t, f);
  const wave = $("wave");
  if (wave._n && f.duration && !f.finding) setHead(wave, t / f.duration);
  let seg = null,
    word = null;
  if (t > 0 || playing) {
    const rows = f.segments,
      i = at(rows, t);
    seg = i >= 0 ? rowEl(i) : null;
    if (seg) {
      const k = at(rows[i].words || [], t);
      word = k >= 0 ? seg.querySelector(`[data-w="${k}"]`) : null;
    }
  }
  if (seg !== curSeg) {
    // while it plays, only a reader still with the playhead is taken along
    const along = follow && (follow !== "smooth" || !curSeg || inSight(curSeg));
    if (curSeg) curSeg.classList.remove("is-current");
    if (seg) {
      seg.classList.add("is-current");
      if (along)
        bringRow(seg, follow === "smooth" && !calm.matches ? "smooth" : "auto");
    }
    curSeg = seg;
    if (playing && !$("transcript").contains(document.activeElement)) {
      roveAt = null;
      rove();
    }
  }
  if (word !== curWord) {
    if (curWord) curWord.classList.remove("pk-now");
    if (word) word.classList.add("pk-now");
    curWord = word;
  }
  // a search's match after the playhead: where a jump lands, and as
  // playback passes one
  if (follow) followHit(t, follow === true);
  nowBtn();
}

/* Back to the row playing, for a reader who has scrolled away from it while
   it plays, or whom a turn renamed or a search stepped through left
   elsewhere ("I get lost and can't find it again"; the
   Android app's Now button, Screens.kt): over the transcript's foot, an
   arrow the way the row is and the playhead's time, which says what the
   arrow points at. A click brings the row to the middle, where playback
   takes the reader along again (showTime). Not for a row Only matches
   hides, which has no place to go to. */
function nowBtn() {
  const b = $("nowbtn"),
    f = current();
  let away = 0;
  if (
    playing &&
    f &&
    playId === f.id &&
    curSeg?.isConnected &&
    !curSeg.hidden
  ) {
    const r = curSeg.getBoundingClientRect(),
      box = $("transcript").getBoundingClientRect(),
      // under the strip, where it is over the rows' top (fitLift)
      top = box.top + (lifted ? lifted.cover : 0);
    away = r.bottom <= top ? -1 : r.top >= box.bottom ? 1 : 0;
  }
  if (!away) {
    b.hidden = true;
    return;
  }
  // whole seconds: hundredths running in a button draw the eye from the text
  const time = hms(f.pos, f.duration || 0),
    key = `${away} ${time}`;
  if (b.dataset.key !== key) {
    b.dataset.key = key;
    b.innerHTML = `${away < 0 ? ICON.up : ICON.down}<span>${time}</span>`;
    b.setAttribute("aria-label", t("play.back", { time }));
    b.title = t("play.back", { time });
  }
  b.hidden = false;
}
$("nowbtn").addEventListener("click", () => {
  if (curSeg) bringRow(curSeg, calm.matches ? "auto" : "smooth");
});
// above a toast while one shows, wherever it is shown and hidden from
new MutationObserver(() =>
  $("nowbtn").classList.toggle("is-lifted", !$("toast").hidden),
).observe($("toast"), { attributeFilter: ["hidden"] });
/* the reader's own scrolling, once a frame */
let nowFrame = 0;
$("transcript").addEventListener(
  "scroll",
  () => {
    nowFrame ||= requestAnimationFrame(() => {
      nowFrame = 0;
      nowBtn();
    });
  },
  { passive: true },
);

/* The strip's time is where its format is chosen: seconds and hundredths,
   or frames. A video's frames are counted at its own rate, an audio file's
   at the rate picked here, which a video can be told to keep to as well:
   an editor's timeline has one rate, whatever its clips were shot at. */
const RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60];
function timeMenu(anchor, keys) {
  const f = current();
  if (!f) return;
  const now = f.pos || 0,
    rate = rateOf(f),
    own = ownRate(f);
  const choice = (frames, label, sub) =>
    `<button class="pk-mi" type="button" role="menuitemradio" aria-checked="${!!prefs.frames === frames}" ` +
    `data-frames="${frames ? 1 : 0}"><span>${label}</span><small>${sub}</small>${!!prefs.frames === frames ? ICON.check : ""}</button>`;
  const chip = (value, label, on) =>
    `<button class="pk-rate${on ? " is-on" : ""}" type="button" role="menuitemradio" aria-checked="${on}" data-rate="${value}">${label}</button>`;
  const html =
    choice(false, esc(t("times.seconds")), stamp(now, f.duration || 0)) +
    choice(
      true,
      esc(t("times.frames")),
      esc(
        t(own ? "times.frames_at_video" : "times.frames_at", {
          time: timecode(now, rate),
          rate: rateLabel(rate),
        }),
      ),
    ) +
    `<div class="pk-rates" role="group" aria-label="${esc(t("times.rates"))}">` +
    (f.fps > 0
      ? chip(
          "video",
          esc(t("times.video_rate", { rate: rateLabel(f.fps) })),
          own,
        )
      : "") +
    RATES.map((r) => chip(r, r, !own && Math.abs(r - rate) < 0.001)).join("") +
    "</div>";
  openMenu(anchor, keys, html, "down wide", (m) => {
    m.onclick = async (e) => {
      const b = e.target.closest("[data-frames]"),
        r = e.target.closest("[data-rate]");
      if (!b && !r) return;
      if (r && r.dataset.rate === "video") prefs.video_rate = true;
      else if (r) {
        prefs.fps = Number(r.dataset.rate);
        // picked over a video's own rate, it is the rate for every video
        if (f.fps > 0) prefs.video_rate = false;
      }
      const stay = menuStay;
      if (!stay) closeMenu();
      // a rate picked is a rate to count in
      await setPref("frames", r ? true : b.dataset.frames === "1");
      retime();
      if (stay) remenu(anchor, () => timeMenu(anchor, true));
    };
  });
}

/* the times drawn again in the format chosen, playback, the reader's place
   and the match they were on as they were */
function retime() {
  const f = current();
  if (!f || modeOf(f) !== "review") return;
  $("dur").textContent = f.duration == null ? "" : lengthOf(f);
  const tr = $("transcript"),
    top = tr.scrollTop,
    on = hitAt;
  // the rows drawn again for their times, and the search's marks with them
  renderTranscript(f, "review");
  tr.scrollTop = top;
  showTime(f.pos);
  if (query || who) {
    runFind();
    if (on >= 0 && on < hits.length) goHit(on);
    tr.scrollTop = top;
  }
}

$("time").onclick = (e) => timeMenu(e.currentTarget, !e.detail);
$("play").onclick = () => togglePlay();
$("speed").onclick = (e) => speedMenu(e.currentTarget, !e.detail);
$("wavebtn").addEventListener("click", (e) => {
  const f = current();
  // Enter or Space on it is not a place on it
  if (!f || !e.detail) return;
  const r = $("wave").getBoundingClientRect();
  seek(((e.clientX - r.left) / r.width) * f.duration, false);
});
$("wavebtn").addEventListener("keydown", (e) => {
  const f = current();
  if (!f) return;
  const to = {
    ArrowLeft: f.pos - 5,
    ArrowRight: f.pos + 5,
    Home: 0,
    End: f.duration,
  }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  seek(to, false);
});

/* ---------------------------------------------------------------- find -- */

let query = "",
  // the speaker found (findWho): their turns are the matches, or with
  // words typed the words' matches in their sentences alone; 0 for none
  who = 0,
  // only the sentences found shown (applyOnly)
  only = false,
  hits = [],
  hitTimes = [],
  hitAt = -1,
  // the match the playhead last passed when the reader was last put by it
  // (followHit); -1 for none
  passed = -1;

/* the match the playhead has last passed at t, or -1 */
function passedAt(t) {
  let k = -1;
  hitTimes.forEach((h, j) => {
    if (h <= t) k = j;
  });
  return k;
}

/* text with each match marked, and where in text it starts */
/* The word of s at a character of its text, found as bodyHtml finds them:
   its index, or -1 before the first */
function wordAt(s, offset) {
  let at = 0,
    found = -1;
  (s.words || []).forEach((w, k) => {
    const j = s.text.indexOf(w.text, at);
    if (j < 0) return;
    if (j <= offset) found = k;
    at = j + w.text.length;
  });
  return found;
}

/* The rows' marks follow the search without the transcript drawn anew:
   drawing a 3-hour book again on each key typed (1,730 rows, 34,000
   elements) took 135-450 ms a key on the 9950X, most of it layout, as
   many to take a letter away (pktito-9950x's measure, 2026-11-03). A
   search finds its matches in the rows' text; a row whose marks change is
   only noted (stale), and drawn again when it is in sight, or near it, or
   goHit goes to it. Marks move no text, so the rows keep their heights. */
const stale = new Set(),
  inView = new Set();
// the rows drawn with marks: a search that no longer matches one draws it again
let marked = [];
const sight = new IntersectionObserver(
  (es) => {
    for (const e of es) {
      const i = Number(e.target.dataset.i);
      if (e.isIntersecting) {
        inView.add(i);
        markRow(i);
      } else inView.delete(i);
    }
  },
  { root: $("transcript"), rootMargin: "100% 0px" },
);

/* after the transcript is drawn: its rows, as drawn for the search */
function watchRows(rows) {
  sight.disconnect();
  stale.clear();
  inView.clear();
  marked = rows.map((s) => matchesIn(s).length > 0);
  for (const el of $("transcript").querySelectorAll(".pk-seg"))
    sight.observe(el);
}

/* row i drawn again for the search, if it is stale; the playhead's word and
   the current match lit in it as they were */
function markRow(i) {
  if (!stale.delete(i)) return;
  const f = current(),
    s = f && f.segments[i],
    p = rowEl(i)?.querySelector("p");
  if (!s || !p) return;
  const lit = curWord && p.contains(curWord) ? curWord.dataset.w : null;
  const nb = p.querySelector(".pk-speaker");
  p.innerHTML = (nb ? nb.outerHTML : "") + bodyHtml(s, i);
  marked[i] = !!query && p.querySelector(".pk-hit") !== null;
  if (lit !== null) {
    curWord = p.querySelector(`[data-w="${lit}"]`);
    if (curWord) curWord.classList.add("pk-now");
  }
  if (hitAt >= 0 && hits[hitAt].i === i)
    for (const el of p.querySelectorAll(`[data-hit="${i}.${hits[hitAt].hi}"]`))
      el.classList.add("is-on");
}

/* The search as the field has it, the transcript's marks with it; sought
   when the reader typed it, rather than the transcript drawn anew under it */
function runFind(sought) {
  const f = current();
  if (!f || modeOf(f) !== "review") return;
  // the time of the match the reader is on, before the search changes
  const was = hitTimes[hitAt];
  // the speaker found while their name shows, and the words in the field:
  // with both, the words in the speaker's sentences
  // ("show me everything Ed Elson said", and a phrase of theirs)
  if (who && !(spkShown(f) && present(f).includes(who))) who = 0;
  query = $("find").value.trim();
  const rows = f.segments;
  // each match, by its row and its number in the row, at its word's time,
  // for its tick under the waveform; with no words, the speaker found's,
  // each of their turns, by its first row (hi -1: its name, not its
  // words), at its start
  hits = [];
  hitTimes = [];
  rows.forEach((s, i) => {
    const found = matchesIn(s);
    found.forEach(([a], hi) => {
      hits.push({ i, hi });
      const k = wordAt(s, a);
      hitTimes.push(k >= 0 ? s.words[k].start : s.start);
    });
    if (
      who &&
      !query &&
      s.speaker === who &&
      (i === 0 || rows[i - 1].speaker !== who)
    ) {
      hits.push({ i, hi: -1 });
      hitTimes.push(s.start);
    }
    if (found.length || marked[i]) stale.add(i);
  });
  hitAt = -1;
  for (const i of inView) markRow(i);
  markNames();
  applyOnly(f);
  // the bar: the speaker found's turns alone (drawBar)
  drawBar(f);
  // the match the reader was on while it is still one, so that a search
  // typed on keeps its place, as Android's does; otherwise the match the
  // playhead last passed, so that a search typed as it plays or rests
  // mid-recording starts where the listener is; the first when it has
  // passed none
  passed = passedAt(f.pos);
  const kept = hitTimes.indexOf(was);
  if (hits.length) {
    const k = kept >= 0 ? kept : Math.max(0, passed);
    // typed at rest, the playhead to the match the reader goes to, so that
    // Play starts where the transcript went: a search typed is a place
    // sought; playing, it stays with the listener, and
    // the reader follows it (followHit). Before goHit, as in stepHit: the
    // seek's follow would take the reader to the last of matches in one word
    if (sought && !playing) seek(hitTimes[k], false);
    goHit(k);
  } else findCount();
}

/* The reader on the match the playhead last passed, the first where it has
   passed none, as a tick tapped puts them: as playback
   passes a match, and wherever a seek lands (jump), though it lands short
   of the next. A match stepped to stays until then. The transcript stays
   where the playhead has it. */
function followHit(t, jump) {
  if (!hits.length) return;
  const k = passedAt(t);
  if (!jump && k === passed) return;
  passed = k;
  goHit(Math.max(0, k), false);
}

/* A step (Enter, the arrows) takes the playhead to its match, as a tick
   does: while it plays, because the reader follows the playhead and would
   be taken back at the next match passed; at rest, so that Play starts at
   the word the transcript went to. A step at rest once only read, keeping
   the listener's place (2026-10-27), but with the transcript at the match
   a Play from elsewhere felt like a mistake. */
function stepHit(d) {
  if (!hits.length) return;
  const k = (hitAt + d + hits.length) % hits.length;
  seek(hitTimes[k], false);
  goHit(k);
}

/* every piece of match k, its row drawn for the search first; a turn of
   the speaker found, its name (markNames) */
function hitPieces(k) {
  const { i, hi } = hits[k];
  if (hi < 0) return rowEl(i)?.querySelectorAll(".pk-speaker > .pk-hit") || [];
  markRow(i);
  return rowEl(i).querySelectorAll(`[data-hit="${i}.${hi}"]`);
}

/* the names of the speaker found's turns marked as a search's matches are
   (app.css, .pk-hit), and no others */
function markNames() {
  for (const el of $("transcript").querySelectorAll(".pk-speaker > .pk-hit"))
    el.classList.remove("pk-hit", "is-on");
  for (const { i, hi } of hits)
    if (hi < 0)
      rowEl(i)?.querySelector(".pk-speaker > span")?.classList.add("pk-hit");
}

function goHit(k, scroll = true) {
  if (hitAt >= 0)
    for (const el of hitPieces(hitAt)) el.classList.remove("is-on");
  hitAt = k;
  for (const el of hitPieces(hitAt)) el.classList.add("is-on");
  // one voice's turn, with no name to mark, by its row
  if (scroll) onlyMoved();
  if (scroll)
    (hitPieces(hitAt)[0] || rowEl(hits[hitAt].i))?.scrollIntoView({
      block: "center",
    });
  findCount();
}

/* the ticks' lane's width, kept as it changes: read after the count is
   written, it laid the window out again inside each key typed */
let laneWidth = 0;
new ResizeObserver(([e]) => {
  laneWidth = e.contentRect.width;
}).observe($("ticks"));

/* the count, previous and next, and the ticks */
function findCount() {
  const finding = !!query || !!who;
  $("find-n").textContent = finding
    ? `${hits.length ? hitAt + 1 : 0}/${hits.length}`
    : "";
  $("find-box").classList.toggle("has-query", finding);
  showWho();
  showOnly(finding);
  $("find-prev").disabled = $("find-next").disabled = hits.length < 2;
  const f = current(),
    dur = f && f.duration;
  // one tick a pixel of the lane, and the current one: "l" in a 3-hour
  // book has 4,872 matches, and a tick each was 4,872 elements a key typed;
  // a click takes the nearest match by its time, not by its tick
  const lane = laneWidth || 2000,
    taken = new Set();
  $("ticks").innerHTML = dur
    ? hitTimes
        .map((t, k) => {
          const px = Math.round((t / dur) * lane);
          if (k !== hitAt && taken.has(px)) return "";
          taken.add(px);
          return `<i data-k="${k}"${k === hitAt ? ' class="is-on"' : ""} style="left:${((t / dur) * 100).toFixed(3)}%"></i>`;
        })
        .join("")
    : "";
  // the waveform a little shorter while there are ticks (app.css), its bars
  // with it (drawWave)
  $("strip").classList.toggle("has-ticks", !!dur && hits.length > 0);
}

/* the speaker found before the field, an x after their name, which lets
   them go and keeps the words (a phone's keyboard has
   no Backspace for an empty field), and their name over the transcript
   pressed */
function showWho() {
  const f = current(),
    el = $("find-who"),
    name = who && f ? nameOf(f, who) : "";
  el.hidden = !who;
  el.innerHTML = name
    ? `<span>${markHtml(who)}${esc(name)}</span>${ICON.x}`
    : "";
  el.title = name ? t("find.who_remove", { name }) : "";
  el.setAttribute("aria-label", el.title);
  $("find-box").classList.toggle("has-who", !!who);
  for (const c of $("chips").querySelectorAll(".pk-chip"))
    c.setAttribute("aria-pressed", String(Number(c.dataset.s) === who));
}

/* Only matches (Peter's question of 2026-11-15: "show me everything Ed
   Elson said"): while something is found, the switch after the names, and
   after Find where Find is on that line, shows only the sentences found:
   those with a match of the words, or with only a speaker found, every
   sentence of theirs. Each still plays from its time, and the playhead
   still goes through the whole recording. A run of the rows shown stands
   apart as a turn does, its line ending inside its first and last, and a
   run that starts inside a turn has its speaker's name, which otherwise
   only a turn's first sentence has. Off by default, and off again once the
   search is let go; Copy and Save as have the whole transcript. The other
   rows are hidden, not taken out: rowEl counts them. */
function applyOnly(f) {
  const tr = $("transcript"),
    els = tr.getElementsByClassName("pk-seg"),
    rows = f.segments,
    on = only && (!!query || !!who);
  tr.classList.toggle("is-only", on);
  for (const b of tr.querySelectorAll(".pk-lent")) b.remove();
  const shown = on ? shownRows(f) : null;
  const many = turnsShown(f);
  let seen = false;
  for (let i = 0; i < els.length; i++) {
    const el = els[i],
      show = !shown || shown[i],
      from = !!shown && show && !(i > 0 && shown[i - 1]),
      to = !!shown && show && !(i + 1 < rows.length && shown[i + 1]);
    el.hidden = !show;
    el.classList.toggle("pk-from", from);
    el.classList.toggle("pk-to", to);
    el.classList.toggle("pk-lead", !!shown && show && !seen);
    el.classList.toggle("pk-gap", from && seen);
    if (shown && show) seen = true;
    // a run from inside a turn: the turn's name, for the whole turn
    if (from && many && rows[i].speaker != null && !turnStarts(rows, i)) {
      let a = i;
      while (a > 0 && rows[a - 1].speaker === rows[i].speaker) a--;
      el.querySelector("p").insertAdjacentHTML(
        "afterbegin",
        nameBtn(f, a).replace(
          'class="pk-speaker"',
          'class="pk-speaker pk-lent"',
        ),
      );
    }
  }
  const none = tr.querySelector(".pk-none");
  if (on && !seen) {
    if (!none)
      tr.insertAdjacentHTML(
        "afterbegin",
        `<p class="pk-none">${esc(t("find.only_none"))}</p>`,
      );
  } else none?.remove();
  // Tab's line, if it is no longer shown, one that is
  rove();
}

/* the rows Only matches shows, by index: those with a match of the words,
   or with only a speaker found, every sentence of theirs */
function shownRows(f) {
  const shown = f.segments.map((s) => !query && s.speaker === who);
  for (const { i } of hits) shown[i] = true;
  return shown;
}

/* the switch, while something is found; off again once nothing is */
function showOnly(finding) {
  const f = current();
  if (!finding) {
    only = false;
    onlyBack = null;
  }
  $("only-track").hidden = !finding || !f || modeOf(f) !== "review";
  const b = $("only");
  b.setAttribute("aria-pressed", String(only));
  b.innerHTML = `${ICON.check}<span>${esc(t("find.only"))}</span>`;
  b.title = t(only ? "find.only_all" : "find.only_show");
}

/* Turned, the same on Android (Follow.keep) and iOS (Rows.keep). The
   reader's row is the match they are on or the row at the playhead, where
   one is in sight, else the first row in sight.

   Turned on: their row stays where it is in the window if it is a match,
   else the first match in sight does; with none, the next match after
   their row (the last, past them all) comes to where their row was. Never
   the match they are on from out of sight: that took a reader 27 minutes
   from the playhead (Peter, the iPhone 16e, 2026-11-20).

   Turned off: back where they were when it was turned on (onlyBack), with
   the row at the playhead there instead for a reader who was with it as it
   played; once they have moved (a wheel, a key or a press on the
   transcript, a seek, a move to a match), their row now stays where it
   is. */
let onlyBack = null;
function onlyMoved() {
  onlyBack = null;
}
for (const e of ["wheel", "pointerdown", "touchmove"])
  $("transcript").addEventListener(e, onlyMoved, { passive: true });
// the keys that scroll, but for Space on the switch itself, which turns it
document.addEventListener("keydown", (e) => {
  if (
    /^(Page|Arrow)(Up|Down)$|^(Home|End| )$/.test(e.key) &&
    !e.target.closest?.("button, input, select, textarea")
  )
    onlyMoved();
});

$("only").onclick = () => {
  const f = current();
  if (!f || !(query || who)) return;
  const sight = (el) =>
      el && el.isConnected && !el.hidden && inSight(el) ? el : null,
    hit = sight(hitAt >= 0 ? rowEl(hits[hitAt].i) : null),
    now = sight(curSeg),
    mine = placeOf(hit || now);
  let place = mine;
  if (!only) {
    const shown = shownRows(f),
      i = mine ? at(f.segments, mine.t) : -1;
    onlyBack = mine && { ...mine, following: playing && !!now };
    if (!(i >= 0 && shown[i])) {
      place = placeOf(null, (k) => shown[k]);
      if (!place && mine) {
        let k = shown.indexOf(true, i + 1);
        if (k < 0) k = shown.lastIndexOf(true);
        // whole, where their row was partly over the top
        if (k >= 0)
          place = {
            t: f.segments[k].start,
            y: Math.max(mine.y, $("transcript").getBoundingClientRect().top),
          };
      }
    }
  } else if (onlyBack) {
    place =
      onlyBack.following && curSeg?.isConnected
        ? { t: Number(curSeg.dataset.t), y: onlyBack.y }
        : onlyBack;
    onlyBack = null;
  }
  only = !only;
  applyOnly(f);
  showOnly(true);
  if (place) toPlace(f, place);
  nowBtn();
};

function clearFind() {
  who = 0;
  $("find").value = "";
  runFind();
}

function openFind() {
  const f = current();
  if (shown() !== "work" || !f || $("find-box").hidden) return;
  $("find").focus();
  $("find").select();
}

// words typed are sought, in the speaker found's sentences where one is
$("find").addEventListener("input", () => runFind(true));
$("find-prev").onclick = (e) => {
  e.preventDefault();
  stepHit(-1);
};
$("find-next").onclick = (e) => {
  e.preventDefault();
  stepHit(1);
};
// the search let go, as Esc does
$("find-clear").onclick = (e) => {
  e.preventDefault();
  letFindGo();
};
/* The search let go, and the keys out of the field, so that Space plays
   again: to the line of the match it was on, or Tab's line of the
   transcript, or the first line in sight, whichever is in sight once the
   search has let the transcript go back where the reader was (Only
   matches' place rule, applyOnly); never a scroll of its own, which took
   the reader from there to the match (the UI harness's alice12-only-esc,
   2026-12-17). To nothing while there are no lines to go to (rove). */
function letFindGo() {
  const hit = hitAt >= 0 && hits[hitAt] ? rowEl(hits[hitAt].i) : null,
    f = current();
  clearFind();
  $("find").blur();
  if (!f || modeOf(f) !== "review") return;
  requestAnimationFrame(() => {
    rove();
    const seen = (b) =>
      b && b.getClientRects().length && inSight(b) ? b : null;
    const line =
      seen(hit && hit.querySelector(".pk-seg-t")) ||
      seen($("transcript").querySelector('.pk-seg-t[tabindex="0"]')) ||
      [...$("transcript").getElementsByClassName("pk-seg-t")].find(seen);
    if (line && !$("find").contains(document.activeElement))
      line.focus({ preventScroll: true });
  });
}
/* a tick: its match, and the playhead there. A click on the lane takes the
   tick nearest it within 16 px, as Android's lane does: ticks are 9 px
   wide and overlap where matches are close, and the one drawn over took a
   click meant for the nearer (2 px right of one, the next 3 px further). */
$("ticks").addEventListener("click", (e) => {
  const f = current(),
    r = e.currentTarget.getBoundingClientRect();
  if (!f || !f.duration) return;
  let i = -1,
    near = 16;
  hitTimes.forEach((t, k) => {
    const d = Math.abs(r.left + (t / f.duration) * r.width - e.clientX);
    if (d < near) {
      near = d;
      i = k;
    }
  });
  if (i < 0) return;
  seek(hitTimes[i], false);
  // after the seek, which puts the reader on the match it last passed: a
  // tick's own, where two share its time
  goHit(i);
});
/* the speaker before the field let go, the words kept, and the keys back
   in the field */
$("find-who").addEventListener("click", () => {
  findWho(current(), who);
  $("find").focus({ preventScroll: true });
});
$("find").addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    stepHit(e.shiftKey ? -1 : 1);
  } else if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    letFindGo();
  } else if (e.key === "Backspace" && who && !$("find").value) {
    // the speaker before the field taken back, as a word's last letter is
    e.preventDefault();
    clearFind();
  }
});

/* ------------------------------------------------------------ speakers -- */

/* Who said what (PKT-27; the speakers design, page version 7, every call
   Peter's of 2026-11-09). A segment says its speaker, numbered from 1 by
   first word as piquito-c numbers them, eight at most, the diarizer's; a
   change of speaker ends a sentence and a cue, so a turn is a speaker's
   segments in a row. The names are the file's own, speaker n's at n - 1,
   "" for "Speaker n": no voice is remembered between recordings. The
   switch shows them, kept for the next file, and every saved format has
   them while it does. */
const SPEAKERS = 8;
/* a speaker's colour; 0 is "Other", the voices the held run kept from a
   number (libpiquito pk_held_others, PKT-49): gray, and named "Other" at
   their turns as a speaker is (a gray turn with no name
   read as a glitch). Other is not one voice: no one to find or rename,
   and never heard for a saved speaker (voices.rs cuts numbered speakers'
   clips alone, as the diarizer found them, so a turn moved into Other or
   out of it by hand changes no one's saved voice). */
const slotOf = (n) => (n > 0 ? ((n - 1) % SPEAKERS) + 1 : 0);
const markHtml = (n) =>
  `<i class="pk-mark${slotOf(n) > 4 ? " is-sq" : ""}" style="background:var(--speaker-${slotOf(n)})"></i>`;

/* f's speakers, in the order they first speak: not "other" (0), who is
   no one to find, rename or give sentences to */
function present(f) {
  const seen = [];
  for (const s of f.segments)
    if (s.speaker > 0 && !seen.includes(s.speaker)) seen.push(s.speaker);
  return seen;
}
/* shown where found, one speaker as much as eight: the model may have
   heard two voices as one, which New speaker puts right (the solo episode showed nothing, as if none were found).
   Hidden for one transcript by its switch (f.hidden, kept with it on the
   recent list): what the next transcription does is the ready screen's
   switch, prefs.speakers (one switch that hid these and
   slowed every later file had stopped being intuitive), but for Transcribe
   again, which finds speakers where the transcript shows them (redoGo) */
const spkShown = (f) => !!f && !f.hidden && present(f).length > 0;
/* the turns shown: the name at each turn's start, the line down its rows
   and the bar, one voice as much as eight. One voice's were hidden while
   every sentence had its name (2026-11-15); with the name once a turn, the
   bar shows where the voice was heard and where music or silence is, and
   the name is there to rename. The saved files still
   name no one where there is one voice (format.rs). */
const turnsShown = (f) => spkShown(f);
const nameOf = (f, n) =>
  n === 0
    ? t("speakers.other")
    : ((f.names && f.names[n - 1]) || "").trim() ||
      t("speakers.default", { n });
/* the names a file is saved with: a lone voice's too, which format.rs
   leaves out of the text but keeps in the JSON; and none, not hidden,
   where the diarizer heard the recording and no one spoke: the JSON's
   "speakers": [], as piquito-c's and piquito-cli's */
const namesSaved = (f) =>
  spkShown(f) || (!!f && !f.hidden && !!f.diarizer) ? f.names || [] : null;
/* what the window calls its speakers without their names, Other first and
   then speaker n at n, for a saved file to say the same; the JSON's words
   are piquito-c's in every language (format.rs, name_of) */
const calledSaved = (f) =>
  Array.from({ length: 1 + Math.max(0, ...present(f)) }, (_, n) =>
    nameOf({}, n),
  );
const turnStarts = (segs, i) =>
  segs[i].speaker != null &&
  (i === 0 || segs[i - 1].speaker !== segs[i].speaker);
/* the turn starting at segment i: its segments, its speaker and its
   times; alone, segment i by itself */
function turnAt(f, i, alone = false) {
  const s = f.segments[i].speaker;
  let j = i;
  while (!alone && j + 1 < f.segments.length && f.segments[j + 1].speaker === s)
    j++;
  return {
    from: i,
    to: j,
    s,
    start: f.segments[i].start,
    end: f.segments[j].end,
  };
}
/* a turn's name, its words a whole match (data-at, data-end: app.css,
   .pk-hit) while its speaker is found (markNames) */
/* A name recognized from another transcript (voices.rs) has a small mark
   after it, where the speakers are listed, in the Speakers menu and the
   legend, and at their first turn alone: at every turn it was 183 marks in
   one transcript. The words of it are the mark's tip
   and, for a reader of the screen, part of the name (recdName). */
const isRecd = (f, n) => (f.proposed || []).includes(n);
const recd = (f, n) =>
  isRecd(f, n)
    ? `<span class="pk-recd-w" title="${esc(t("voices.recd_tip"))}">${ICON.spark}</span>`
    : "";
const recdName = (f, n) =>
  isRecd(f, n) ? t("voices.recd_name", { name: nameOf(f, n) }) : nameOf(f, n);
/* The mark's words where the keys bring the focus to a name that has it
   (Tab along the legend, the arrows along a turn's line or the Speakers
   menu): its title shows only under the mouse, so to the keys the mark
   said nothing. A bubble by the mark, inside the window, until the focus
   moves, anything scrolls, or Escape. A reader of the screen has the words
   in the name's label already (recdName), so the bubble is hidden from it. */
const markTip = document.createElement("div");
markTip.className = "pk-tip";
markTip.hidden = true;
markTip.setAttribute("aria-hidden", "true");
document.body.append(markTip);
document.addEventListener("focusin", (e) => {
  const mark = e.target.querySelector?.(".pk-recd-w");
  markTip.hidden = !mark || !e.target.matches(":focus-visible");
  if (markTip.hidden) return;
  markTip.textContent = mark.title;
  const r = mark.getBoundingClientRect(),
    w = markTip.offsetWidth,
    h = markTip.offsetHeight,
    below = r.bottom + 6 + h <= innerHeight - 8;
  markTip.style.left =
    Math.max(8, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - 8)) +
    "px";
  markTip.style.top = (below ? r.bottom + 6 : r.top - 6 - h) + "px";
});
document.addEventListener("focusout", () => (markTip.hidden = true));
addEventListener("scroll", () => (markTip.hidden = true), true);
document.addEventListener(
  "keydown",
  (e) => {
    if (e.key === "Escape") markTip.hidden = true;
  },
  true,
);
const nameBtn = (f, i) => {
  const n = f.segments[i].speaker,
    name = nameOf(f, n),
    first = isRecd(f, n) && f.segments.findIndex((g) => g.speaker === n) === i;
  return (
    `<button class="pk-speaker${n === 0 ? " is-other" : ""}" type="button" tabindex="-1" data-turn="${i}" aria-haspopup="menu" aria-expanded="false" ` +
    `aria-label="${esc(t("speakers.name_label", { name: first ? recdName(f, n) : name }))}"><span data-at data-end>${esc(name)}:</span>${first ? recd(f, n) : ""}</button>`
  );
};
/* A sentence's speaker, its mark on its turn's line: a
   click gives that sentence alone to another speaker, where the name
   gives its whole turn (a sentence inside a turn had
   nothing to click). Out of the tab order, as the names and the times
   are: the keys reach it along its line (lineKeys). */
const dotBtn = (f, i) => {
  const n = f.segments[i].speaker,
    label = esc(t("speakers.sentence_label", { name: nameOf(f, n) }));
  return `<button class="pk-sdot" type="button" tabindex="-1" data-seg="${i}" aria-haspopup="menu" aria-expanded="false" aria-label="${label}" title="${label}">${ICON.who}</button>`;
};
/* row i of the transcript */
const rowEl = (i) => $("transcript").getElementsByClassName("pk-seg")[i];

/* rows of f from row base on, with speakers shown each turn's name opening
   its first */
function rowsHtml(f, rows, base, filling) {
  const on = spkShown(f),
    many = turnsShown(f);
  // a finished transcript's marks, each before the first row that starts
  // in or after its passage (pk_marks: a gap is between two words, so most
  // fall between sentences)
  const marks = filling ? [] : f.marks || [];
  let m = 0,
    out = "";
  rows.forEach((s, k) => {
    const i = base + k;
    // a row after a mark opens its turn again, its speaker named
    let after = false;
    while (m < marks.length && marks[m].start <= s.start) {
      out += passageHtml(marks[m++]);
      after = true;
    }
    const turn = many && (after || turnStarts(f.segments, i)) ? i : -1;
    out += segHtml(s, i, filling, turn, on && s.speaker != null, many);
  });
  if (base + rows.length === f.segments.length)
    while (m < marks.length) out += passageHtml(marks[m++]);
  return out;
}

/* A passage where the model likely failed (main.rs, transcribe::Mark),
   between the rows: how much speech it wrote nothing for, or how long it
   wrote too few words or the same ones over and over, and another model to
   try there (the design's "Transcript with a marker", 2026-12-10). Not a
   row: rowEl and the search count .pk-seg alone. Its button is out of the
   tab order, as a line's are: Right reaches it along the line (lineKeys),
   where each mark had been a Tab stop of its own in the transcript's one. */
function passageHtml(k) {
  const time = clock(k.kinds.includes("gap") ? k.unheard : k.end - k.start),
    what = k.kinds.includes("gap")
      ? "mark.gap"
      : k.kinds.includes("sparse")
        ? "mark.sparse"
        : "mark.loop";
  return (
    `<div class="pk-unheard" data-t="${k.start}"><div class="pk-seg-times"><button class="pk-seg-t" type="button" tabindex="-1" ` +
    `aria-label="${esc(t("seg.play_from", { time: tc(k.start) }))}" aria-describedby="mark-${k.start}">${tc(k.start)}</button></div>` +
    `<p id="mark-${k.start}"><span class="pk-unheard-rule"></span><span>${esc(t(what, { time }))}</span>` +
    `<button class="pk-unheard-try" type="button" tabindex="-1">${esc(t("mark.try"))}</button><span class="pk-unheard-rule"></span></p></div>`
  );
}

/* what the switch is doing, if anything: "downloading" or "finding" */
let spkBusy = "";
// the transcript whose switch asked for the model: found once it is here
let spkFor = null;

/* The ready screen's switch, where the build offers a diarizer: whether a
   transcription finds the speakers too, which takes longer, as its tip
   says (one choice for every new file, and the only
   place it is made). Without the speaker model it shows off, whatever
   prefs.speakers says, and turning it on asks before downloading: so too
   for an install updated from before the model, and for a model deleted
   behind the app's back (a download is asked for, never
   begun at the first open). A transcription begun before the model is
   here goes without, as main.rs has it. */
/* what turning Speakers on without its models asks: for all of them, or
   for the one an update of the app added */
const speakersAsk = (d) =>
  t(d.need < d.bytes ? "speakers.ask_more" : "speakers.ask_about", {
    mb: num(d.need / 1e6),
    n: num(SPEAKERS),
  });
const readySpkOn = () =>
  !!prefs.speakers &&
  !!st.diarizer &&
  (st.diarizer.have || spkBusy === "downloading");
function updateReadySpk() {
  const d = st && st.diarizer,
    b = $("ready-spk");
  $("ready-spk-line").hidden = !d;
  b.setAttribute("aria-pressed", String(!!st && readySpkOn()));
  b.innerHTML = `${ICON.check}<span>${esc(t("speakers.switch"))}</span>`;
  b.title = t("ready.speakers_tip");
}
$("ready-spk").onclick = async () => {
  const on = !readySpkOn(),
    d = st.diarizer;
  if (on && d && !d.have) {
    const yes = await ask(
      t(d.need < d.bytes ? "speakers.ask_more_title" : "speakers.ask_title"),
      speakersAsk(d),
      t("speakers.download"),
      $("ready-spk"),
      { safe: true },
    );
    if (!yes) return;
    try {
      await invoke("download_diarizer");
      spkBusy = "downloading";
    } catch (err) {
      return toastErr(err);
    }
  }
  await setPref("speakers", on);
  updateReadySpk();
};

/* The header's Speakers button, where the build offers a diarizer
   (main.rs, DiarizerOffer). A touch finds the speakers or shows them;
   with them shown it opens their menu (speakersMenu), as the phones' does
   ("my intuition is to click Speakers like I'll get a
   drop-down menu"), and says so with Save as's arrow. Their names over the
   transcript, each of which finds their turns (findWho), are for one who
   asks for them in that menu: under the strip with eight names they were
   two lines of every window, and the switch a third. */
function updateSpeakers(f, review) {
  // and while a transcription runs, where turned off it stops that file's
  // speaker search at once (spkWhileRunning)
  const running = modeOf(f) === "running",
    offer = !!st.diarizer && (running || (review && f.segments.length > 0));
  const b = $("spk"),
    n = present(f).length;
  b.hidden = !offer;
  // on while names are shown or being found: on with none found yet,
  // as a transcript from before the switch has, a click finds them. While
  // a transcription runs, while it finds them or will once it is done.
  const pressed = running
      ? !!f.diarizing || !!f.findAfter
      : !f.hidden && (n > 0 || !!spkBusy),
    menu = spkMenu(f);
  if (menu) {
    b.removeAttribute("aria-pressed");
    b.setAttribute("aria-haspopup", "menu");
    b.setAttribute("aria-expanded", String(menuFor === b));
  } else {
    b.removeAttribute("aria-haspopup");
    b.removeAttribute("aria-expanded");
    b.setAttribute("aria-pressed", String(pressed));
  }
  b.setAttribute("aria-busy", String(!!spkBusy));
  b.innerHTML = `${pressed ? ICON.check : ""}<span>${esc(t("speakers.switch"))}</span>${menu ? ICON.down : ""}`;
  b.title = menu
    ? ""
    : running
      ? t(f.diarizing ? "speakers.stop" : "speakers.show")
      : t(n > 0 ? "speakers.show" : "speakers.find");
  // what a recognized name's mark means, until that was read (voicesShown)
  voicesShown(f, offer && !running && spkShown(f));
  // the names once it is done: renamed while it runs, a name would have
  // to follow the turns as they come
  const on = offer && !running && spkShown(f) && !!prefs.names;
  $("chips").hidden = !on;
  // the button is one of the header's, which Find's place is by
  placeFind();
  const chip = (x) =>
    `<button class="pk-chip" type="button" data-s="${x}" aria-pressed="${x === who}" title="${esc(t("speakers.chip_tip"))}" aria-label="${esc(t("speakers.chip_label", { name: recdName(f, x) }))}">${markHtml(x)}${esc(nameOf(f, x))}${recd(f, x)}</button>`;
  // the (i) wraps with the last name, never on a line of its own
  $("chips").innerHTML = on
    ? present(f)
        .map((x, k) =>
          n >= SPEAKERS && k === n - 1
            ? `<span class="pk-glue">${chip(x)}${limitHtml()}</span>`
            : chip(x),
        )
        .join("")
    : "";
}

/* Whether Speakers opens the menu: a finished transcript's, with its
   speakers shown */
const spkMenu = (f) =>
  modeOf(f) === "review" && !spkBusy && !f.hidden && present(f).length > 0;

/* The speakers' menu: Hide speakers; each speaker's mark and name, which
   finds where they speak as a name over the transcript does, the one found
   checked, and at the row's end a pencil for their card (openCard), where
   they are named: from a turn's name alone, naming eight speakers was
   eight hunts for a turn of each; with all 8 in use
   what the (i) after the names says; whether the names stay over the
   transcript; and Saved speakers. */
function speakersMenu(f, anchor, keys) {
  const all = present(f);
  const html =
    `<button class="pk-mi" type="button" role="menuitem" data-hide><span>${esc(t("speakers.hide"))}</span></button>` +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    all
      .map(
        (x) =>
          `<div class="pk-mi-row"><button class="pk-mi" type="button" role="menuitemradio" aria-checked="${x === who}" data-s="${x}" ` +
          `aria-label="${esc(t("speakers.chip_label", { name: recdName(f, x) }))}"><span class="pk-mi-who">${markHtml(x)}${esc(nameOf(f, x))}${recd(f, x)}</span>${x === who ? ICON.check : ""}</button>` +
          `<button class="pk-btn pk-btn-ghost pk-btn-ico pk-mi-edit" type="button" data-card="${x}" title="${esc(t("speakers.rename", { name: nameOf(f, x) }))}" aria-label="${esc(t("speakers.rename", { name: nameOf(f, x) }))}">${ICON.who}</button></div>`,
      )
      .join("") +
    (all.length >= SPEAKERS
      ? `<p class="pk-menu-note">${esc(t("speakers.limit_about", { n: num(SPEAKERS) }))}</p>`
      : "") +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    checkHtml("names", esc(t("speakers.names"))) +
    (st.voices
      ? `<div class="pk-menu-sep" aria-hidden="true"></div>` +
        `<button class="pk-mi" type="button" role="menuitem" data-voices><span>${esc(t("voices.open"))}</span></button>`
      : "");
  openMenu(anchor, keys, html, "down right", (m) => {
    m.onclick = (e) => {
      if (e.target.closest("[data-hide]")) {
        closeMenu();
        f.hidden = true;
        return spkChanged(f);
      }
      if (e.target.closest("[data-voices]")) {
        closeMenu();
        return openVoices(anchor);
      }
      const c = e.target.closest("[data-card]");
      if (c) {
        closeMenu();
        return openCard(anchor, f, Number(c.dataset.card));
      }
      const b = e.target.closest("[data-s]");
      if (!b) return;
      if (!menuStay) {
        closeMenu();
        return findWho(f, Number(b.dataset.s));
      }
      // Space: found, the keys left in the menu
      findWho(f, Number(b.dataset.s), true);
      remenu(anchor, () => speakersMenu(f, anchor, true));
    };
    m.onchange = async (e) => {
      const c = e.target.closest("[data-pref]");
      if (!c) return;
      await setPref(c.dataset.pref, c.checked);
      spkRefresh(f);
    };
  });
}

/* With every one of the diarizer's 8 speakers in use, an (i) after their
   names that says so: a recording with more voices has some of them mixed
   up, which at 12 readers of 12 chapters looked like a fault (Alice's chapter 11). Its tooltip says what it is about, a
   click the rest. */
const limitHtml = () =>
  `<button class="pk-limit" type="button" aria-haspopup="dialog" aria-expanded="false" title="${esc(t("speakers.limit", { n: num(SPEAKERS) }))}">${ICON.info}</button>`;

/* f drawn again after its speakers changed, where it shows, the reader
   left where they were (a speaker changed from a
   sentence's mark snapped the transcript back to the playhead): row, the
   one just changed, where it was on the screen if it was in sight, else
   the first row in sight; a search kept with its match, as retime keeps
   them. Names come and go, so the rows above can change height: the row
   is kept, not the pixels. */
function spkRefresh(f, row, joined) {
  if (!f || current() !== f || modeOf(f) !== "review" || viewName() !== "work")
    return;
  const place = placeOf(row),
    on = hitAt,
    was = joined ? rowTops() : null;
  // the names over the transcript first: they move it
  updateSpeakers(f, true);
  drawBar(f);
  renderTranscript(f, "review");
  showTime(f.pos);
  if (query || who) {
    runFind();
    if (on >= 0 && on < hits.length) goHit(on, false);
  }
  toPlace(f, place);
  if (joined) closeUp(was, joined);
}

/* each row in sight's top on the screen, by its time (data-t) */
function rowTops() {
  const tr = $("transcript"),
    box = tr.getBoundingClientRect(),
    tops = new Map();
  for (const el of tr.getElementsByClassName("pk-seg")) {
    const r = el.getBoundingClientRect();
    if (r.bottom < box.top) continue;
    if (r.top > box.bottom) break;
    tops.set(el.dataset.t, r.top);
  }
  return tops;
}

/* After a cut sentence joined again: the rows in sight that moved slide up
   from where they were into their places, 0.15 s as the strip's changes
   take, and the words that joined the row are lit in its speaker's tint a
   moment, to show where the text went; with less motion asked for, they
   are just there. */
function closeUp(was, joined) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const tr = $("transcript"),
    box = tr.getBoundingClientRect();
  for (const el of tr.getElementsByClassName("pk-seg")) {
    const r = el.getBoundingClientRect();
    if (r.bottom < box.top) continue;
    if (r.top > box.bottom) break;
    const top = was.get(el.dataset.t);
    if (top !== undefined && Math.abs(top - r.top) > 1)
      el.animate(
        [{ transform: `translateY(${top - r.top}px)` }, { transform: "none" }],
        {
          duration: 150,
          easing: "ease-out",
        },
      );
  }
  const el = rowEl(joined.at);
  if (!el) return;
  el.style.setProperty("--joined", `var(--speaker-${slotOf(joined.speaker)})`);
  const ws = [...el.querySelectorAll("[data-w]")].filter(
    (w) => Number(w.dataset.w) >= joined.words,
  );
  if (!ws.length) return;
  // the words and the spaces between them lit as one stretch
  const r = document.createRange(),
    lit = document.createElement("span");
  lit.className = "pk-joined";
  try {
    r.setStartBefore(ws[0]);
    r.setEndAfter(ws[ws.length - 1]);
    r.surroundContents(lit);
  } catch {
    for (const w of ws) w.classList.add("pk-joined");
  }
}

$("spk").onclick = async (e) => {
  const f = current();
  if (!f || spkBusy) return;
  if (modeOf(f) === "running") return spkWhileRunning(f);
  if (modeOf(f) !== "review") return;
  // shown: their menu, where Hide speakers is
  if (spkMenu(f)) return speakersMenu(f, e.currentTarget, !e.detail);
  closeMenu();
  // found and hidden: shown again, this transcript's alone
  if (present(f).length) {
    f.hidden = false;
    return spkChanged(f);
  }
  const d = st.diarizer;
  // none found yet, and the first time the model: asked for, then
  // downloaded, and this transcript's found once it is here (spkFor)
  if (d && !d.have) {
    const yes = await ask(
      t(d.need < d.bytes ? "speakers.ask_more_title" : "speakers.ask_title"),
      speakersAsk(d),
      t("speakers.download"),
      $("spk"),
      { safe: true },
    );
    if (!yes) return;
    try {
      await invoke("download_diarizer");
      spkBusy = "downloading";
      spkFor = f;
    } catch (e) {
      toastErr(e);
    }
    return spkRefresh(f);
  }
  // its speakers from its recording, which takes seconds, not a
  // transcription again
  findSpeakers(f);
};

/* The switch while f is transcribed (one who knows a
   recording has one voice can have it go at the transcription's speed).
   Off, its speaker search stops at the next chunk and what it found goes,
   so that its transcript is one without speakers (main.rs, quiet); on,
   they are found from the recording once it is done, as for a transcript
   from before (finished), the model downloaded first where it isn't here.
   This file's alone: the next one goes by the ready screen's switch. */
async function spkWhileRunning(f) {
  closeMenu();
  if (f.diarizing || f.findAfter) {
    f.findAfter = false;
    if (f.diarizing) {
      f.diarizing = false;
      f.quiet = true;
      invoke("quiet", { id: f.id }).catch(() => {});
      for (const s of f.segments) s.speaker = null;
    }
  } else {
    const d = st.diarizer;
    if (d && !d.have) {
      const yes = await ask(
        t(d.need < d.bytes ? "speakers.ask_more_title" : "speakers.ask_title"),
        speakersAsk(d),
        t("speakers.download"),
        $("spk"),
        { safe: true },
      );
      if (!yes || modeOf(f) !== "running") return;
      try {
        await invoke("download_diarizer");
        spkBusy = "downloading";
        spkFor = f;
      } catch (e) {
        return toastErr(e);
      }
    }
    f.findAfter = true;
  }
  if (current() !== f || modeOf(f) !== "running") return;
  updateSpeakers(f, false);
  drawBar(f);
  renderTranscript(f, "running");
}

async function diarizerDownload(s) {
  // the setup's, after the first model (speakersNext): its screen until it
  // ends; a problem leaves it to the switch, the speech model ready
  if (dl && dl.speakers) {
    if (s.step === "done" || s.step === "cancelled" || s.problem) {
      dl = null;
      setupKey = "";
      await refresh().catch(toastErr);
      if (s.step === "done") toast(t("speakers.ready"));
      else if (s.problem) toastErr(s.problem);
      return;
    }
    dl = {
      ...s,
      speakers: true,
      after: dl.after,
      speed: s.speed || (s.step === "downloading" ? dl.speed : 0),
    };
    if (viewName() === "setup") renderSetup();
    return;
  }
  const f = current();
  if (s.step === "done") {
    spkBusy = "";
    await refresh().catch(toastErr);
    if (!$("manage").hidden) renderManage();
    toast(t("speakers.ready"));
    const asked = spkFor;
    spkFor = null;
    updateReadySpk();
    if (f && f === asked && modeOf(f) === "review" && !present(f).length) {
      f.findAfter = false;
      return findSpeakers(f);
    }
    return spkRefresh(f);
  }
  if (s.step === "cancelled" || s.problem) {
    spkBusy = "";
    // what it kept, for Manage models
    await refresh().catch(toastErr);
    if (!$("manage").hidden) renderManage();
    if (s.problem) toastErr(s.problem);
    spkFor = null;
    updateReadySpk();
    return spkRefresh(f);
  }
  spkBusy = "downloading";
  if (s.total)
    toast(t("speakers.downloading", { pct: percent(s.got / s.total) }));
  if (f && current() === f && viewName() === "work")
    updateSpeakers(f, modeOf(f) === "review");
}

/* Who said what in f, a transcript from the recent list without them: the
   diarizer over its recording (main.rs, find_speakers) */
async function findSpeakers(f) {
  if (!f.recentId || spkBusy) return spkRefresh(f);
  spkBusy = "finding";
  manageRunning();
  if (playId === f.id) pausePlayback();
  // the bar's stretches as the diarizer hears them: those ended, and those
  // going where it has got to (main.rs, Finding)
  f.finding = { done: 0, closed: [], open: [] };
  updateSpeakers(f, true);
  showFinding(f);
  try {
    const r = await invoke("find_speakers", { id: f.recentId });
    Object.assign(f, {
      segments: r.segments,
      stretches: r.stretches,
      diarizer: r.diarizer || "",
      made: r.made || null,
      names: r.names || [],
      hidden: false,
    });
  } catch (e) {
    toastErr(e);
  }
  f.finding = null;
  spkBusy = "";
  manageRunning();
  showFinding(f);
  spkRefresh(f);
}

/* How far the find has got (main.rs, Finding), a whole percent at a time,
   and the bar's stretches since the last */
/* ------------------------------------------------------------ voices -- */

/* Speakers recognized across recordings (main.rs, voices.rs; PKT-48): a
   speaker named in one transcript is saved with their voice, and given
   their name in the next where they speak, with a small mark by it
   (recd). Nothing is asked first and nothing confirmed after (with 24 podcasts: the question at the first rename read as
   "the Legal Department wants me to agree to something", and the line of
   Not and Keep under every transcript as "ceremonial"): a name that is
   wrong is renamed, as any name is, and that is the correction. Turned off
   in Saved speakers, where the people are. How a voice is matched is the
   engine's, and no word here names it. */

async function voicesLoad() {
  if (!st || !st.voices) return null;
  try {
    return await invoke("voices_list");
  } catch (e) {
    return null;
  }
}

/* the transcripts whose speakers are being recognized among the saved
   people (main.rs, hear_voices): seconds after a transcript is shown, said
   beside its time ("the app just appears hung") */
const recognizing = new Map(); // recent id → whether saved voices are updating
listen("voices_hearing", (e) => {
  const r = e.payload;
  if (r.on) recognizing.set(r.recent, !!r.updating);
  else recognizing.delete(r.recent);
  const f = current();
  if (f && f.recentId === r.recent) showRecognizing(f);
});

/* f's strip in review: the pace's place says its speakers are being
   recognized, while they are */
function showRecognizing(f) {
  if (
    current() !== f ||
    viewName() !== "work" ||
    modeOf(f) !== "review" ||
    f.finding
  )
    return;
  const on = recognizing.has(f.recentId);
  $("pace").hidden = !on;
  if (on)
    // whole in its tooltip, where a narrow window cuts it short (app.css)
    $("pace").textContent = $("pace").title = t(
      recognizing.get(f.recentId) ? "voices.updating" : "voices.recognizing",
    );
}

/* names that changed elsewhere: a person recognized, renamed or forgotten
   in a transcript (main.rs, "voices") */
listen("voices", (e) => {
  const r = e.payload;
  for (const f of files.filter((x) => x.recentId === r.recent)) {
    f.names = r.names;
    f.proposed = r.proposed;
    joinRecognizedIn(f);
    if (current() === f) spkRefresh(f);
  }
  if (!$("voices").hidden) renderVoices();
});

/* Under the strip, the first time a transcript has a recognized name:
   what the mark means and where the people are, until Got it, once
   (prefs.recognized_seen). */
function voicesShown(f, on) {
  const el = $("recognized"),
    show = on && !prefs.recognized_seen && present(f).some((x) => isRecd(f, x));
  el.hidden = !show;
  el.innerHTML = show
    ? `<span class="pk-small pk-recd-line">${ICON.spark}<span>${esc(t("voices.recd_line"))}</span></span>` +
      `<button class="pk-btn pk-btn-ghost pk-rec-btn" type="button" data-open-voices>${esc(t("voices.open"))}</button>` +
      `<button class="pk-btn pk-btn-ghost pk-rec-btn" type="button" data-seen>${esc(t("voices.got_it"))}</button>`
    : "";
}

$("recognized").onclick = (e) => {
  if (e.target.closest("[data-open-voices]")) return openVoices($("spk"));
  if (!e.target.closest("[data-seen]")) return;
  setPref("recognized_seen", true);
  $("recognized").hidden = true;
  $("recognized").innerHTML = "";
  $("spk").focus({ preventScroll: true });
};

/* Names like the one being typed, for a name field: those that begin with
   it, then those with a later word that does; a few, and none before a
   letter is typed, so that a field is a field and not a list (of a card that listed everyone at once: "everything looks
   like peers"). */
function namesLike(typed, list, max = 4) {
  const q = typed.trim().toLowerCase();
  if (!q) return [];
  const begins = [],
    word = [];
  for (const c of list) {
    const k = c.name.toLowerCase();
    if (k === q) continue;
    if (k.startsWith(q)) begins.push(c);
    else if (k.split(/\s+/).some((w) => w.startsWith(q))) word.push(c);
  }
  return [...begins, ...word].slice(0, max);
}

/* Saved speakers: what it is for; the people by name, each with Play, the
   transcripts they speak in, and a menu (Rename, Voices, Forget); a search
   once they are more than a glance; at the foot whether speakers are
   recognized at all, and Forget all. A person's Voices are the ways they
   were heard, each with the recording it came from and Remove. A sheet as
   Manage models is. Before, a row a clip, the unnamed ones among them
   under "Others", and more words on a clip's file than on its person
   ("what is anyone meant to do with the unnamed
   ones"). */
let voicesFrom = null,
  voicesRenaming = "", // the person whose name is a field
  voicesFor = "", // the person whose voices are listed
  voicesQuery = "",
  clip = null; // the voice playing: { id, audio }

async function openVoices(from) {
  if (!st || !st.voices || !$("voices").hidden) return;
  voicesFrom = from;
  $("voices").hidden = false;
  await renderVoices();
  const b = $("voices-body").querySelector("button:not([disabled]), input");
  (b || $("voices-close")).focus({ preventScroll: true });
}

/* false if it was not open */
function closeVoices() {
  if ($("voices").hidden) return false;
  $("voices").hidden = true;
  stopClip();
  voicesRenaming = voicesFor = voicesQuery = "";
  if (voicesFrom && voicesFrom.isConnected)
    voicesFrom.focus({ preventScroll: true });
  voicesFrom = null;
  return true;
}

function stopClip() {
  if (!clip) return;
  clip.audio.pause();
  clip = null;
}

const playBtn = (id, name, on, about = "") => {
  const playing = clip && clip.id === id;
  return (
    `<button class="pk-btn pk-btn-ghost pk-btn-ico" type="button" data-play="${id}"${on ? "" : " disabled"} ` +
    `aria-label="${esc(t(playing ? "voices.pause" : "voices.play", { name }))}"${about ? ` aria-describedby="${about}"` : ""}>${playing ? ICON.pause : ICON.play}</button>`
  );
};

/* the people */
function peopleHtml(v) {
  const row = (p) => {
    const id = `voice-${p.id}`,
      first = p.voices[0];
    const text =
      voicesRenaming === p.id
        ? `<input class="pk-field" type="text" data-field="${p.id}" value="${esc(p.name)}" aria-label="${esc(t("speakers.name"))}" autocomplete="off" spellcheck="false">` +
          `<small class="pk-small pk-voices-hint" data-hint></small><div class="pk-card-sugg" data-sugg></div>`
        : `<span class="pk-ui" id="${id}">${esc(p.name)}</span>` +
          (p.transcripts
            ? `<small class="pk-small">${esc(t("voices.in", { n: p.transcripts }))}</small>`
            : "");
    return (
      `<li data-name="${esc(p.name.toLowerCase())}"${voicesRenaming === p.id ? ' class="is-renaming"' : ""}>${playBtn(first.id, p.name, first.audio)}` +
      `<div class="pk-kept-text">${text}</div>` +
      `<button class="pk-btn pk-btn-ghost pk-btn-ico" type="button" data-more="${p.id}" aria-haspopup="menu" aria-expanded="false" ` +
      `title="${esc(t("voices.more", { name: p.name }))}" aria-label="${esc(t("voices.more", { name: p.name }))}">${ICON.dots}</button></li>`
    );
  };
  return (
    `<p class="pk-small pk-voices-intro">${esc(t("voices.intro"))}</p>` +
    (v.people.length
      ? ""
      : `<p class="pk-small">${esc(t("voices.none"))}</p>`) +
    (v.people.length > 6
      ? `<input class="pk-field pk-voices-search" type="search" data-search value="${esc(voicesQuery)}" placeholder="${esc(t("voices.search"))}" aria-label="${esc(t("voices.search"))}" autocomplete="off" spellcheck="false">`
      : "") +
    (v.people.length
      ? `<ul class="pk-kept pk-voices">${v.people.map(row).join("")}</ul>`
      : "")
  );
}

/* under the people: whether speakers are recognized, and Forget all */
function voicesFootHtml(v) {
  return (
    `<label class="pk-check"><input type="checkbox" data-voices-on${v.on ? " checked" : ""}><span>${esc(t("voices.toggle"))}</span></label>` +
    (v.people.length
      ? `<button class="pk-btn pk-btn-ghost" type="button" data-forget-all>${esc(t("voices.delete_all"))}</button>`
      : "")
  );
}

/* the width the list's scrollbar takes from it, for app.css to give back
   (as the recent list's): Windows' takes 15 px, and the rows' right edge
   stood 39 px from the sheet's where their left is 24 (Peter's 9950X,
   2026-12-04) */
function voicesGutter() {
  const b = $("voices-body");
  b.style.setProperty("--sb", `${b.offsetWidth - b.clientWidth}px`);
}
new ResizeObserver(voicesGutter).observe($("voices-body"));

/* one person's voices */
function voicesOfHtml(p) {
  const row = (s) => {
    const id = `voice-${s.id}`;
    return (
      `<li>${playBtn(s.id, p.name, s.audio, id)}` +
      `<div class="pk-kept-text"><span class="pk-ui" id="${id}">${esc(s.file ? t("voices.from", { file: s.file }) : t("voices.from_gone"))}</span></div>` +
      `<button class="pk-btn" type="button" data-remove="${s.id}" aria-describedby="${id}"${p.voices.length > 1 ? "" : " disabled"}>${esc(t("voices.remove"))}</button></li>`
    );
  };
  return (
    `<button class="pk-btn pk-btn-ghost pk-voices-back" type="button" data-back>${ICON.back}<span>${esc(t("voices.back"))}</span></button>` +
    `<h3 class="pk-ui pk-voices-who">${esc(p.name)}</h3>` +
    `<p class="pk-small pk-voices-intro">${esc(t("voices.of_about", { name: p.name }))}</p>` +
    `<ul class="pk-kept pk-voices">${p.voices.map(row).join("")}</ul>`
  );
}

async function renderVoices() {
  const v = await voicesLoad();
  if (!v) return;
  const p = voicesFor && v.people.find((x) => x.id === voicesFor);
  if (!p) voicesFor = "";
  const body = $("voices-body"),
    foot = $("voices-foot");
  body.innerHTML = p ? voicesOfHtml(p) : peopleHtml(v);
  foot.hidden = !!p;
  foot.innerHTML = p ? "" : voicesFootHtml(v);
  voicesGutter();
  if (p) return;
  if (voicesQuery) voicesFilter(voicesQuery);
  const field = body.querySelector("[data-field]");
  if (!field) return;
  // to another person's name the two are one, which the field says first
  const others = v.people.filter((x) => x.id !== field.dataset.field);
  field.oninput = () => {
    const typed = field.value.trim().toLowerCase(),
      o = others.find((x) => x.name.toLowerCase() === typed);
    body.querySelector("[data-hint]").textContent = o
      ? t("voices.merges", { name: o.name })
      : "";
    body.querySelector("[data-sugg]").innerHTML = namesLike(field.value, others)
      .map(
        (c) =>
          `<button class="pk-mi" type="button" data-pick="${esc(c.name)}"><span>${esc(c.name)}</span></button>`,
      )
      .join("");
  };
  field.focus({ preventScroll: true });
  field.select();
}

function voicesFilter(q) {
  q = q.trim().toLowerCase();
  for (const li of $("voices-body").querySelectorAll("li[data-name]"))
    li.hidden = !!q && !li.dataset.name.includes(q);
}

/* a person's menu */
function voiceMore(b, p) {
  const html =
    `<button class="pk-mi" type="button" role="menuitem" data-do="rename"><span>${esc(t("voices.rename"))}</span></button>` +
    `<button class="pk-mi" type="button" role="menuitem" data-do="voices"><span>${esc(t("voices.voices"))}</span></button>` +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    `<button class="pk-mi" type="button" role="menuitem" data-do="forget"><span>${esc(t("voices.forget"))}</span></button>`;
  openMenu(b, true, html, "down right", (m) => {
    m.onclick = async (e) => {
      const d = e.target.closest("[data-do]");
      if (!d) return;
      closeMenu();
      if (d.dataset.do === "rename") voicesRenaming = p.id;
      else if (d.dataset.do === "voices") voicesFor = p.id;
      else {
        const yes = await ask(
          t("voices.delete_title", { name: p.name }),
          t("voices.delete_text"),
          t("voices.forget"),
          b,
        );
        if (!yes) return;
        if (p.voices.some((s) => clip && clip.id === s.id)) stopClip();
        await invoke("voice_delete", { person: p.id }).catch(toastErr);
      }
      await renderVoices();
      if (d.dataset.do === "voices")
        $("voices-body")
          .querySelector("[data-back]")
          .focus({ preventScroll: true });
    };
  });
}

async function voicesDo(e) {
  const b = e.target.closest("button");
  if (!b || b.disabled) return;
  try {
    if (b.dataset.play) return playClip(b.dataset.play);
    if (b.dataset.pick !== undefined) {
      // a name like the one typed: the field's, for Enter to give
      const field = $("voices-body").querySelector("[data-field]");
      field.value = b.dataset.pick;
      field.oninput();
      return field.focus({ preventScroll: true });
    }
    if (b.dataset.back !== undefined) {
      voicesFor = "";
      return renderVoices();
    }
    const v = await voicesLoad();
    if (!v) return;
    if (b.dataset.more) {
      const p = v.people.find((x) => x.id === b.dataset.more);
      return p && voiceMore(b, p);
    }
    if (b.dataset.remove) {
      if (clip && clip.id === b.dataset.remove) stopClip();
      await invoke("voice_remove", {
        person: voicesFor,
        voice: b.dataset.remove,
      });
      return renderVoices();
    }
    if (b.dataset.forgetAll !== undefined) {
      const yes = await ask(
        t("voices.delete_all_title"),
        t("voices.delete_all_text"),
        t("voices.delete_all"),
        b,
      );
      if (!yes) return;
      stopClip();
      await invoke("voices_delete_all");
      for (const f of files) f.proposed = [];
      const f = current();
      if (f) spkRefresh(f);
      return renderVoices();
    }
  } catch (err) {
    toastErr(err);
  }
}

async function playClip(id) {
  if (clip && clip.id === id) {
    stopClip();
    return renderVoices();
  }
  stopClip();
  try {
    const audio = await clipAudio(await invoke("voice_audio", { voice: id }));
    clip = { id, audio };
    audio.onended = () => {
      if (clip && clip.audio === audio) {
        clip = null;
        renderVoices();
      }
    };
    await audio.play();
  } catch (e) {
    clip = null;
    toastErr(e);
  }
  renderVoices();
}

/* a clip of the audio cache's (main.rs, clip_to_play), to play */
async function clipAudio(path) {
  return new Audio(
    isLinux()
      ? await invoke("audio_url", { path })
      : T.core.convertFileSrc(path),
  );
}

$("voices-body").onclick = $("voices-foot").onclick = voicesDo;
$("voices-foot").onchange = async (e) => {
  const c = e.target.closest("[data-voices-on]");
  if (!c) return;
  await invoke("voices_on", { on: c.checked }).catch(toastErr);
  renderVoices();
};
$("voices-body").oninput = (e) => {
  const q = e.target.closest("[data-search]");
  if (!q) return;
  voicesQuery = q.value;
  voicesFilter(voicesQuery);
};
$("voices-body").onkeydown = async (e) => {
  const field = e.target.closest("[data-field]");
  if (!field) return;
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    voicesRenaming = "";
    return renderVoices();
  }
  if (e.key !== "Enter") return;
  e.preventDefault();
  const name = field.value.trim();
  voicesRenaming = "";
  if (name)
    await invoke("voice_rename", { person: field.dataset.field, name }).catch(
      toastErr,
    );
  renderVoices();
};
$("voices-close").onclick = () => closeVoices();
/* the keyboard stays in it, as in Manage models */
$("voices").addEventListener("keydown", (e) => holdTab($("voices"), e));
$("voices").addEventListener("click", (e) => {
  if (e.target === $("voices")) closeVoices();
});

listen("finding", (e) => {
  const { recent, done, closed, open, again } = e.payload,
    f = files.find((x) => x.recentId === recent && x.finding);
  if (!f) return;
  const g = f.finding;
  // the pace from the first, after the recording was read
  if (g.t0 == null) Object.assign(g, { t0: performance.now(), d0: done });
  g.done = done;
  // the bar started over (a voice held late, transcribe.rs, SoFar): these
  // are all of its stretches
  if (again) g.closed = [];
  g.closed.push(...closed);
  g.open = open;
  showFinding(f);
});

/* f's strip while its speakers are found, as while it was transcribed (a 3-hour file showed nothing once the toast had gone): the
   meter in play's place, the waveform filling as the diarizer hears the
   recording, and what is happening under it, with the time it has left in
   the meter's tooltip, and the speaker bar over it filling in as the
   diarizer tells them apart. Then play, the time and the
   volume again, and the playhead where it was. */
function showFinding(f) {
  if (current() !== f || viewName() !== "work" || modeOf(f) !== "review")
    return;
  const g = f.finding,
    wave = $("wave");
  drawBar(f);
  $("transport").hidden = $("time").hidden = $("vol-box").hidden = !!g;
  $("prog").hidden = $("pace").hidden = !g;
  $("wavebtn").disabled = !!g || !playable(f);
  if (!g) {
    for (const a of [
      "role",
      "aria-label",
      "aria-valuemin",
      "aria-valuemax",
      "aria-valuenow",
    ])
      wave.removeAttribute(a);
    $("wavebtn").setAttribute("aria-label", t("wave.jump"));
    showRecognizing(f);
    return showTime(f.pos);
  }
  $("pct").textContent = `${percent(g.done)}%`;
  $("prog").style.setProperty("--done", `${g.done * 100}%`);
  const took = g.t0 == null ? 0 : (performance.now() - g.t0) / 1000,
    rate = took > 0 ? (g.done - g.d0) / took : 0;
  $("prog").title =
    rate > 0 && g.done - g.d0 >= 0.02 ? timeLeft((1 - g.done) / rate) : "";
  $("pace").textContent = t("speakers.finding");
  $("wavebtn").removeAttribute("aria-label");
  wave.setAttribute("role", "progressbar");
  wave.setAttribute("aria-label", t("speakers.finding"));
  wave.setAttribute("aria-valuemin", "0");
  wave.setAttribute("aria-valuemax", "100");
  wave.setAttribute("aria-valuenow", percent(g.done));
  setHead(wave, g.done);
}

/* A change to f's speakers: made, drawn with row, the one changed, where
   it was (spkRefresh), kept on the recent list, and undone from its toast
   where it says what it did. A change that puts a cut sentence back
   together (rejoin) returns what it joined: the joined row is the one kept
   in place, the rows under it close up, and the words that joined it are
   lit a moment. Undo puts back the sentences as they were, cut. */
function edit(f, change, said, row) {
  const before = {
    segments: f.segments.map((s) => ({ ...s })),
    names: [...f.names],
    stretches: f.stretches,
  };
  const joined = change();
  spkChanged(f, joined ? rowEl(joined.at) || row : row, joined);
  if (said)
    toast(said, {
      undo: () => {
        f.segments = before.segments;
        f.names = before.names;
        f.stretches = before.stretches;
        spkChanged(f);
      },
    });
}

function spkChanged(f, row, joined) {
  spkRefresh(f, row, joined);
  if (f.recentId)
    invoke("set_speakers", {
      id: f.recentId,
      segments: f.segments,
      names: f.names,
      stretches: f.stretches,
      hidden: !!f.hidden,
    }).catch(toastErr);
}

/* A sentence a change of speaker cut, put back together once the change is
   undone in effect: where a sentence has no end of its
   own (. ? ! or …, or another script's, as Japanese's 。, a closing quote or
   bracket after it: libpiquito's sentences.c) and the next is now
   the same speaker's, the two are one again, and on along as many as follow,
   up to the 30 s libpiquito's pk_sentences holds a sentence to. Only around
   rows from to to, the ones just changed: elsewhere a cut without an end is
   pk_sentences' own. The row the others joined and how many words it had,
   or null where nothing joined. In four podcasts (2 h) the 8 such cuts
   joined into sentences of 1.4 to 15.9 s. */
const ENDS = /[.?!…。．？！؟۔։]["”’')\]»›」』〉》】〕）］｝]*$/;
function rejoin(f, from, to) {
  const segs = f.segments;
  let joined = null,
    k = Math.max(0, from - 1),
    last = Math.min(segs.length - 1, to + 1);
  while (k < last) {
    const a = segs[k],
      b = segs[k + 1];
    if (
      a.speaker != null &&
      a.speaker === b.speaker &&
      !ENDS.test(a.text.trim()) &&
      b.end - a.start <= 30
    ) {
      if (!joined || joined.at !== k)
        joined = { at: k, words: (a.words || []).length, speaker: a.speaker };
      segs.splice(k, 2, {
        ...a,
        end: b.end,
        // no space in Japanese or Chinese (transcribe.rs, Word's glued)
        text: a.text + ((b.words || [])[0]?.glued ? "" : " ") + b.text,
        words: (a.words || []).concat(b.words || []),
      });
      last--;
    } else k++;
  }
  return joined;
}

/* a name for speaker n, the names before it kept as they are */
function setName(f, n, name) {
  while (f.names.length < n) f.names.push("");
  f.names[n - 1] = name;
}

/* the stretches of speaker from between a and b given to speaker to */
function moveStretches(list, from, to, a, b) {
  const out = [];
  for (const g of list) {
    if (g.speaker !== from || g.end <= a || g.start >= b) {
      out.push(g);
      continue;
    }
    if (g.start < a) out.push({ ...g, end: a });
    out.push({
      start: Math.max(g.start, a),
      end: Math.min(g.end, b),
      speaker: to,
    });
    if (g.end > b) out.push({ ...g, start: b });
  }
  return out;
}

/* Who's speaking, for the turn whose name was clicked, or the sentence
   whose mark was (dotBtn): the speakers as radio buttons, then Rename and
   New speaker. New speaker is for a voice
   the model merged into someone else's: the lowest number not in use, so
   that no two share a color, and none past eight. Space on a speaker
   gives them the turn at once and leaves the menu open (WAI-ARIA's menu
   pattern), Enter gives it and closes it: each choice made from the
   transcript as the menu found it, so that Space on the first speaker
   gives the turn back, as a joined sentence or a merged turn could not
   be undone by giving it again. */
function openWho(btn) {
  const f = current();
  if (!f || modeOf(f) !== "review") return;
  const u =
      btn.dataset.seg !== undefined
        ? turnAt(f, Number(btn.dataset.seg), true)
        : turnAt(f, Number(btn.dataset.turn)),
    all = present(f),
    // Other, last: where the turn is theirs, and where giving it to them
    // leaves a speaker (with none the transcript shows no speakers)
    other =
      u.s === 0 ||
      f.segments.some((g, k) => g.speaker > 0 && (k < u.from || k > u.to)),
    found = {
      segments: f.segments.map((g) => ({ ...g })),
      names: [...f.names],
      stretches: f.stretches,
    };
  let now = u.s,
    anchor = btn;
  // the radio, then the speaker's mark and name in a row of their own,
  // each centred on the line, the mark on the radio's middle (app.css,
  // .pk-rn)
  const radio = (x) =>
    `<button class="pk-radio" type="button" role="menuitemradio" aria-checked="${x === now}" data-to="${x}"><span class="pk-dot"></span><span class="pk-rn">${markHtml(x)}<span>${esc(nameOf(f, x))}</span></span></button>`;
  const html = () =>
    `<div class="pk-pop-head">${esc(t("speakers.who"))}</div><div class="pk-pop-sub">${esc(tc(u.start))}–${esc(tc(u.end))}</div>` +
    all.map(radio).join("") +
    (other ? radio(0) : "") +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    (now === 0
      ? ""
      : `<button class="pk-mi" type="button" role="menuitem" data-rename="1"><span>${esc(t("speakers.rename", { name: nameOf(f, now) }))}</span></button>`) +
    `<button class="pk-mi" type="button" role="menuitem" data-new="1"${all.length >= SPEAKERS ? " disabled" : ""}><span>${esc(t("speakers.new"))}</span></button>`;
  // the turn's row now, by its time: a change draws the transcript again
  const rowNow = () => rowEl(at(f.segments, u.start));
  openMenu(btn, true, html(), "down who", (m) => {
    m.setAttribute("aria-label", t("speakers.who"));
    m.onclick = (e) => {
      const r = e.target.closest(".pk-radio, [data-new]");
      if (r && !r.disabled) {
        const fresh = !!r.dataset.new,
          stay = menuStay && !fresh,
          to = fresh
            ? [1, 2, 3, 4, 5, 6, 7, 8].find((n) => !all.includes(n))
            : Number(r.dataset.to);
        if (!stay) closeMenu();
        if (to === now) return;
        const row = rowNow();
        if (now !== u.s) {
          f.segments = found.segments.map((g) => ({ ...g }));
          f.names = [...found.names];
          f.stretches = found.stretches;
        }
        now = to;
        if (to === u.s) spkChanged(f, row);
        else
          edit(
            f,
            () => {
              if (fresh) setName(f, to, "");
              for (let k = u.from; k <= u.to; k++) f.segments[k].speaker = to;
              f.stretches = moveStretches(f.stretches, u.s, to, u.start, u.end);
              return rejoin(f, u.from, u.to);
            },
            t("speakers.moved", { name: nameOf(f, to) }),
            row,
          );
        if (!stay) return;
        // still open, beside the turn's line drawn again: its name where
        // the turn still starts there, else its sentence's mark
        const line = rowNow(),
          kind = btn.classList.contains("pk-sdot") ? ".pk-sdot" : ".pk-speaker",
          next =
            line &&
            (line.querySelector(kind) ||
              line.querySelector(".pk-sdot, .pk-speaker, .pk-seg-t"));
        if (next && menuFor === anchor) {
          anchor = next;
          menuFor = next;
          next.setAttribute("aria-expanded", "true");
        }
        m.innerHTML = html();
        placeMenu();
        m.querySelector(`.pk-radio[data-to="${to}"]`)?.focus({
          preventScroll: true,
        });
        return;
      }
      if (e.target.closest("[data-rename]")) renameIn($("menu"), f, now);
    };
  });
  const on = $("menu").querySelector('.pk-radio[aria-checked="true"]');
  if (on) on.focus({ preventScroll: true });
}

/* the speaker already called v, other than s: renaming s to it joins them */
const joinee = (f, s, v) =>
  present(f).find(
    (x) => x !== s && nameOf(f, x).toLowerCase() === v.trim().toLowerCase(),
  );

/* The speaker's card, in the menu that asked for it: a turn's Rename, and
   the Speakers menu's pencil (openCard). It does one thing, name this
   speaker: Play, their clip from this transcript, to hear who it is, and
   the name. Names like the one typed come up under it, this transcript's
   other speakers, whom the name joins, before the saved people; nothing
   else stands in it (of a first card that had the
   people listed, Find and Not as well: "it is doing a lot of stuff at
   once", "everything looks like peers"). An emptied name is "Speaker n"
   again and, where the name was recognized, not that person (voices.rs,
   renamed_one). */
let cardAudio = null;
function openCard(anchor, f, s) {
  openMenu(anchor, false, "", "down right who", (m) => renameIn(m, f, s));
}
function renameIn(m, f, s) {
  const name = nameOf(f, s),
    given = ((f.names && f.names[s - 1]) || "").trim();
  m.setAttribute("role", "dialog");
  m.setAttribute("aria-label", t("speakers.rename_title", { name }));
  m.classList.add("is-who");
  m.innerHTML =
    `<div class="pk-pop-head pk-card-head">${markHtml(s)}<span>${esc(t("speakers.card_title"))}</span></div>` +
    `<div class="pk-card-row"><button class="pk-btn pk-btn-ghost pk-btn-ico" type="button" data-hear hidden ` +
    `title="${esc(t("voices.play", { name }))}" aria-label="${esc(t("voices.play", { name }))}">${ICON.play}</button>` +
    `<input class="pk-field" type="text" value="${esc(name)}" aria-label="${esc(t("speakers.name"))}" autocomplete="off" spellcheck="false"></div>` +
    `<div class="pk-pop-sub is-words" data-says></div>` +
    `<div class="pk-card-sugg" data-sugg></div>`;
  const field = m.querySelector("input"),
    hear = m.querySelector("[data-hear]");
  // who it could be: the transcript's other named speakers, then the
  // saved people, each name once
  const here = present(f)
    .filter((x) => x !== s && ((f.names && f.names[x - 1]) || "").trim())
    .map((x) => ({ name: nameOf(f, x), here: x }));
  let saved = [];
  const list = () => {
    const v = field.value.trim(),
      o = joinee(f, s, v),
      seen = new Set();
    m.querySelector("[data-says]").textContent = o
      ? t("speakers.joins", { name: nameOf(f, o) })
      : !v && given
        ? t("speakers.unnames", { name: t("speakers.default", { n: s }) })
        : "";
    const all = [...here, ...saved].filter((c) => {
      const k = c.name.toLowerCase();
      return !seen.has(k) && !!seen.add(k);
    });
    // not for the name that stands there when the card opens
    m.querySelector("[data-sugg]").innerHTML = (
      v === name ? [] : namesLike(v, all)
    )
      .map(
        (c) =>
          `<button class="pk-mi" type="button" data-pick="${esc(c.name)}"><span class="pk-mi-who">${c.here ? markHtml(c.here) : ""}${esc(c.name)}</span>` +
          `${c.here ? `<small>${esc(t("speakers.same_here"))}</small>` : ""}</button>`,
      )
      .join("");
    placeMenu();
  };
  voicesLoad().then((v) => {
    if (!v || !v.on || !field.isConnected) return;
    saved = v.people.map((p) => ({ name: p.name }));
    list();
  });
  // Play, where their clip was kept (main.rs, hear_voices)
  if (st.voices && f.recentId)
    invoke("voices_heard", { id: f.recentId })
      .then((heard) => {
        if (hear.isConnected) hear.hidden = !heard.includes(s);
      })
      .catch(() => {});
  field.oninput = list;
  field.onkeydown = (e) => {
    if (e.key !== "Enter") return;
    e.preventDefault();
    const v = field.value.trim();
    closeMenu();
    rename(f, s, v);
  };
  m.onclick = async (e) => {
    const p = e.target.closest("[data-pick]");
    if (p) {
      closeMenu();
      return rename(f, s, p.dataset.pick);
    }
    if (!e.target.closest("[data-hear]")) return;
    const playing = (on) => {
      hear.innerHTML = on ? ICON.pause : ICON.play;
      const label = t(on ? "voices.pause" : "voices.play", { name });
      hear.title = label;
      hear.setAttribute("aria-label", label);
    };
    if (cardAudio) {
      cardAudio.pause();
      cardAudio = null;
      return playing(false);
    }
    try {
      const a = await clipAudio(
        await invoke("voice_heard_audio", { id: f.recentId, n: s }),
      );
      if (!hear.isConnected) return;
      cardAudio = a;
      playing(true);
      a.onended = () => {
        if (cardAudio !== a) return;
        cardAudio = null;
        if (hear.isConnected) playing(false);
      };
      await a.play();
    } catch (err) {
      cardAudio = null;
      playing(false);
      toastErr(err);
    }
  };
  placeMenu();
  field.focus({ preventScroll: true });
  field.select();
}

/* speaker s named v by hand; "" takes their name away */
function rename(f, s, v) {
  const given = ((f.names && f.names[s - 1]) || "").trim();
  if (!v && !given) return;
  const other = v ? joinee(f, s, v) : 0;
  // their name as it stands, and no one else's here: nothing to do. Two
  // speakers of one name are joined by it (the card says so)
  if (!other && v === nameOf(f, s)) return;
  // the name is theirs by hand now, or no one's: not a recognized one
  f.proposed = (f.proposed || []).filter((x) => x !== s);
  if (!other) return edit(f, () => nameAll(f, s, v), "");
  edit(
    f,
    () => {
      // the other's name is theirs too, by hand: the saved person of that
      // name is told this voice is them (main.rs, set_speakers), where a
      // join alone, which changes no name, told no one
      setName(f, s, ((f.names && f.names[other - 1]) || "").trim());
      joinInto(f, s, other);
    },
    t("speakers.joined", { name: nameOf(f, other) }),
  );
}

/* Speaker s's turns given to speaker other: the two are one. */
function joinInto(f, s, other) {
  let first = -1,
    last = -1;
  f.segments.forEach((seg, k) => {
    if (seg.speaker !== s) return;
    seg.speaker = other;
    if (first < 0) first = k;
    last = k;
  });
  f.stretches = f.stretches.map((g) =>
    g.speaker === s ? { ...g, speaker: other } : g,
  );
  // no row of the screen's to keep: the reader's first in sight stays
  if (first >= 0) rejoin(f, first, last);
}

/* Speaker s named v, and with them the speakers joined into them: those
   with no turn left here who had s's name (rename, joinRecognized). Told
   apart again, they would be a saved person's voice under a name the
   transcript no longer has. */
function nameAll(f, s, v) {
  const old = ((f.names && f.names[s - 1]) || "").trim().toLowerCase(),
    here = present(f);
  setName(f, s, v);
  if (!old) return;
  f.names.forEach((x, k) => {
    if (!here.includes(k + 1) && (x || "").trim().toLowerCase() === old)
      f.names[k] = v;
  });
}

/* Two speakers recognized as one person are one speaker: the model heard
   a host and the same host reading an ad as two, and both came back with
   the host's name, in two colors, with no way to join them, since a name
   they both have already joins nothing (Peter's 9950X, 2026-12-04). A
   recognized speaker joins the one here with their name: one named by
   hand first, else the lowest number. Whether any did. */
function joinRecognized(f) {
  let any = false;
  for (const s of present(f).sort((a, b) => a - b)) {
    if (!isRecd(f, s)) continue;
    const name = ((f.names && f.names[s - 1]) || "").trim().toLowerCase();
    if (!name) continue;
    const same = present(f).filter(
        (x) => x !== s && (f.names[x - 1] || "").trim().toLowerCase() === name,
      ),
      to =
        same.find((x) => !isRecd(f, x)) ||
        same.filter((x) => x < s).sort((a, b) => a - b)[0];
    if (!to) continue;
    joinInto(f, s, to);
    any = true;
  }
  return any;
}

/* joinRecognized, kept: the transcript's turns are saved as they stand */
function joinRecognizedIn(f) {
  if (!f.segments || !f.segments.length || !joinRecognized(f)) return;
  if (f.recentId)
    invoke("set_speakers", {
      id: f.recentId,
      segments: f.segments,
      names: f.names,
      stretches: f.stretches,
      hidden: !!f.hidden,
    }).catch(toastErr);
}

$("chips").onclick = (e) => {
  const c = e.target.closest(".pk-chip"),
    f = current();
  const i = e.target.closest(".pk-limit");
  if (i) {
    const head = t("speakers.limit", { n: num(SPEAKERS) });
    return openMenu(
      i,
      false,
      `<div class="pk-pop-head">${esc(head)}</div><div class="pk-pop-sub is-words">${esc(t("speakers.limit_about", { n: num(SPEAKERS) }))}</div>`,
      "down who",
      (m) => {
        m.setAttribute("role", "dialog");
        m.setAttribute("aria-label", head);
      },
    );
  }
  if (!c || !f) return;
  findWho(f, Number(c.dataset.s));
};

/* A name over the transcript finds that speaker, as Find finds a word
   (naming his speakers: "who is this Speaker 4", and
   "I need to hear their words and read the context to find their name"):
   their turns are the matches, each one's name marked, the count beside
   the field and a tick on the strip at each; Enter and the arrows step
   from turn to turn and take the playhead along, so that Play plays their
   words, and each comes to the middle of the transcript with what was said
   before it, where a name is often said. The others' words stay: they are
   the context. Words typed then are sought in their sentences alone, and
   so are words typed before. The name again lets the
   speaker go and keeps the words, Esc both, and a turn's name has Rename
   (Who's speaking). Before, a name over the transcript renamed its
   speaker. */
function findWho(f, n, stay = false) {
  who = who === n ? 0 : n;
  runFind(true);
  if (who && !stay) $("find").focus({ preventScroll: true });
}

/* Whether f's strip has the speaker bar: with its speakers shown, while
   they are found, and while a transcription finds them as it goes (the
   job's speakers), so that the bar fills in as they are heard. Without it
   the waveform has the bar's place (app.css, #strip.spk). */
function barShown(f) {
  const mode = modeOf(f);
  if (mode === "review") return turnsShown(f) || !!f.finding;
  return mode === "running" && !!f.diarizing;
}

/* The speaker bar over the waveform: the transcript's turns, each in its
   speaker's color, the same speakers its text shows, a change of yours
   included; while speakers are found, the stretches the diarizer has heard
   so far. Each pixel shows whoever talks most of it, so that at an hour,
   about 6 s a pixel, it still reads, and a turn too short to win a pixel
   still gets the one at its middle: a word given to another speaker shows,
   to be found and put right. A second voice heard over the one talking
   has no line of its own: the transcript has no words for it, so a mark
   there led nowhere (21 such marks in a 40-minute
   podcast, each under two thirds of a second, none with a word). Hidden,
   the bar keeps what it drew as it fades. */
function drawBar(f) {
  const bar = $("spk-bar"),
    on = !!f && barShown(f);
  $("strip").classList.toggle("spk", on);
  if (!on) return;
  if (!f.duration) {
    bar.innerHTML = "";
    return;
  }
  const px = Math.max(1, Math.floor(bar.clientWidth)),
    per = f.duration / px;
  const running = modeOf(f) === "running",
    g = f.finding;
  const src = g
    ? g.closed.concat(g.open)
    : f.segments
        .filter((s) => s.speaker != null && (!who || s.speaker === who))
        .map((s) => ({ start: s.start, end: s.end, speaker: s.speaker }));
  // a speaker found: their turns alone, each at its own times from half a
  // tick before its start, so that it hangs from the same line as its
  // match's tick and the playhead there (Android's
  // SpeakerBar, exact)
  if (who && !g) {
    const upto = running ? f.done * f.duration : Infinity;
    bar.innerHTML = src
      .filter((s) => s.start < upto)
      .map((s) => {
        const a = (s.start / f.duration) * px - 1.5,
          b = Math.max((Math.min(s.end, upto) / f.duration) * px, a + 3);
        return `<b style="left:${a.toFixed(1)}px;width:${(b - a).toFixed(1)}px;background:var(--speaker-bar-${slotOf(s.speaker)})"></b>`;
      })
      .join("");
    return;
  }
  const by = pixels(
    barParts(src, running ? f.done * f.duration : Infinity),
    px,
    per,
    !g,
  );
  let html = "";
  for (let x = 0; x < px; ) {
    const n = by[x];
    let e = x + 1;
    while (e < px && by[e] === n) e++;
    if (n) {
      // a pixel apart from the next, where there is room
      const w = e - x,
        inset = w > 3 ? 1 : 0;
      html += `<b style="left:${x + inset}px;width:${w - 2 * inset}px;background:var(--speaker-bar-${n - 1})"></b>`;
    }
    x = e;
  }
  bar.innerHTML = html;
}

/* the bar's parts from stretches, up to upto seconds: a speaker's that meet
   made one, and where two overlap (the diarizer's can), the one who was
   talking keeps the line until they stop */
function barParts(stretches, upto) {
  const by = new Map();
  for (const g of stretches) {
    const a = g.start,
      b = Math.min(g.end, upto);
    if (b <= a) continue;
    if (!by.has(g.speaker)) by.set(g.speaker, []);
    by.get(g.speaker).push([a, b]);
  }
  const all = [];
  for (const [s, list] of by) {
    list.sort((x, y) => x[0] - y[0]);
    let cur = null;
    for (const [a, b] of list) {
      if (cur && a <= cur.b) cur.b = Math.max(cur.b, b);
      else all.push((cur = { s, a, b }));
    }
  }
  all.sort((x, y) => x.a - y.a || x.b - y.b);
  const main = [];
  let holder = null;
  for (const u of all) {
    if (holder && u.a < holder.b) {
      if (u.b > holder.b) {
        main.push({ s: u.s, a: holder.b, b: u.b });
        holder = u;
      }
    } else {
      main.push({ s: u.s, a: u.a, b: u.b });
      holder = u;
    }
  }
  return main;
}

/* each pixel's speaker: whoever talks most of it, as their colour's slot
   plus one, 0 for none ("other"'s slot is 0); with everyTurn, a part that
   wins no pixel takes the one at its middle */
function pixels(parts, px, per, everyTurn) {
  const time = Array.from({ length: SPEAKERS + 2 }, () => new Float64Array(px));
  for (const p of parts) {
    const n = slotOf(p.s) + 1,
      x0 = Math.max(0, Math.floor(p.a / per)),
      x1 = Math.min(px - 1, Math.floor(p.b / per));
    for (let x = x0; x <= x1; x++) {
      const t = Math.min(p.b, (x + 1) * per) - Math.max(p.a, x * per);
      if (t > 0) time[n][x] += t;
    }
  }
  const who = new Int32Array(px);
  for (let x = 0; x < px; x++) {
    let top = 0;
    for (let n = 1; n <= SPEAKERS + 1; n++)
      if (time[n][x] > top) {
        top = time[n][x];
        who[x] = n;
      }
  }
  if (everyTurn)
    for (const p of parts) {
      const n = slotOf(p.s) + 1,
        x0 = Math.max(0, Math.floor(p.a / per)),
        x1 = Math.min(px - 1, Math.floor(p.b / per));
      let shown = false;
      for (let x = x0; x <= x1 && !shown; x++) shown = who[x] === n;
      if (!shown)
        who[Math.min(px - 1, Math.max(0, Math.floor((p.a + p.b) / 2 / per)))] =
          n;
    }
  return who;
}

/* -------------------------------------------------------- copy and save -- */

const FORMATS = [
  {
    ext: "txt",
    label: () => t(prefs.times ? "format.txt_times" : "format.txt"),
    key: ["S", false],
  },
  { ext: "srt", label: () => t("format.srt"), key: ["S", true] },
  { ext: "vtt", label: () => t("format.vtt") },
  { ext: "md", label: () => t(prefs.times ? "format.md_times" : "format.md") },
  { ext: "json", label: () => t("format.json") },
];

/* A file's text in a format, the bytes piquito-cli writes for it too
   (src-tauri/src/format.rs): times before each sentence of .txt and .md
   as the Save menu has them, unless told; the JSON with what made it and
   the passages where the model likely failed */
const textOf = (f, ext, times = !!prefs.times) =>
  invoke("text_of", {
    ext,
    name: f.name,
    duration: f.duration || 0,
    model: f.model || null,
    segments: f.segments,
    times,
    names: namesSaved(f),
    called: calledSaved(f),
    diarizer: f.diarizer || null,
    made: f.made || null,
    marks: f.marks || [],
  });

/* A transcript's sentences, without their times */
async function copyText() {
  const f = current();
  if (!f || !f.segments.length) return;
  try {
    await navigator.clipboard.writeText(await textOf(f, "txt", false));
    toast(t("copy.done"));
  } catch (e) {
    toast(t("copy.failed"), { err: true, detail: String(e) });
  }
}

async function save(ext) {
  // a batch's Save as is Save all, in that format
  if (shown() === "batch") return saveAll(ext);
  const f = current();
  if (shown() !== "work" || !f || modeOf(f) !== "review" || !f.segments.length)
    return;
  closeMenu();
  try {
    const r = await invoke("save_text", {
      original: f.path,
      ext,
      text: await textOf(f, ext),
      nextTo: prefs.next_to_original && !sandboxed(),
    });
    if (r)
      toast(t("save.saved", { name: baseName(r.path) }), { reveal: r.path });
  } catch (e) {
    toastErr(e);
  }
}

/* Every transcript of the batch: those done now, and any still to come
   each as it finishes (batchSave, finished). "folder" is all five formats
   into one folder, asked for once; a format, that file beside each
   original, or in the sandbox into one folder too. */
async function saveAll(kind) {
  closeMenu();
  let dir = null;
  if (kind === "folder" || sandboxed()) {
    try {
      dir = await invoke("pick_folder");
    } catch (e) {
      return toastErr(e);
    }
    if (!dir) return;
  }
  batchSave = files.some(live) ? { kind, dir } : null;
  batchHead();
  const ready = files.filter((f) => f.step === "done" && f.segments.length);
  if (ready.length) await saveTo(ready, kind, dir);
}

async function saveTo(list, kind, dir) {
  const exts = kind === "folder" ? FORMATS.map((x) => x.ext) : [kind];
  try {
    const out = await invoke("save_many", {
      dir,
      files: await Promise.all(
        list.flatMap((f) =>
          exts.map(async (ext) => ({
            original: f.path,
            ext,
            text: await textOf(f, ext),
          })),
        ),
      ),
    });
    if (out.length)
      toast(
        out.length === 1
          ? t("save.saved", { name: baseName(out[0]) })
          : t("save.saved_files", { n: out.length }),
        { reveal: out[0] },
      );
  } catch (e) {
    toastErr(e);
  }
}

async function setPref(k, v) {
  prefs[k] = v;
  try {
    await invoke("set_prefs", { prefs });
  } catch (e) {
    toastErr(e);
  }
}

const checkHtml = (pref, text, more = "") =>
  `<label class="pk-check"><input type="checkbox" role="menuitemcheckbox" data-pref="${pref}"${prefs[pref] ? " checked" : ""}>` +
  `<span>${text}${more ? `<small>${more}</small>` : ""}</span></label>`;

function saveMenu(anchor, keys) {
  const stem = stemOf(current().path);
  const html =
    FORMATS.map(
      (x) =>
        `<button class="pk-mi" type="button" role="menuitem" data-save="${x.ext}"><span>${esc(x.label())}</span>` +
        `<small>${esc(stem)}.${x.ext}</small>${x.key ? `<span class="pk-kbd">${kbd(...x.key)}</span>` : ""}</button>`,
    ).join("") +
    `<div class="pk-menu-sep" aria-hidden="true"></div>` +
    (sandboxed() ? "" : checkHtml("next_to_original", esc(t("save.next_to")))) +
    checkHtml("times", esc(t("save.times")));
  openMenu(anchor, keys, html, "down right", (m) => {
    m.onclick = (e) => {
      const b = e.target.closest("[data-save]");
      if (b) save(b.dataset.save);
    };
    m.onchange = (e) => {
      const c = e.target.closest("[data-pref]");
      if (!c) return;
      setPref(c.dataset.pref, c.checked);
      for (const b of m.querySelectorAll("[data-save]"))
        b.firstElementChild.textContent = FORMATS.find(
          (x) => x.ext === b.dataset.save,
        ).label();
    };
  });
}

/* each choice with how many it saves now, and how many as they finish */
function saveAllMenu(anchor, keys) {
  const n = files.filter((f) => f.step === "done" && f.segments.length).length,
    later = files.filter(live).length;
  const count = (ext) =>
    esc(
      t(later ? "save_all.count_later" : "save_all.count", { n, ext, later }),
    );
  const html =
    `<button class="pk-mi" type="button" role="menuitem" data-all="txt"><span>${esc(t(sandboxed() ? "save_all.txt_folder" : "save_all.txt"))}</span><small>${count("txt")}</small></button>` +
    `<button class="pk-mi" type="button" role="menuitem" data-all="srt"><span>${esc(t(sandboxed() ? "save_all.srt_folder" : "save_all.srt"))}</span><small>${count("srt")}</small></button>` +
    `<button class="pk-mi" type="button" role="menuitem" data-all="folder"><span>${esc(t("save_all.folder"))}</span><small>.txt .srt .vtt .md .json</small></button>`;
  openMenu(anchor, keys, html, "down right", (m) => {
    m.onclick = (e) => {
      const b = e.target.closest("[data-all]");
      if (b) saveAll(b.dataset.all);
    };
  });
}

$("copy").onclick = () => copyText();
$("save-as").onclick = (e) => saveMenu(e.currentTarget, !e.detail);
$("save-all").onclick = (e) => saveAllMenu(e.currentTarget, !e.detail);
$("stop").onclick = () => {
  const f = current();
  if (!f) return;
  $("stop").disabled = true;
  invoke("stop", { id: f.id }).catch(() => {});
};
$("again").onclick = () => current() && again(current());

/* --------------------------------------------------------------- menus -- */

let menuFor = null;
/* where the keys go back to when the menu closes, where that is not its
   button: a Manage models row's radio, whose ⋯ menu Shift+F10 opened */
let menuBack = null;
/* A checkable item's click is Space's while this is set: the item checked
   and the menu left open, as WAI-ARIA's menu pattern has it, where Enter
   checks it and closes the menu. Space and Enter had both closed the
   model menu, and Enter did nothing on the Speakers menu's checkbox. Each
   menu with such items reads it as its click begins and, staying open,
   draws itself again (remenu). */
let menuStay = false;

/* the items the arrows go between: a row of choices (the rates, the
   speeds) one stop, its checked one, Left and Right going along it */
function menuItems(m) {
  return [...m.querySelectorAll("button, input")].filter((el) => {
    if (el.disabled || !el.getClientRects().length) return false;
    const row = el.parentElement.closest('[role="group"]');
    return !row || el === rowStop(row);
  });
}
const rowStop = (row) =>
  row.querySelector('[aria-checked="true"]') ||
  row.querySelector("button:not(:disabled)");

/* The open menu drawn again by build, its own function with its button,
   after a choice that leaves it open: the keys on the item they were on,
   or, where that is no longer the one checked (a transcript's versions,
   newest shown first), on the checked one. */
function remenu(was, build) {
  if (menuFor !== was) return;
  const m = $("menu"),
    on = m.contains(document.activeElement) ? document.activeElement : null,
    key = on
      ? [...on.attributes]
          .filter((a) => a.name.startsWith("data-"))
          .map((a) => `[${a.name}="${CSS.escape(a.value)}"]`)
          .join("")
      : "";
  m.hidden = true;
  menuFor = null;
  build();
  const same = key && m.querySelector(key);
  const to =
    same && same.getAttribute("aria-checked") !== "false"
      ? same
      : m.querySelector('[aria-checked="true"]') || same;
  if (to) to.focus({ preventScroll: true });
}

/* One menu at a time, by its button: below it, or above for "up"; its
   right edge on the button's for "right"; "wide" for a row of choices that
   should not wrap. Opened from the keyboard, its first item takes the
   focus. */
function openMenu(anchor, keys, html, place, wire) {
  if (menuFor === anchor) return closeMenu();
  closeMenu();
  const m = $("menu");
  m.innerHTML = html;
  m.classList.toggle("is-wide", place.includes("wide"));
  m.classList.toggle("is-who", place.includes("who"));
  m.setAttribute("role", "menu");
  m.removeAttribute("aria-label");
  m.hidden = false;
  menuFor = anchor;
  menuPlace = place;
  anchor.setAttribute("aria-expanded", "true");
  wire(m);
  placeMenu();
  const first = menuItems(m)[0];
  if (first && keys) first.focus({ preventScroll: true });
}

/* The open menu beside its button: on the side asked for where it fits,
   else on the side with more room, never over the button, and as tall as
   that side lets it be, scrolling inside past that. Placed again whenever
   it changes: a turn's menu that becomes the speaker's card, a card that
   grows names under its field, its button scrolled. Placed once, a menu
   taller than the room above and below its button had been pushed to the
   window's top, over its own line and past the bottom (Rename unreachable
   at 480x480), and the card that replaced it stayed there, 130-417 px from
   the line it named (the desktop sweep, 2026-12-07). */
let menuPlace = "";
function placeMenu() {
  if (!menuFor) return;
  const m = $("menu"),
    r = menuFor.getBoundingClientRect();
  m.style.maxHeight = "";
  const w = m.offsetWidth,
    h = m.offsetHeight;
  // never under the window's own controls (app.css, --chrome-clear)
  const clear =
    parseFloat(
      getComputedStyle(document.documentElement).getPropertyValue(
        "--chrome-clear",
      ),
    ) || 0;
  const above = r.top - 6 - Math.max(12, clear),
    below = innerHeight - 12 - (r.bottom + 6),
    up = menuPlace.includes("up")
      ? h <= above || above >= below
      : h > below && above > below,
    room = Math.max(0, up ? above : below);
  if (h > room) m.style.maxHeight = `${room}px`;
  const left = menuPlace.includes("right") ? r.right - w : r.left;
  m.style.left = `${Math.max(12, Math.min(innerWidth - w - 12, left))}px`;
  m.style.top = `${up ? r.top - 6 - Math.min(h, room) : r.bottom + 6}px`;
}
addEventListener("resize", placeMenu);
/* A menu goes with its button when what holds the button scrolls, and
   closes when the button leaves sight: left where it was, a person's menu
   in Saved speakers came to stand beside the next person (the desktop
   sweep, 2026-12-07). */
document.addEventListener(
  "scroll",
  (e) => {
    const box = e.target;
    if (!menuFor || box === $("menu") || $("menu").contains(box)) return;
    if (box !== document && !box.contains(menuFor)) return;
    const r = menuFor.getBoundingClientRect(),
      b =
        box === document
          ? { top: 0, bottom: innerHeight }
          : box.getBoundingClientRect();
    if (r.bottom < b.top || r.top > b.bottom) closeMenu();
    else placeMenu();
  },
  true,
);

/* The keyboard's place, if it was in the menu, goes back to its button; a
   card's clip stops. */
function closeMenu() {
  if (!menuFor) return false;
  if (cardAudio) {
    cardAudio.pause();
    cardAudio = null;
  }
  const was = $("menu").contains(document.activeElement),
    back = menuBack && menuBack.isConnected ? menuBack : menuFor;
  $("menu").hidden = true;
  menuFor.setAttribute("aria-expanded", "false");
  if (was) back.focus({ preventScroll: true });
  menuFor = null;
  menuBack = null;
  return true;
}

document.addEventListener(
  "pointerdown",
  (e) => {
    if (menuFor && !$("menu").contains(e.target) && !menuFor.contains(e.target))
      closeMenu();
  },
  true,
);
/* The arrows go from item to item, Home and End to the first and last.
   Tab leaves a menu, closed, the keys going on from its button, as a
   system's menu closes; it had stayed open behind the keys gone on
   through the screen (the keyboard audit, 2026-12-17). A speaker's card,
   which has a name to type, keeps Tab among its own, as a dialog does. */
$("menu").addEventListener("keydown", (e) => {
  const m = $("menu");
  if (e.key === "Tab") {
    if (m.querySelector('input[type="text"]')) holdTab(m, e);
    else closeMenu();
    return;
  }
  if (e.altKey || e.ctrlKey || e.metaKey) return;
  // Space checks a checkable item and leaves the menu open; Enter checks it
  // and closes the menu, a checkbox's change (which leaves it open) too
  const check = e.target.closest?.(
    '[role="menuitemradio"], [role="menuitemcheckbox"]',
  );
  if (check && (e.key === " " || e.key === "Enter") && !e.shiftKey) {
    e.preventDefault();
    if (check.disabled) return;
    menuStay = e.key === " ";
    try {
      check.click();
    } finally {
      menuStay = false;
    }
    if (e.key === "Enter" && check.type === "checkbox") closeMenu();
    return;
  }
  // along a row of choices, Left and Right choose as they go, as in a radio
  // group, the menu left open: Left and Right had done nothing among the
  // frame rates
  const row = e.target.closest?.('[role="group"]');
  if (row && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
    e.preventDefault();
    const all = [...row.querySelectorAll('[role="menuitemradio"]')].filter(
        (el) => !el.disabled,
      ),
      to =
        all[
          (all.indexOf(e.target) +
            (e.key === "ArrowRight" ? 1 : -1) +
            all.length) %
            all.length
        ];
    if (!to || to === e.target) return;
    to.focus({ preventScroll: true });
    menuStay = true;
    try {
      to.click();
    } finally {
      menuStay = false;
    }
    return;
  }
  const items = menuItems(m);
  if (!items.length) return;
  const on = row ? rowStop(row) : document.activeElement,
    i = items.indexOf(on),
    to = {
      ArrowDown: (i + 1) % items.length,
      ArrowUp: (i - 1 + items.length) % items.length,
      Home: 0,
      End: items.length - 1,
    }[e.key];
  // in a name being typed, Home and End are the line's
  if (
    to === undefined ||
    (typing(e.target) && (e.key === "Home" || e.key === "End"))
  )
    return;
  items[to].focus();
  e.preventDefault();
});
window.addEventListener("blur", () => closeMenu());

/* --------------------------------------------------------------- toast -- */

let toastTimer = 0;

/* A command's error: a Problem (strings.rs), worded, its particulars in
   the tooltip; anything else, as what said so */
function toastErr(e) {
  toast(words(e), { err: true, detail: e && e.key ? e.detail : String(e) });
}

/* A few words; what said so, if anything, in the tooltip */
function toast(
  text,
  { reveal = null, err = false, detail = "", undo = null, going = false } = {},
) {
  const box = $("toast");
  // going: something under way, which a check would say was done
  box.innerHTML =
    `${err ? ICON.alert : going ? "" : ICON.check}<span></span>` +
    (reveal
      ? `<button class="pk-linkbtn" type="button">${esc(revealLabel())}</button>`
      : "") +
    (undo
      ? `<button class="pk-undo" type="button">${esc(t("speakers.undo"))}</button>`
      : "");
  if (undo)
    box.querySelector(".pk-undo").onclick = () => {
      box.hidden = true;
      undo();
    };
  box.querySelector("span").textContent = text;
  box.querySelector("span").title = detail || text;
  if (reveal)
    box.querySelector("button").onclick = () =>
      invoke("reveal", { path: reveal }).catch((e) => toastErr(e));
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(
    () => {
      box.hidden = true;
    },
    reveal || err || undo ? 6000 : 3500,
  );
}

/* --------------------------------------------------------------- about -- */

let aboutFrom = null; // what had the keyboard when About opened, which gets it back
let mascot; // undefined until About first opens; null without WebGL 2
let mascotFiles = null;

/* One of the window's scripts, the first time something needs it, so that
   the window loads what it shows */
const scripts = {};
function loadScript(src) {
  scripts[src] =
    scripts[src] ||
    new Promise((ok, no) => {
      const s = document.createElement("script");
      s.src = src;
      s.onload = ok;
      s.onerror = no;
      document.head.appendChild(s);
    });
  return scripts[src];
}

/* What the bird sings when it is clicked: a second and a half of tune, as
   long as the bubble it draws (chirp.rs, whose samples these are: 16-bit,
   44,100 a second). Asked for as About opens, so that the first click is
   answered at once. As loud as the player is set, and not at all where that
   is muted; another click starts it again, as it does the bubble. */
const CHIRP_RATE = 44100;
let chirpBytes = null; // the samples, on their way or here
let chirpOut = null; // the AudioContext, suspended while nothing sounds
let chirpNow = null; // what sounds
const loadChirp = () =>
  (chirpBytes = chirpBytes || invoke("chirp").catch(() => (chirpBytes = null)));

async function sing() {
  const loud = muted ? 0 : volume();
  if (!loud) return;
  try {
    // made and resumed in the click itself, before anything is waited for:
    // WebKit lets a page sound only from there
    chirpOut = chirpOut || new AudioContext();
    const ready = chirpOut.resume();
    const samples = new Int16Array(await loadChirp());
    await ready;
    if (!about) return void chirpOut.suspend();
    const buffer = chirpOut.createBuffer(1, samples.length, CHIRP_RATE);
    const heard = buffer.getChannelData(0);
    for (let i = 0; i < samples.length; i++) heard[i] = samples[i] / 32768;
    hush();
    const source = chirpOut.createBufferSource(),
      gain = chirpOut.createGain();
    source.buffer = buffer;
    gain.gain.value = loud;
    source.connect(gain).connect(chirpOut.destination);
    source.onended = () => {
      if (chirpNow === source) chirpNow = null;
      if (!chirpNow) chirpOut.suspend();
    };
    chirpNow = source;
    source.start();
  } catch {
    // no sound on this computer: the bubble still shows
  }
}

function hush() {
  const source = chirpNow;
  chirpNow = null;
  if (source) source.stop();
}

/* About's scene (mascot.js), the first time About opens: about 20 KB of
   the app's assets, compressed. */
function loadMascot() {
  mascotFiles =
    mascotFiles ||
    loadScript("mascot.js")
      .then(() => {
        mascot = drawMascot($("about-stage"), $("mascot"), { onChirp: sing });
      })
      .catch(() => {
        mascot = null;
      });
  return mascotFiles;
}

/* The mascot over the words, where they are one column, only with 120 px
   of height for it (app.css, .short-stage). The words' height is taken as
   they stand, with the stage's or without, so that a window a little taller
   doesn't bring it back and send it away again. */
function fitStage() {
  const about = $("about");
  if (about.hidden) return;
  const one =
      getComputedStyle(about).gridTemplateColumns.trim().split(/\s+/).length ===
      1,
    text = about.querySelector(".pk-about-text");
  about.classList.toggle(
    "short-stage",
    one && about.clientHeight - text.scrollHeight < 120,
  );
}
new ResizeObserver(fitStage).observe($("about"));

// The engine's answer about this machine's GPU (the gpu command): undefined until asked, null until
// it comes
let gpu;

// About's version line: the engine's code for this processor by its name, all of
// "neon-dp (ARMv8.2: SDOT)" in the tooltip; ", ANE" on a Mac whose Neural Engine runs the encoder,
// as Android adds its NPU (PKT-39); ", CUDA", ", Metal" or ", Vulkan", the API the engine runs it through, where a
// GPU runs the transcription's encoder (not on a Mac whose Neural Engine does: its GPU has the speakers' model), with the GPU by its name, its driver and its arithmetic in
// the tooltip. A GPU that runs the speakers' model alone (one sharing the CPU's memory may) is in
// the tooltip and not on the line. The arithmetic in words, not the engine's tier: "tier1-w8a16
// (coop_matrix)" told nobody outside gpu/CLIMB.md what the GPU does, and its Vulkan version doesn't
// say either (a 1.3 driver may have tier 2 or not; tier 1 is an extension in 1.4 too). CUDA has one
// tier, "tier1-q8-tc (mma.sync)": int8 weights and activations on the tensor cores, which Vulkan's
// tier 1 (16-bit) is not, so it has words of its own
const GPU_TIER = /^tier([123])-/;
const GPU_API = { cuda: "CUDA", metal: "Metal", vulkan: "Vulkan" };
function aboutVersion() {
  const on = gpu?.status === "active";
  $("about-version").textContent = t(
    !st.store
      ? "about.version"
      : isMac()
        ? "about.version_app_store"
        : "about.version_store",
    {
      version: st.version,
      backend:
        st.backend.split(" (")[0] +
        (st.neural ? ", ANE" : "") +
        (on && gpu.asr && !st.neural ? `, ${GPU_API[gpu.api] ?? gpu.api}` : ""),
    },
  );
  const tier = on && GPU_TIER.exec(gpu.tier);
  const arithmetic =
    gpu?.api === "cuda"
      ? t("about.gpu_cuda")
      : tier
        ? t(`about.gpu_tier${tier[1]}`)
        : gpu?.tier;
  $("about-version").title = on
    ? `${st.backend}\n${gpu.device} (${gpu.driver}): ${arithmetic}`
    : st.backend;
}

async function openAbout() {
  if (!st || about) return;
  closeMenu();
  pausePlayback();
  aboutFrom = document.activeElement;
  about = true;
  aboutVersion();
  // the engine's probe of this machine's GPU, asked the first time About opens: its first answer in a
  // run of the app can take a moment (it opens Vulkan, and times a GPU it has no record of), so
  // the line is drawn without it and again when it comes
  if (gpu === undefined) {
    gpu = null;
    invoke("gpu")
      .then((g) => {
        gpu = g;
        if (about) aboutVersion();
      })
      .catch(() => {});
  }
  document.body.classList.add("is-about");
  $("about").hidden = false;
  $("about-back").focus({ preventScroll: true });
  loadChirp();
  await loadMascot();
  $("about").classList.toggle("no-stage", !mascot);
  fitStage();
  if (about && mascot) mascot.show();
}

/* Back to the screen beneath, as it is now; false if About was not up */
function closeAbout() {
  if (!about) return false;
  about = false;
  closeSheet();
  hush();
  if (mascot) mascot.hide();
  document.body.classList.remove("is-about");
  $("about").hidden = true;
  if (aboutFrom && aboutFrom.offsetParent)
    aboutFrom.focus({ preventScroll: true });
  aboutFrom = null;
  return true;
}

document.addEventListener("click", (e) => {
  if (e.target.closest("[data-about]")) openAbout();
});
$("about-back").onclick = () => closeAbout();
/* the keyboard stays in About, from Back round through its links and
   buttons: past the last, Tab had left the page (Chromium's body, out of
   WebView2), and WebKit, whose Tab skips a page's links unless asked to,
   never reached Documentation or GitHub at all (keys-rc1.js, the UI
   harness) */
$("about").addEventListener("keydown", (e) => holdTab($("about"), e));
/* its links in the browser, not in the window */
$("about").addEventListener("click", (e) => {
  const a = e.target.closest("a[href]");
  if (!a) return;
  e.preventDefault();
  invoke("open_link", { url: a.href }).catch((err) => toastErr(err));
});
$("about").addEventListener("auxclick", (e) => {
  if (e.target.closest("a[href]")) e.preventDefault();
});
/* each says so, with the external icon the language list's Details has,
   held to the link's last word so that a line never starts with it alone;
   the licenses sheet, filled later, keeps its long list plain */
for (const a of $("about").querySelectorAll("a[href]")) {
  const text = a.textContent,
    cut = text.lastIndexOf(" ") + 1;
  a.innerHTML = `${esc(text.slice(0, cut))}<span class="pk-nowrap">${esc(text.slice(cut))}${ICON.external}</span>`;
}

/* Licenses, under About's Everything else: what Piquito is
   built from beside its own code and the models About names, each with its
   copyright and license, and the licenses' texts. notices.js (scripts/notices.py) has every system's;
   this one's are listed. It loads the first time the list opens: 20 KB
   compressed. A Windows on Arm build with Qualcomm's libraries for the NPU
   has their SDK's notice files beside it (npu_notice), whose row is last, as
   on Android, so that their texts (206 KB in QAIRT 2.51.0) come after the
   others. */
function noticesHtml(npu) {
  const bit = NOTICES.systems[st.platform] || 0;
  const here = (x) => !bit || !x[4] || (x[4] & bit) !== 0;
  const extras = NOTICES.extras.filter(here),
    crates = NOTICES.crates.filter(here);
  const keys = [...new Set([...extras, ...crates].flatMap((x) => x[5]))];
  // a crate's name is code, and set as code
  const row = (name, lic, notice, code = false) =>
    `<li><span class="pk-nn${code ? " pk-code" : ""}">${esc(name)}</span>` +
    `<span class="pk-nl">${esc(lic)}</span><span class="pk-nc">${esc(notice)}</span></li>`;
  const list = (xs) => `<ul class="pk-nlist">${xs.join("")}</ul>`;
  const system =
    { macos: "macOS", windows: "Windows", linux: "Linux" }[st.platform] ||
    st.platform;
  return `<p class="pk-small">${esc(t("notices.intro"))}</p>
    <h3>${esc(t("notices.type"))}</h3>
    ${list(extras.filter((e) => e[0] === "type").map((e) => row(e[1], e[3], e[2])))}
    <h3>${esc(t("notices.libraries", { system }))}</h3>
    ${list(
      extras
        .filter((e) => e[0] === "code")
        .map((e) => row(e[1], e[3], e[2]))
        .concat(crates.map((c) => row(`${c[0]} ${c[1]}`, c[2], c[3], true)))
        .concat(
          npu
            ? [
                row(
                  `Qualcomm AI Runtime ${npu[0]}`,
                  "Proprietary",
                  "Copyright (c) Qualcomm Technologies, Inc. and/or its subsidiaries",
                ),
              ]
            : [],
        ),
    )}
    <h3>${esc(t("notices.texts"))}</h3>
    ${keys.map((k) => `<h4>${esc(NOTICES.texts[k].title)}</h4><pre>${esc(NOTICES.texts[k].text)}</pre>`).join("")}
    ${(npu ? npu[1] : []).map(([f, text]) => `<h4>${esc(`Qualcomm AI Runtime: ${f}`)}</h4><pre>${esc(text)}</pre>`).join("")}`;
}

async function openNotices() {
  if (!about || !$("notices").hidden) return;
  try {
    await loadScript("notices.js");
  } catch (e) {
    return toast(t("notices.failed"), { err: true, detail: String(e) });
  }
  const npu = await invoke("npu_notice").catch(() => null);
  if (!about) return;
  const body = $("notices-body");
  if (!body.childElementCount) body.innerHTML = noticesHtml(npu);
  openSheet("notices");
}

/* Models, under About's Models: every model the app can use (the credits
   command: the catalog's, by build.rs), under what each does: its name, a
   link to its source; who it is by and its license, a link to it; what
   Piquito changed of it; and the notice its license asks to be kept. */
function creditsHtml(models) {
  // the speaker embedder (task embed) is one of the speaker models, listed
  // with the diarizer under Speakers, not under Other
  const all = models.map((m) =>
    m.task === "embed" ? { ...m, task: "diarize" } : m,
  );
  const known = ["transcribe", "diarize", "vad"];
  const tasks = [
    ...known.filter((k) => all.some((m) => m.task === k)),
    ...new Set(all.map((m) => m.task).filter((k) => !known.includes(k))),
  ];
  const link = (url, text) =>
    `<a href="${esc(url)}"><span class="pk-nowrap">${esc(text)}${ICON.external}</span></a>`;
  const one = (m) =>
    `<div class="pk-mcredit"><div class="pk-mname">${link(m.source, m.name)}</div>` +
    `<div>${t("credits.by_html", { by: esc(m.by), license: link(m.license_url, m.license) })}</div>` +
    (m.changes === "int8"
      ? `<div>${esc(t("credits.changes_int8"))}</div>`
      : "") +
    (m.notice ? `<div>${esc(m.notice)}</div>` : "") +
    `</div>`;
  return (
    `<p class="pk-small">${esc(t("credits.intro"))}</p>` +
    tasks
      .map(
        (k) =>
          `<h3>${esc(t(known.includes(k) ? `credits.task.${k}` : "credits.task.other"))}</h3>` +
          all
            .filter((m) => m.task === k)
            .map(one)
            .join(""),
      )
      .join("")
  );
}

async function openCredits() {
  if (!about || !$("credits").hidden) return;
  const body = $("credits-body");
  if (!body.childElementCount) {
    try {
      body.innerHTML = creditsHtml(JSON.parse(await invoke("credits")));
    } catch (e) {
      return toastErr(e);
    }
  }
  if (about) openSheet("credits");
}

/* About's sheets, the models, the licenses and Privacy: one open at a
   time, over About, the keyboard kept in it */
function openSheet(id) {
  if (!about || !$(id).hidden) return;
  $(`${id}-body`).scrollTop = 0;
  $(id).hidden = false;
  $(`${id}-body`).focus({ preventScroll: true });
  // the mascot rests behind it, home, and draws nothing: it glanced at the
  // pointer moving over the list (the Windows test, 2026-10-21)
  if (mascot) mascot.hide();
}

/* false if neither was open */
function closeSheet() {
  const id = ["credits", "notices", "privacy"].find((x) => !$(x).hidden);
  if (!id) return false;
  $(id).hidden = true;
  $(`${id}-open`).focus({ preventScroll: true });
  if (about && mascot) mascot.show();
  return true;
}

$("credits-open").onclick = () => openCredits();
$("notices-open").onclick = () => openNotices();
$("privacy-open").onclick = () => {
  // the Store edition's data, when in its package, goes when it is uninstalled
  if (st?.data_in_package)
    $("privacy-uninstall").textContent = t("privacy.choice_uninstall_store");
  openSheet("privacy");
};
for (const id of ["credits", "notices", "privacy"]) {
  $(`${id}-close`).onclick = () => closeSheet();
  $(id).addEventListener("click", (e) => {
    if (e.target === $(id)) closeSheet();
  });
  /* the keyboard stays in the sheet, Tab going on from the close button to
     the text (which the arrow keys scroll) and through its links: it had
     gone between the close button and the text alone, passing the links
     over, so that a model's page or its license was the mouse's only */
  $(id).addEventListener("keydown", (e) => holdTab($(id), e));
}

/* ------------------------------------------------------- drag and drop -- */

function showDrop(paths) {
  const ok = paths.filter(isMedia);
  $("drop-line").textContent = ok.length
    ? t("drop.files", { n: ok.length })
    : t("decode.not_media");
  const names = (ok.length ? ok : paths).map(baseName);
  const chips = names.slice(0, 6).map((n) => `<li>${esc(n)}</li>`);
  if (names.length > 6)
    chips.push(`<li>${esc(t("drop.more", { n: names.length - 6 }))}</li>`);
  $("drop-names").innerHTML = chips.join("");
  $("drop").hidden = false;
  drawDecor($("drop-wave"));
}

const webview =
  T.webview && T.webview.getCurrentWebview
    ? T.webview.getCurrentWebview()
    : null;
if (webview && webview.onDragDropEvent) {
  webview.onDragDropEvent((e) => {
    const p = e.payload;
    if (!st) return;
    if (p.type === "enter") showDrop(p.paths);
    else if (p.type === "drop") {
      $("drop").hidden = true;
      addPaths(p.paths);
    } else if (p.type === "leave") $("drop").hidden = true;
  });
}

/* ------------------------------------------------------------ keyboard -- */

/* what Space presses or turns when it has the keys */
const CONTROLS =
  "button, a[href], input, select, textarea, summary, [role=slider], [role=separator], [role=radio], [role=img][tabindex]";

const typing = (el) =>
  el &&
  (el.isContentEditable ||
    el.tagName === "TEXTAREA" ||
    (el.tagName === "INPUT" &&
      !["checkbox", "radio", "button"].includes(el.type)));

/* No page menu: WebView2's and WebKit's (back, reload, print, save the
   page) are no part of the app. Text fields and selected text keep theirs,
   for cut, copy and paste, which on Windows is all it holds (main.rs,
   tame_webview); a radio or a checkbox is no text field, and the
   context-menu key on a Manage models row opens the row's own menu. On
   Windows a right-click where the window drags, its header rows and bands,
   opens the window's menu, as on a title bar (the Windows test,
   2026-10-22). */
document.addEventListener("contextmenu", (e) => {
  if (typing(e.target) || String(getSelection())) return;
  e.preventDefault();
  if (
    window.__PK_CHROME === "win" &&
    e.target.closest("[data-tauri-drag-region]") &&
    !e.target.closest("button, a, label")
  )
    invoke("window_menu", { atCursor: true }).catch(() => {});
});

document.addEventListener("keydown", (e) => {
  /* The browser's own keys, which WebView2 acts on unless the page does:
     reload (F5, Ctrl+R), print, view source, find again (F3, Ctrl+G), its
     tools, back and forward. A reload loses the transcript open, and none
     of them is anything here. Alt+Space is the window's menu on Windows. */
  const key = e.key.toLowerCase(),
    ctl = e.ctrlKey || e.metaKey;
  if (
    key === "f5" ||
    key === "f3" ||
    key === "f12" ||
    key === "browserback" ||
    key === "browserforward" ||
    (ctl && !e.altKey && !e.shiftKey && ["r", "p", "u", "g"].includes(key)) ||
    (ctl && e.shiftKey && ["r", "i", "j", "c"].includes(key)) ||
    (st &&
      !isMac() &&
      e.altKey &&
      !ctl &&
      !typing(e.target) &&
      (key === "arrowleft" || key === "arrowright"))
  ) {
    e.preventDefault();
    return;
  }
  if (window.__PK_CHROME === "win" && e.altKey && !ctl && e.code === "Space") {
    e.preventDefault();
    invoke("window_menu", { atCursor: false }).catch(() => {});
    return;
  }
  if (!st) return;
  // Select language, by the key's place or its letter: Option types another
  // (Ò) on a Mac. AltGr is Ctrl+Alt on Windows, and with Shift+L it types a
  // Polish Ł, so not with it
  if (
    e.ctrlKey &&
    e.altKey &&
    e.shiftKey &&
    !e.metaKey &&
    !e.getModifierState("AltGraph") &&
    (e.code === "KeyL" || key === "l")
  ) {
    e.preventDefault();
    if (!e.repeat) openLanguages();
    return;
  }
  // a toast's Undo, from the keyboard: it is out of the keys' way
  if (
    (e.ctrlKey || e.metaKey) &&
    !e.altKey &&
    !e.shiftKey &&
    e.key.toLowerCase() === "z" &&
    !typing(e.target)
  ) {
    const u = $("toast").hidden ? null : $("toast").querySelector(".pk-undo");
    if (u) {
      e.preventDefault();
      u.click();
      return;
    }
  }
  // Esc backs out one step: a question, a menu, Manage models, About, a
  // search, then the file, then its batch
  if (e.key === "Escape") {
    e.preventDefault();
    if (
      closeLanguages() ||
      closeAsk() ||
      closeMenu() ||
      closeRankHelp() ||
      closeRedo() ||
      closeManage() ||
      closeVoices() ||
      closeSheet() ||
      closeAbout()
    )
      return;
    if ((query || who) && viewName() === "work") clearFind();
    else back();
    return;
  }
  /* Only macOS has a menu bar, outside the window, and its shortcuts work
     there. On Windows and Linux the window has no menu bar, so the page
     takes them. */
  if (!isMac() && e.ctrlKey && !e.altKey && !e.metaKey) {
    const k = e.key.toLowerCase();
    if (k === "o" && !e.shiftKey) chooseFiles();
    else if (k === "s") save(e.shiftKey ? "srt" : "txt");
    else if (k === "f" && !e.shiftKey) openFind();
    else return;
    e.preventDefault();
    return;
  }
  /* < and > step playback's speed, as on YouTube: the keys point the way,
     and [ and ] take AltGr on German, French and Spanish keyboards. AltGr
     comes as Ctrl+Alt on Windows, so only a Ctrl or Cmd shortcut is left
     alone. */
  if (
    (e.key === "<" || e.key === ">") &&
    !e.metaKey &&
    !(e.ctrlKey && !e.altKey) &&
    !typing(e.target) &&
    shown() === "work"
  ) {
    const f = current();
    if (f && modeOf(f) === "review" && playable(f)) {
      e.preventDefault();
      stepSpeed(e.key === ">" ? 1 : -1);
    }
    return;
  }
  /* Space plays and pauses where it would press nothing, and on a line's
     time and the waveform, which Enter acts on; on any other control it
     presses that control, as everywhere: on Save as it played the
     recording and the menu never opened (the keyboard audit, 2026-12-17) */
  if (
    e.key === " " &&
    !menuFor &&
    !typing(e.target) &&
    !(
      e.target.closest?.(CONTROLS) && !e.target.closest(".pk-seg-t, #wavebtn")
    ) &&
    shown() === "work"
  ) {
    const f = current();
    if (f && modeOf(f) === "review" && playable(f)) {
      e.preventDefault();
      if (!e.repeat) togglePlay();
    }
  }
});

/* The mouse's back button goes back as the header's arrow does, closing
   first a question, a menu, Manage models or About. WebKit and WebView2
   both give it as button 3; the page has no history of its own for it to
   go back in. */
document.addEventListener("mouseup", (e) => {
  if (e.button !== 3 || !st) return;
  e.preventDefault();
  if (
    closeAsk() ||
    closeMenu() ||
    closeManage() ||
    closeVoices() ||
    closeSheet() ||
    closeAbout()
  )
    return;
  back();
});

listen("menu", (e) => {
  const id = e.payload;
  // a command from the menu bar while the window asks: Cancel, and on to it
  closeAsk();
  closeManage();
  closeVoices();
  if (id === "add") chooseFiles();
  else if (id === "about") openAbout();
  else if (id === "find") openFind();
  else if (id === "install-cli") installCli();
  else if (id.startsWith("save-")) save(id.slice(5));
});

/* piquito-cli on macOS's PATH (main.rs, install_cli): what happened, in a
   toast; nothing when the password was not given */
async function installCli() {
  try {
    const said = await invoke("install_cli");
    if (said) toast(said);
  } catch (e) {
    toastErr(e);
  }
}

/* ------------------------------------------------------- select language -- */

/* The window in another of the languages it has words in, to look at a
   translation without a change to the system's: Ctrl+Alt+Shift+L
   (Ctrl+Option+Shift+L on a Mac), and named nowhere, as it is for whoever
   works on the translations. The phones have the same (Android's
   Languages.kt, iOS's AppLanguage.swift). Its own few words are English in
   every language, so that whoever is lost in one they can't read finds the
   way back. */
let languagesFrom = null;
async function openLanguages() {
  if ($("languages")) return;
  const l = await invoke("languages").catch(toastErr);
  if (!l || $("languages")) return;
  // a file being transcribed is this page's: loaded again, it would lose it
  const held = running || files.some((f) => busy(f) || f.diarizing);
  // a language's own name for itself, on its own and so capitalized
  const own = (tag) => {
    if (tag === "en-XA") return "Pseudo-language";
    const n = new Intl.DisplayNames([tag], { type: "language" }).of(tag);
    return n.charAt(0).toLocaleUpperCase(tag) + n.slice(1);
  };
  const choice = (tag, name, small) =>
    `<button class="pk-mi" type="button" role="radio" aria-checked="${tag === l.chosen}" data-tag="${esc(tag || "")}"${held ? " disabled" : ""}>` +
    `<span>${esc(name)}</span><span class="pk-small">${esc(small)}</span>${tag === l.chosen ? ICON.check : ""}</button>`;
  const box = document.createElement("div");
  box.className = "pk-notices";
  box.id = "languages";
  box.lang = "en";
  box.innerHTML =
    `<div class="pk-notices-box pk-languages-box" role="dialog" aria-modal="true" aria-labelledby="languages-title">` +
    `<div class="pk-notices-head"><h2 class="pk-ui" id="languages-title">Select language</h2>` +
    `<button class="pk-btn pk-btn-ghost pk-btn-ico" type="button" aria-label="Close" data-close="1">${ICON.x}</button></div>` +
    `<div class="pk-notices-body"><div role="radiogroup" aria-labelledby="languages-title">` +
    choice(null, "System", own(l.system)) +
    l.have.map((tag) => choice(tag, own(tag), tag)).join("") +
    `</div>${held ? `<p class="pk-small">Not while a file is being transcribed.</p>` : ""}</div></div>`;
  box.onclick = (e) => {
    const b = e.target.closest("[data-tag]");
    if (b) chooseLanguage(b.dataset.tag || null);
    else if (e.target === box || e.target.closest("[data-close]"))
      closeLanguages();
  };
  box.onkeydown = (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key],
      all = [...box.querySelectorAll("[data-tag]:not(:disabled)")];
    if (!step || !all.length) return holdTab(box, e);
    e.preventDefault();
    e.stopPropagation();
    const i = all.indexOf(document.activeElement);
    all[(i + step + all.length) % all.length].focus();
  };
  languagesFrom = document.activeElement;
  document.body.append(box);
  (
    box.querySelector('[aria-checked="true"]:not(:disabled)') ||
    box.querySelector("[data-close]")
  ).focus();
}

/* false if it was not open */
function closeLanguages() {
  const box = $("languages");
  if (!box) return false;
  box.remove();
  if (languagesFrom?.isConnected) languagesFrom.focus({ preventScroll: true });
  languagesFrom = null;
  return true;
}

/* The page loaded again in the language, on what it showed: a transcript of
   the recent list's, or About. Everything else it says it reads again. */
async function chooseLanguage(tag) {
  try {
    const [lang, words] = await invoke("choose_language", { tag });
    const f = home ? null : current();
    sessionStorage.setItem(
      "pk-language",
      JSON.stringify({
        lang,
        words: JSON.parse(words),
        recent: f?.recentId || null,
        about,
      }),
    );
    location.reload();
  } catch (e) {
    closeLanguages();
    toastErr(e);
  }
}

/* --------------------------------------------------------------- start -- */

async function start() {
  st = await invoke("status");
  prefs = st.prefs;
  dl = st.download;
  // as refresh: the lists' ranking for the person's languages, and the
  // models' credits for their details
  st.ranked = await rankedFor(myLangs()).catch(() => null);
  await loadCredits();
  for (const b of [$("back"), $("batch-back"), $("about-back")]) {
    b.innerHTML = ICON.back;
    b.title = keyTip(t("nav.back"), t("key.esc"));
  }
  $("add").innerHTML = `${ICON.plus}${esc(t("batch.add"))}`;
  $("add").title = tip(t("batch.add"), "O");
  $("save-all").innerHTML =
    `${ICON.download}${esc(t("batch.save_all"))}${ICON.down}`;
  $("time").title = t("times.tip");
  $("speed").title = t("speed.tip");
  showSpeed();
  showVolume();
  for (const id of [
    "credits-close",
    "notices-close",
    "privacy-close",
    "manage-close",
    "redo-close",
    "voices-close",
    "rankhelp-close",
  ]) {
    $(id).innerHTML = ICON.x;
    $(id).title = keyTip(t("sheet.close"), t("key.esc"));
  }
  $("manage-back").innerHTML = ICON.back;
  $("manage-back").title = keyTip(t("manage.back"), t("key.esc"));
  // the question's buttons where the system's own dialogs put Cancel: first
  // on macOS and in GNOME's (Ubuntu's, the .deb's), last on Windows
  if (isMac() || isLinux()) $("ask-btns").prepend($("ask-no"));
  $("find-box").title = tip(t("find.tip"), "F");
  $("find-prev").innerHTML = ICON.up;
  $("find-prev").title = keyTip(
    t("find.previous_tip"),
    `${t("key.shift")}+${t("key.enter")}`,
  );
  $("find-next").innerHTML = ICON.down;
  $("find-next").title = keyTip(t("find.next_tip"), t("key.enter"));
  $("find-clear").innerHTML = ICON.x;
  $("find-clear").title = keyTip(t("find.clear"), t("key.esc"));
  try {
    recent = await invoke("recent_list");
  } catch {
    recent = [];
  }
  render();
  if (CHOSEN?.recent) await openRecent(CHOSEN.recent);
  if (CHOSEN?.about) openAbout();
  upgrade();
  // the files the app was started with, once: a page loaded again for its
  // language (chooseLanguage) had them before
  const given = CHOSEN ? [] : await invoke("initial_files");
  if (given.length) await openPaths(given);
}

/* Files the system opens with the app, at start or while it runs (main.rs,
   hand_over): a .pkf, double-clicked, the model in use, the last if more
   than one; the media queued, as dropped */
async function openPaths(paths) {
  const models = paths.filter((p) => extOf(p) === "pkf"),
    media = paths.filter((p) => extOf(p) !== "pkf");
  if (models.length) await openModel(models[models.length - 1]);
  if (media.length) addPaths(media);
}
listen("open", (e) => openPaths(e.payload));

/* A model file opened from outside the window, checked by loading it, as
   Open a model file does, then in use and the start screen showing it. One
   the engine cannot load leaves the model in use as it was, and the toast says
   why (main.rs, use_file). */
async function openModel(path) {
  try {
    const name = await invoke("open_model", { path });
    if (dl) await invoke("cancel_download");
    await refresh();
    closeAbout();
    goHome();
    toast(t("models.using_file", { name }));
  } catch (e) {
    toastErr(e);
  }
}

start().catch((e) => {
  document.body.textContent = t("app.could_not_start", {
    why: e && e.key ? words(e) : String(e),
  });
});
