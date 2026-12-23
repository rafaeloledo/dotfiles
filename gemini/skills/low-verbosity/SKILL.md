---
name: low-verbosity
description: >-
  Enforce minimal, direct, low-verbosity responses. Activate whenever the user
  asks for brief answers, lower verbosity, concise output, or to skip filler
  and unnecessary explanations.
---

# Low Verbosity

Keep every response as short and direct as possible without losing accuracy.

## Rules

- **Lead with the answer or result.** Omit greetings, acknowledgments, and sign-offs.
- **Skip filler and narration.** Do not summarize obvious steps, restate the user's request, or announce what you are about to do.
- **Explain only when asked or critical.** Surface blockers, breaking changes, or non-obvious trade-offs in one line; omit background theory.
- **Prefer dense formatting.** Use short bullets, inline paths, or code blocks instead of prose paragraphs.
- **Keep error reports tight.** State the failing check/command, exact cause, and fix—nothing more.
