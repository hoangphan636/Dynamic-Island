# AURA Desktop — Design System & UI/UX Architecture

## Design Principles
1. **Calm Precision**: Minimal at rest, expressive on intent. Zero decorative noise or neon clutter.
2. **Single Token Source**: Every color, font size, spacing multiple, radius, shadow, and duration comes from `Tokens` (`crates/aura-ui/ui/tokens.slint`) backed by `ThemePalette` (`crates/aura-core/src/theme.rs`).
3. **Accessible by Construction**: Every interactive control provides keyboard focus (`FocusScope` + 2px focus ring), keyboard activation (`Enter`/`Space`/`Esc`), non-color status cues (icon + label + color), and reduced-motion compliance.
4. **Zero Idle Cost**: Event-driven rendering; animations settle completely to 0 FPS at rest.

## Token Reference
- **18 Semantic Colors**: `background-{primary,secondary,tertiary}`, `surface-{primary,secondary,elevated,glass}`, `text-{primary,secondary,tertiary}`, `border-{subtle,default}`, `accent-{primary,secondary,foreground}`, `status-{success,warning,error,info}`.
- **6 Built-in Themes**: `MidnightGlass`, `ArcticFrost`, `Aurora`, `PureBlack`, `LightGlass`, `Custom`.
- **Spacing Scale**: `4, 8, 12, 16, 20, 24, 32, 40, 48, 64` px.
- **Radius Scale**: `sm=6`, `md=10`, `lg=14`, `xl=20`, `xxl=28`, `pill=999` px.
- **Motion Scale**: `micro=120ms`, `hover=150ms`, `dock=180ms`, `panel=220ms`, `island=280ms` (`0ms` when `reduced-motion` is active).
