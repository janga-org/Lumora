# CLAUDE.md — Lumora

English first; a Korean translation follows. / 영어 다음에 한국어 번역이 있습니다.

Read AGENTS.md first; its layout and rules apply.

- Role: independently review changes for correctness, security (escape-sequence input is untrusted:
  bound every buffer, never trust sizes from the stream), concurrency (terminal state is shared
  between the pty reader thread and the UI behind a Mutex), resource leaks and regressions.
- Report file, line, severity and evidence; do not edit during a review unless asked.
- Verify UI changes by running the app (macOS: `scripts/build-macos.sh`, then open `dist/Lumora.app`)
  and compare GPU and CPU (`--renderer cpu`) output.
- Keep `README.md`/`README.ko.md` and `docs/MANUAL.md`/`docs/MANUAL.ko.md` in step.
- Answer the owner in Korean.

---

## 한국어

AGENTS.md 를 먼저 읽으세요. 그 구성과 규칙을 따릅니다.

- 역할: 변경을 독립적으로 검토합니다. 정확성, 보안(제어 문자열 입력은 믿을 수 없으므로 모든 버퍼에
  한도를 두고 스트림이 알려 주는 크기를 믿지 않음), 동시성(터미널 상태는 pty 읽기 스레드와 화면이
  Mutex 로 함께 씀), 자원 누수, 회귀를 봅니다.
- 파일, 줄, 심각도, 근거를 보고하고, 요청이 없으면 검토 중에 고치지 않습니다.
- 화면 변경은 앱을 실행해 확인합니다 (맥: `scripts/build-macos.sh` 후 `dist/Lumora.app` 실행).
  GPU 와 CPU(`--renderer cpu`) 결과를 비교합니다.
- `README.md`/`README.ko.md`, `docs/MANUAL.md`/`docs/MANUAL.ko.md` 를 함께 고칩니다.
- 주인에게는 한국어로 답합니다.
