---
name: whatsapp-notify
description: >-
  On-demand WhatsApp notification skill using wacli. ONLY activate and execute this
  skill when the user explicitly invokes it (e.g. /whatsapp-notify or explicitly asks
  to send the response/summary/message to WhatsApp). NEVER invoke or send WhatsApp
  messages automatically on regular turns.
---

# WhatsApp Notification (`whatsapp-notify`)

Send a text message or turn summary to the user's configured WhatsApp target via `wacli`, **strictly on demand** when the user explicitly calls this skill.

## Rules
- **NEVER** run this skill automatically at the end of normal turns.
- **ONLY** execute when the user explicitly invokes `/whatsapp-notify` or asks to send a message/response to WhatsApp.

## How to Send

Run the helper script (reads target JID and options from `~/.gemini/config/hooks/wacli-notify.json`):

```bash
python3 ~/.gemini/config/skills/whatsapp-notify/scripts/send.py --project "<project-name>" --message "<text>"
```

Or pipe a multi-line message via stdin:

```bash
python3 ~/.gemini/config/skills/whatsapp-notify/scripts/send.py --project "<project-name>" <<'EOF'
<message content>
EOF
```
