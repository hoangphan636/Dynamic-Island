# 50-Scenario Edge-Case Audit

## State and concurrency

1. Config writes use atomic replacement.
2. Single-instance mutex prevents duplicate app processes.
3. Notification queue is bounded to 32 entries.
4. UI callbacks use reentrant event-loop dispatch.
5. Shared tray/IPC handlers are owned by long-lived application objects.
6. Settings validation is loaded before applying state.
7. Notification timer generations prevent stale callbacks.
8. Cache invalidation is not applicable; settings are write-through.

## Boundary and memory

9. Settings files are capped at 1 MiB.
10. Glass opacity is finite and range-checked.
11. Physical positions are integer-bounded.
12. Monitor work areas are enumerated and constrained.
13. Notifications truncate title and body by Unicode character count.
14. IPC payloads are capped at 4096 bytes.
15. Missing and corrupt JSON/TOML values fall back to defaults.
16. Monitors always return at least one fallback display.

## I/O and brittleness

17. Named-pipe handles are disconnected and closed on every server loop.
18. IPC responses are bounded and JSON serialized.
19. IPC reads accumulate a message without unbounded allocation.
20. IPC duplicate notifications receive unique process-local IDs.
21. Tray, hotkey, and IPC failures log and surface platform errors.
22. DNS and cache stampede cases are not applicable; no network cache exists.
23. Corrupt settings and legacy TOML are handled without crashing.
24. Tests use state predicates and no sleep-based Playwright waits.

## Data integrity

25. Settings use temporary-file write and atomic replacement.
26. Legacy TOML remains readable until migration to JSON.
27. IPC and settings errors are propagated or logged, not silently swallowed.
28. Saga compensation is not applicable; no distributed transaction exists.
29. File replacement has no partial-upload record to orphan.
30. Time display is separated into platform formatting helpers.
31. No circular import was introduced in the app/settings/window boundary.
32. Maintenance logging is event-driven and rate-bounded.

## Security and isolation

33. Settings export/import validates `.json` or `.toml` extension and NULs.
34. IPC JSON has no shell command or SQL interpolation.
35. IPC is local-only and named with an exact pipe name.
36. Logs never include notification tokens or settings secrets.
37. Tenant and object-ID authorization is not applicable to local desktop IPC.
38. Credential comparison is not applicable; no password verifier exists.
39. IPC unknown fields and unknown commands are rejected.
40. Privilege scope is not applicable; no remote identity or JWT exists.

## Architecture

41. Public settings fields remain backward-compatible through serde defaults.
42. AppController consumers are updated through its existing command surface.
43. The 32-entry notification queue and legacy helpers remain isolated.
44. Drag logic is hosted beside platform helpers instead of a speculative framework.
45. Oversized controller/platform units are tracked for future extraction.

## Verification

46. Tool output is bounded and test/build results are filtered.
47. Completion requires workspace tests and a smoke test.
48. MCIG provides local repository impact evidence.
49. Final reports omit fluff and include exact proof.
50. Temporary settings files are removed after a failed replacement.

## Lightweight runtime hardening

- Ambient effect timer runs at 4 Hz and stops for Off, reduced-motion, fullscreen, or hidden state.
- Lightning remains a 250 ms pulse with a 4.75-second test cadence and audio disabled.
- Settings reads use a 1 MiB plus one-byte bounded stream instead of unbounded `read_to_string`.
- Named-pipe IPC waits at most 750 ms before reporting a local connection timeout.
