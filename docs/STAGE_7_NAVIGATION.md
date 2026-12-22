# Local opening and ending suggestions

Open **Clip & capture → Skip suggestions**. Choose off, ask or automatic behavior. Section names are normalized before matching opening, recap and ending patterns in multiple languages. Only bounded chapters of 8–220 s qualify. Openings and recaps must begin before the earlier of ten minutes or 35% of the program. Endings must start in the last 35%. The next chapter boundary preserves a separate post-credit scene.

Use the prompt or **Shift+Enter**, dismiss the suggestion or undo within seven seconds. In automatic mode only a qualifying chapter entered within its first two seconds while playing is eligible. A terminal or hand-corrected segment always requires confirmation. Prompts are suppressed in rooms, lock mode, menus, drawers and during seek. Suggestions and dismissals reset on media change. The mode is stored locally.

Use **Compare with another episode** for a local audio match. The FFmpeg job compares bounded audio envelopes, proposes an interval and lets you adjust the trim points before using it. This is a heuristic. Similar music, dubbing and quiet sequences can fool it. No folder-wide indexing, series fingerprint database, black-frame classifier or remote service runs. Keep manual review for credits and recaps.

Test with `python scripts/check-beta-media.py new-fixtures` using FFmpeg and FFprobe. The bilingual MKV includes a cold open and post-credits. Try unrelated episodes, seek into the middle and dismiss. See `tests/capture.spec.js` for the UI and `apps/desktop/src/export.rs` for audio matching.
