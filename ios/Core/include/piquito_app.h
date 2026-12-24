/* The app's native library (ios/native.sh): the engine, libpiquito with its
 * Neural Engine encoder, and the Rust core the desktop app shares, behind
 * src-tauri/src/ios.rs.
 * Every char * returned is JSON, the caller's to free with
 * pkapp_free_string; one that failed is {"error": its reason, in English}.
 * Paths are UTF-8, of files the app can read. */
#ifndef PIQUITO_APP_H
#define PIQUITO_APP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

void pkapp_free_string(char *s);

/* "neon-dp (ARMv8.2 NEON: SDOT int8, fp32)": a plain string, not JSON */
char *pkapp_backend(void);

/* The models folder dir, kept by editions.rs's rule (docs/EDITIONS.md) for
 * device, editions.rs's Device in JSON: {"system": "ios", "os": [major,
 * minor], "here"}. */

/* [each model as editions::view sees it: the catalog's entry with "chosen",
 * "runs": {"edition", "model", "encoder"} or null, "refused", "bytes", and
 * "offer": {"kind", "bytes", "kept", "files", "parts": [{"file", "bytes",
 * "sha256", "url"}]} or null] */
char *pkapp_catalog(const char *dir, const char *device);
/* The catalog for languages (a JSON array of codes, the first the one
 * spoken most), in the order the screens list it: [{"name", "recommended",
 * "why" ("only", "runs_well", "accurate", "faster", "smaller", or null for
 * all but the recommended), "dots": [[language, accuracy units 0-5, or
 * null for one it lacks]], "only": [languages it alone is offered for],
 * "bolts" (1-3), "bytes", "slow"}] (editions::ranked) */
char *pkapp_ranked(const char *dir, const char *device, const char *languages);
/* The catalog or retired model a file of bytes with this SHA-256 is:
 * {"name", "key", "file"}, file its whole .pkf's name in the models folder,
 * or null (model::known_copy) */
char *pkapp_copy_of(uint64_t bytes, const char *sha);
/* The models' credits, for About's Models: [{"name", "task", "by", "license",
 * "license_url", "source", and "changes" and "notice" where it has them}] */
char *pkapp_credits(void);

/* What About's bird sings when it is tapped, as a WAV file's bytes, *len of
   them; the core keeps them, so they are not to be freed. */
const uint8_t *pkapp_chirp(size_t *len);
/* Once a launch, off the main thread: records for files from before 0.9.6,
 * swaps cut short finished, then the speed probe's answer, read back or
 * measured */
void pkapp_adopt(const char *dir);
/* How many answers the speed probe has given in this run, 0 before the
 * first: a model list ranked under an older count is ranked again */
uint64_t pkapp_speeds(void);
/* A file of name's that URLSession brought, at got, checked and put where it
 * lands with its record: {"path"}, or {"error", "key", "detail"} */
char *pkapp_land(const char *dir, const char *name, const char *file, const char *got);
/* Whether a download of name's checked and waits to be put in place */
bool pkapp_pending(const char *dir, const char *name);
/* What waits put in place, with no engine holding name's files: {} or {"error"} */
char *pkapp_settle(const char *dir, const char *name);
/* What replaces nothing put in place, a new Core ML encoder unpacked: {} or {"error"} */
char *pkapp_settle_new(const char *dir, const char *name);
/* The Neural Engine refused name's edition for why: {"refused": whether the
 * refusal holds, the encoder having been the catalog's} */
char *pkapp_refuse(const char *dir, const char *name, const char *edition, const char *device, const char *why);
/* A transcription finished on name's edition from model: whether the whole
 * .pkf went, the Neural Engine's edition having run from its slim file */
bool pkapp_ran(const char *dir, const char *name, const char *edition, const char *model);
/* Every file of name's editions, and its refusals */
void pkapp_delete(const char *dir, const char *name);

/* {"handle", "name", "encoder": false for a slim file, "threads"} */
char *pkapp_load(const char *path);
void pkapp_free(uint64_t handle);

/* The Core ML encoder at path (NAME.mlmodelc) loaded and run once, or
 * with NULL the model's own encoder again; device, the device's JSON:
 * {"slow"}, whether Core ML put it on the CPU, or {"error"} */
char *pkapp_use_ane(uint64_t handle, const char *path, const char *device);

/* The recording at path transcribed: its Transcript, {"duration",
 * "complete", "model", "segments"}, and with diar (a pkapp_load_diarizer
 * handle, 0 for none) each segment's "speaker" and the "stretches" and
 * "diarizer". audio(ctx, seconds, fps or 0, peaks, count) once it is read;
 * update(ctx, fraction, segments JSON) after each chunk; both on the
 * calling thread. With voices, the recent list's folder ("" for none), its
 * speakers' clips are kept for pkapp_hear. language, unless "", is told to a
 * model that takes one (Transcribe again); clean asks a model that writes
 * both ways for a clean transcript. */
char *pkapp_transcribe(uint64_t handle, uint64_t diar, const char *path, const char *name,
                       const char *voices, const char *language, const char *others, bool clean,
                       void *ctx,
                       void (*audio)(void *ctx, double seconds, double fps, const uint8_t *peaks, size_t n),
                       void (*update)(void *ctx, double done, const char *segments));
void pkapp_stop(void);
void pkapp_quiet(void);

/* {"text"}: a Transcript as txt, md, srt, vtt or json, with each turn's
 * speaker where speakers; called, a JSON array: what the screen calls the
 * speakers without names, "Other" first and then speaker n at n */
char *pkapp_format(const char *transcript, const char *ext, const char *name, bool times, bool speakers,
                   const char *called);

/* The speaker models this build offers, a set: {"offer": {"name",
 * "license", "file", "bytes", "parts": [{"file", "bytes", "url"}], "kept",
 * "have", "some"}} or {"offer": null} */
char *pkapp_diarizer(const char *dir);
/* One of their files, file, that URLSession brought, checked and put in
 * place: {"path"} or {"error", "key", "detail"} */
char *pkapp_land_diarizer(const char *dir, const char *file, const char *got);
/* Its files deleted, or with part what a download kept: {} or {"error"} */
char *pkapp_delete_diarizer(const char *dir, bool part);
/* {"handle"}: the speaker model at path, loaded, for pkapp_transcribe and
 * pkapp_find_speakers, on the threads its race kept before on device (the
 * device's JSON); pkapp_free_diarizer keeps what a race kept */
char *pkapp_load_diarizer(const char *path, const char *device);
void pkapp_free_diarizer(uint64_t handle);
/* Who said what in a finished Transcript, from its recording at path, not
 * transcribed again: the Transcript with its speakers. done(ctx, fraction
 * heard, bar JSON {"closed": ended since the last, "open"}) a whole percent
 * at a time, on the calling thread. With data, the recent list's folder,
 * and id, its place on it: the names its speakers were given before, and
 * their clips kept for pkapp_hear. */
char *pkapp_find_speakers(uint64_t diar, const char *path, const char *name, const char *transcript,
                          const char *data, const char *id, void *ctx,
                          void (*done)(void *ctx, double done, const char *bar));

/* The recent list, in the folder data: {"items"} */
char *pkapp_recent(const char *data);
/* A finished transcript kept: {"items"}, and {"carried": {"segments",
 * "names", "stretches"}} where its speakers took the names an earlier
 * transcript of the file gave them */
char *pkapp_keep(const char *data, const char *item, const char *transcript, const uint8_t *peaks, size_t n,
                 bool again);
/* A kept transcript's speakers as transcript has them now: {"changed":
 * [{"recent", "names", "proposed"}]}, the transcripts whose names a speaker
 * named by hand changed, or {"error"} */
char *pkapp_keep_speakers(const char *data, const char *id, const char *transcript);
char *pkapp_open_recent(const char *data, const char *id);
/* Transcribe again's earlier versions and passages (recent.rs): the
 * transcript as pkapp_open_recent gives it, its earlier versions as
 * "earlier" [{"model", "finished", "passages"}]. pkapp_use_version shows
 * version n in its place; pkapp_hear_again hears the words from start to
 * end again with the model at handle, told language unless "", from the
 * recording at path, and keeps the transcript before. */
char *pkapp_use_version(const char *data, const char *id, uint32_t n);
char *pkapp_hear_again(uint64_t handle, const char *path, const char *data, const char *id, double start,
                       double end, const char *language);
char *pkapp_forget(const char *data, const char *id);
void pkapp_clear_recent(const char *data);
char *pkapp_relink(const char *data, const char *id, const char *path, uint64_t size, uint64_t modified);

/* Speakers recognized across recordings (voices.rs). data is the recent
 * list's folder, dir the models folder.
 * pkapp_hear: transcript id's speakers heard, after it is kept: {"names",
 * "proposed"} where that named someone, else {}.
 * pkapp_voices: {"offered", "on", "people": [{"id", "name", "transcripts",
 * "voices": [{"id", "audio", "file"}]}]}.
 * pkapp_voices_on, pkapp_voice_rename, pkapp_voice_forget: {"changed"}, as
 * pkapp_keep_speakers. pkapp_voice_remove, pkapp_voices_delete_all: {}.
 * pkapp_heard: {"speakers": those of transcript id with a clip to play,
 * "proposed": those whose names were recognized}.
 * pkapp_voice_wav, pkapp_heard_wav: {"path"}, a WAV to play.
 * pkapp_voices_updating: {"updating": whether pkapp_hear will first make the
 * saved voices again for this build's embedder}. */
char *pkapp_hear(const char *data, const char *dir, const char *id);
char *pkapp_voices(const char *data);
char *pkapp_voices_on(const char *data, bool on);
char *pkapp_voice_rename(const char *data, const char *person, const char *name);
char *pkapp_voice_forget(const char *data, const char *person);
char *pkapp_voice_remove(const char *data, const char *person, const char *voice);
char *pkapp_voices_delete_all(const char *data);
char *pkapp_voice_wav(const char *data, const char *voice);
char *pkapp_heard(const char *data, const char *id);
char *pkapp_voices_updating(const char *data);
char *pkapp_heard_wav(const char *data, const char *id, uint32_t n);

/* {"key"}: what a model file pkapp_load refused means, for the app's words */
char *pkapp_trouble(const char *why);

#endif
