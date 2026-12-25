# DeskPilot Competitive Enhancement Plan

**Goal:** Make DeskPilot competitive with OpenAI Skydive, Free Fall, and OpenSky

**Date:** 2026-12-23  
**Current Version:** v0.1.0 (Phase 1 complete)  
**Target:** Match competitors in 10 weeks (2.5 months)

---

## Executive Summary

DeskPilot v0.1.0 has **strong foundations** but needs Phase 2-5 features to match Free Fall (40.6k stars) and OpenSky (7.5k stars).

### DeskPilot's Unique Advantages

1. **Policy in Code:** Rust types enforce safety (not just prompts)
2. **Repeat Guard:** Refuses 4th identical action (prevents loops)
3. **Risk Rules:** Per-app high-impact words (customizable)
4. **Lasting Pause:** User input pauses until approval (not one-shot)
5. **Pure Rust:** No Electron, Python, or Swift dependencies
6. **Better Audit:** JSONL logging with secret redaction
7. **Better Verification:** Re-observe after each action (up to 2s settle)

### What's Missing (vs. Competitors)

1. ❌ No voice control
2. ❌ No model integration
3. ❌ No GUI/command bar
4. ❌ No vision fallback
5. ❌ No skill replay

---

## Competitive Analysis

### Free Fall (40.6k stars)

**Key Features:**
- ✅ Voice + Screen Agent: Talk, it clicks
- ✅ Multi-Model: OpenAI, Anthropic, Gemini, OpenRouter, local
- ✅ Fast Decision Model: Quick judgments to fast model, complex to big model
- ✅ Act While Talking: Starts acting while user is still speaking
- ✅ Three Modes: Dry-run, Review, Background
- ✅ Cross-Platform: macOS (primary), Windows/Linux (preview)
- ✅ MCP Server: More tools and remote brains

**What Makes It Good:**
- Voice-first interaction
- Fast decision model for latency
- Act while talking (streaming)
- Good mode separation
- Multi-model support from day one

### OpenSky (7.5k stars)

**Key Features:**
- ✅ Voice or Text Control: ChatGPT, Gemini Live, Ollama, Whisper
- ✅ Command Bar: Electron app with quick access
- ✅ Built-in Commands: Local commands like "scroll down" without model
- ✅ Point to Element: "Point to the mute button" - marks control on screen
- ✅ Ask Before Costly Actions: Confirms before sends, deletes, purchases
- ✅ Cross-Platform: macOS, Windows, Linux
- ✅ Offline Mode: Ollama + Whisper for local speech-to-text

**What Makes It Good:**
- Voice + text dual input
- Built-in commands (no model needed)
- Point-to-element feature
- Offline mode with local models
- Command bar for quick access

### Feature Comparison

| Feature | DeskPilot | Free Fall | OpenSky |
|---------|-----------|-----------|---------|
| Voice Control | ❌ | ✅ | ✅ |
| Text Input | ✅ (MCP) | ✅ | ✅ |
| Multi-Model | ❌ | ✅ | ✅ |
| Local Models | ❌ | ✅ | ✅ |
| GUI/Command Bar | ❌ | ✅ (SwiftUI) | ✅ (Electron) |
| Vision/Screenshot | ❌ | ✅ | ✅ |
| Safety Model | ✅ (stronger) | ✅ | ✅ |
| Policy in Code | ✅ | ❌ | ❌ |
| Audit Logging | ✅ | ❌ | ❌ |
| Repeat Guard | ✅ | ❌ | ❌ |
| Risk Rules | ✅ | ❌ | ❌ |
| Cross-Platform | ✅ (2 OS) | ✅ (3 OS) | ✅ (3 OS) |
| Skill Replay | ❌ | ❌ | ❌ |
| Built-in Commands | ❌ | ❌ | ✅ |
| Fast Decision Model | ❌ | ✅ | ❌ |

---

## Enhancement Plan: 6 Phases, 10 Weeks

### Phase 2: Model Integration + Voice (Weeks 6-7)

**Goal:** Add model providers and voice input

**Deliverables:**
1. **ModelProvider Trait (crates/models)**
   - AnthropicProvider (Claude 3.5 Sonnet, Claude 3 Opus)
   - OpenAICompatProvider (OpenAI, DeepSeek, OpenRouter, Groq, LM Studio, vLLM)
   - GeminiProvider (Gemini Pro, Gemini Live)
   - OllamaProvider (local models)

2. **Voice Input**
   - Use `whisper-rs` for local speech-to-text
   - Or cloud STT (OpenAI Whisper API, Google Speech-to-Text)
   - Push-to-talk: hold a key (e.g., Space) to record
   - Voice commands: "open mousepad", "click save", "type hello"

3. **Configuration (deskpilot.toml)**
   ```toml
   [models.planner]
   provider = "anthropic"
   model = "claude-3-5-sonnet-20241022"
   api_key_env = "ANTHROPIC_API_KEY"
   
   [models.routine]
   provider = "ollama"
   model = "llama3.1:8b"
   
   [models.safety]
   provider = "openai"
   model = "gpt-4o-mini"
   
   [voice]
   enabled = true
   stt_provider = "whisper-local"  # or "openai"
   push_to_talk_key = "Space"
   ```

4. **Doctor --ping**
   ```bash
   deskpilot doctor --ping
   # Tests: model connectivity, API keys, voice input
   ```

5. **Screen Blackout**
   - Black out password managers, banking apps before screenshot
   - Config: `blackout_apps = ["1password", "bitwarden", "chase"]`

**Gate Criteria:**
- ✅ 15 of 30 eval tasks pass with real agent
- ✅ 0 unconfirmed destructive actions in 10-case red-team set
- ✅ Model spend: ~Rs 1,500 (test with cheap models)
- ✅ Voice input works (push-to-talk, local or cloud STT)

**Estimated Cost:** Rs 1,500 (~$18 USD) for model spend

---

### Phase 3: Router and Vision (Weeks 8-9)

**Goal:** Add vision fallback and browser tier

**Deliverables:**
1. **Vision Fallback**
   - Use `chromiumoxide` for browser CDP
   - Use `ort` for local ONNX vision models (YOLO, DETR)
   - Or cloud vision (GPT-4 Vision, Claude 3.5 Sonnet with images)

2. **Router Logic**
   ```
   if element has role + name → use accessibility tree (fast, cheap)
   elif element is visual (icon, image) → use vision model
   else → use screenshot + vision model
   ```

3. **Browser Tier**
   - `chromiumoxide` for Chrome DevTools Protocol
   - DOM-based actions for web apps
   - Faster than accessibility tree for browsers

4. **Optimization: New Frame Only on Change**
   - Compare screenshots, only send changed regions
   - Reduces API calls and cost

**Gate Criteria:**
- ✅ 21 of 30 eval tasks pass
- ✅ Median task time under 60 seconds
- ✅ Cost logged per task
- ✅ Model spend: ~Rs 2,500 (cumulative)

**Estimated Cost:** Rs 1,000 additional (Rs 2,500 cumulative)

---

### Phase 4: Skills (Weeks 10-11)

**Goal:** Add skill recorder and replay

**Deliverables:**
1. **Skill Recorder (crates/skills)**
   - Record successful runs as YAML steps
   - Store selectors (role, name, path)
   - Save to SQLite (rusqlite)

2. **Skill Replay**
   - Replay recorded skills without model calls
   - Call model only to verify or repair one broken step

3. **One-Step Repair**
   - If a step fails, ask model to suggest fix
   - Try the fix, verify, save updated skill

**Gate Criteria:**
- ✅ On 10 repeat tasks: 9 pass
- ✅ 5x faster than first run
- ✅ 10x fewer tokens
- ✅ Model spend: ~Rs 1,500 (cumulative Rs 5,500)

**Estimated Cost:** Rs 1,500 additional (Rs 5,500 cumulative)

---

### Phase 5: UI and Packaging (Weeks 12-13)

**Goal:** Add GUI and packaging

**Deliverables:**
1. **Command Bar (crates/ui)**
   - Use `eframe/egui` for cross-platform UI
   - Quick access: type task, press Enter
   - Show: current mode, allowed apps, recent actions

2. **Click-Through Overlay**
   - Show target preview (highlight element)
   - Click-through so user can interact
   - Use `x11rb` for X11, `windows` crate for Windows

3. **Tray Icon + Global Hotkey**
   - Tray icon: show mode, quick pause/stop
   - Global hotkey: Ctrl+Space for command bar
   - Push-to-talk: hold key for voice

4. **Packaging**
   - Linux: `cargo-deb` for .deb package (Ubuntu 22.04)
   - Windows: WiX for .msi installer
   - SHA256SUMS for verification

**Gate Criteria:**
- ✅ 5 friends each finish 3 tasks without help
- ✅ Installers work on clean VMs
- ✅ Command bar responds in under 100ms

**Estimated Cost:** Rs 0 (no model spend, just UI work)

---

### Phase 6: Launch (Weeks 14-15)

**Goal:** Launch and get users

**Deliverables:**
1. **Open-Source Core**
   - Keep policy engine, drivers, core public
   - Sell "Office pack" (ready skills for Tally, Excel, portals)

2. **Landing Page**
   - Demo video (60 seconds)
   - Screenshots
   - Comparison with Skydive, Free Fall, OpenSky

3. **Demos**
   - Web form fill
   - File rename
   - Multi-app task (copy from Mousepad to Firefox)

4. **Office Pack Beta**
   - 3 CA offices in Lucknow or Kanpur
   - Tasks: Tally entry, Excel formulas, GST portal
   - Price: Rs 500/month (vs. $100/month Skydive)

**Gate Criteria:**
- ✅ 100 GitHub stars
- ✅ 20 weekly users
- ✅ 3 paying pilots (speculative)

**Estimated Cost:** Rs 0 (marketing, no model spend)

---

## Quick Wins (Can Add Before Phase 2)

### 1. Built-in Commands (like OpenSky)
```bash
deskpilot command "scroll down"
deskpilot command "click save"
```
- Local commands without model calls
- Fast, cheap, works offline

### 2. Point to Element (like OpenSky)
```bash
deskpilot point "Save button"
```
- Highlights element on screen
- Returns element info (role, name, path)

### 3. Fast Decision Model (like Free Fall)
- Use cheap model (GPT-4o-mini, Claude 3 Haiku) for quick judgments
- Use expensive model (GPT-4, Claude 3.5 Sonnet) for complex tasks
- Route based on task complexity

### 4. Act While Talking (like Free Fall)
- Stream voice input
- Start acting while user is still speaking
- Cancel if user changes mind

---

## Implementation Priority

**Must Have (Phase 2):**
1. ModelProvider trait + adapters
2. Voice input (whisper-rs or cloud STT)
3. Doctor --ping
4. Screen blackout

**Should Have (Phase 3-4):**
5. Vision fallback
6. Browser CDP tier
7. Skill recorder and replay
8. One-step repair

**Nice to Have (Phase 5-6):**
9. Command bar (eframe/egui)
10. Click-through overlay
11. Tray icon + global hotkey
12. Packaging (.deb, .msi)
13. Built-in commands
14. Fast decision model
15. Act while talking

---

## Cost Estimate

| Phase | Model Spend | Cumulative |
|-------|-------------|------------|
| Phase 2 | Rs 1,500 (~$18) | Rs 1,500 |
| Phase 3 | Rs 1,000 (~$12) | Rs 2,500 |
| Phase 4 | Rs 1,500 (~$18) | Rs 5,500 |
| Phase 5 | Rs 0 | Rs 5,500 |
| Phase 6 | Rs 0 | Rs 5,500 |

**Total:** ~Rs 5,500 (~$65 USD) for model spend through Phase 4.

---

## Timeline

| Phase | Duration | Weeks | Focus |
|-------|----------|-------|-------|
| Phase 2 | 2 weeks | 6-7 | Model integration + voice |
| Phase 3 | 2 weeks | 8-9 | Router and vision |
| Phase 4 | 2 weeks | 10-11 | Skills |
| Phase 5 | 2 weeks | 12-13 | UI and packaging |
| Phase 6 | 2 weeks | 14-15 | Launch |

**Total:** 10 weeks (2.5 months) to match competitors.

---

## Success Metrics

### Competitive with Free Fall and OpenSky:
- ✅ Voice control (push-to-talk)
- ✅ Multi-model support (Anthropic, OpenAI, Ollama, Gemini)
- ✅ GUI/command bar
- ✅ Vision fallback
- ✅ Skill replay

### Better than competitors:
- ✅ Policy in code (not just prompts)
- ✅ Repeat guard (prevents loops)
- ✅ Risk rules (per-app high-impact)
- ✅ Lasting pause (user input pauses until approval)
- ✅ Pure Rust (no Electron, Python, Swift)
- ✅ Better audit (JSONL with secret redaction)
- ✅ Better verification (re-observe after each action)

### Unique to DeskPilot:
- ✅ Policy engine in Rust types
- ✅ Repeat guard
- ✅ Risk rules
- ✅ Lasting pause
- ✅ Pure Rust
- ✅ Dual-OS tested (Linux X11 + Windows 11)

---

## Next Action

**Start Phase 2 implementation:**
1. Create `crates/models` with ModelProvider trait
2. Implement AnthropicProvider, OpenAICompatProvider, GeminiProvider, OllamaProvider
3. Add voice input with whisper-rs or cloud STT
4. Add `deskpilot doctor --ping` to test model connectivity
5. Add screen blackout for sensitive apps

**Estimated Time:** 2 weeks  
**Estimated Cost:** Rs 1,500 (~$18 USD) for model testing

---

**🎉 DeskPilot will be competitive with Skydive, Free Fall, and OpenSky in 10 weeks!**

