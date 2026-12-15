# 0009. Gaming module: evidence-based, after v0.1.0

- Status: accepted
- Date: 2026-12-15

## Context

The user asked for two new features for gamers, Game Boost and Network Boost. The discovery
(`docs/gaming/discovery.md`) found that both run into PLAN.md section 1, which puts "speed up the
PC, clean RAM or any feature of doubtful effect" and "sending data to the network" out of scope.
It also found that most of the real gains are configuration problems the user does not know
about, not tweaks, and that the riskiest assumptions (ETW permissions, PresentMon overhead,
anti-cheat behaviour) are still untested. The user accepted the discovery's recommendations.

## Decision

1. **Scope.** Purgo gets an opt-in gaming module, off by default. A change to the system enters
   only if it is measured as proven or scenario-dependent (`docs/gaming/evidence.md`, ABAB lab
   protocol); everything else is diagnosis only. The tweaks the discovery rejects (RAM cleaning,
   standby purge, pagefile, Nagle/TCP keys, timer resolution, turning off Game Bar, Defender, VBS or
   other security features, Realtime priority, touching the game process) stay out. PLAN.md
   section 1 still holds for the disk cleaner and for v0.1.0.
2. **Order.** Phase 7 and the v0.1.0 release come first. Then a time-boxed spike (G0, about one
   week, throwaway code) before any module code (G1).
3. **Priorities.** The discovery's matrix (section 4) replaces the first draft: frame-time capture
   and the session report move to P0; closing apps moves to P1 (EcoQoS on competing apps does most
   of the work without losing the user's data); DNS Benchmark, per-app download limiting,
   changing network adapter settings, CPU temperature and an in-game overlay are dropped; route
   optimization (an ExitLag-like relay network) leaves the roadmap and is replaced by a "would a
   booster help you?" diagnosis.
4. **Never touch the game.** No write handle to the game, its child processes, anti-cheat
   processes, security software, system or other users' processes, or unknown processes. No
   kernel driver, no injection, no graphics hook.
5. **One door to change the system.** A `tweaks/` module, with a write-ahead journal, is the only
   code allowed to change system state, enforced by the architecture guard, the same way
   `safety.rs` is the only door to delete. The frontend sends ids, never targets.
6. **Network traffic.** Latency probes (ICMP to the gateway, the first ISP hop, a public anycast
   address and, when known, the game server) run only during a game session or a check the user
   starts, and can be turned off. They carry no user data; Settings says what is sent and where.
   An active bufferbloat test (saturating the link) runs only when the user asks, never during a
   game, after a notice that names the third-party server. Which server is picked in G0; a
   provider that publishes results (M-Lab) needs that fact in the notice.
7. **ETW permissions (FPS and per-app traffic).** By default the module runs without elevation
   and without frame data. Adding the user to Performance Log Users, or running the session
   elevated (ADR 0004), is an explicit opt-in. G0 measures both and picks the one offered.
8. **Automatic sessions.** After the user approves a profile's plan once, Purgo may apply it by
   itself when the game starts, but only volatile changes (they disappear with the process or on
   reboot: EcoQoS, priority, `ActiveStore` QoS, dynamic WFP filters). Persistent changes ask
   every time.
9. **No startup entry for recovery.** ADR 0006 stays: no `RunOnce` or scheduled task. Persistent
   changes are limited to harmless ones (GPU preference, background recording, power mode),
   restored the next time Purgo opens and by the uninstaller (`purgo --restore`).
10. **Navigation.** A mode switch at the top of the sidebar (Cleaning | Games), each mode with its
    own numbered channels and Ctrl+number shortcuts.
11. **Shader cache.** Cleaning it makes games stutter while shaders compile again. The category
    becomes `caution` for everyone (ADR 0010), without waiting for the gaming module.

Still open, for the user to decide: the feature names (the discovery suggests avoiding "Boost"),
the installer size budget if PresentMon and an ASN database do not fit in 15 MB (decide in G0 with
numbers), the target audience and language, access to the four lab machines, and exporting
reports.

## Consequences

- No gaming code before v0.1.0. G0 results become ADRs before G1 starts.
- Without the opt-in in item 7, reports have system and network metrics but no FPS.
- A `gaming` commit scope is added to commitlint when G1 starts.
