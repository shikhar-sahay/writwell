# Writwell workstation design system

The workstation uses desk surfaces, an always-available route rail and technical records as the visual center. Apple’s guidance informs hierarchy and focus, Linear informs organized navigation, and Raycast informs the keyboard launcher. The Writwell mark, brass accent and record-ledger composition define its own visual identity. [Apple Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/) · [Linear](https://linear.app/) · [Raycast](https://www.raycast.com/)

## Foundations

- **Appearance.** Dark is the initial choice. Light uses paper and gray-green neutrals with dark brass controls. System follows the current browser color-scheme preference. Local storage holds only appearance and rail density preferences.
- **Surfaces.** Canvas, rail, panel, inset and raised tokens express where work happens. Dividers and alignment carry the hierarchy. Reserve elevation for the launcher, compact navigation and review dialogs.
- **Typography.** Use platform UI sans-serif with system fallbacks. Use a local monospace stack for tool names, identifiers, code and commitments. Tabular numerals keep dense inspection rows aligned.
- **Spacing.** The 16 px section inset and 20 px workspace gap establish desktop rhythm. Smaller layouts use 12 px and 15 px. Ordinary controls use a 7 px radius.
- **Meaning.** A status retains its label with or without color. Green indicates confirmed success or readiness. Amber indicates attention and uncertain outcomes. Rose indicates rejection, failure or destructive affordances. Brass indicates navigation focus and primary actions.

## Workspaces and controls

Keep navigation, record content and bound metadata in distinct regions. Put recent evidence ahead of long diagnostic lists on Overview. Keep approval decisions near the exact binding and separate from execution history. Show receipt fields and raw JSON on demand. Label historical execution and recomputed replay distinctly. Mark modeled counterexample steps and display analysis bounds and termination.

Use native dialogs for the launcher and confirmation. Keep confirmation phrases, authorization checks and server feedback in the existing command paths. Command search indexes route labels and groups visible to the current operator. Use semantic controls, visible focus, labeled inputs and live feedback. Preserve values at compact widths through wrapping, scrolling tables and the expanded digest control. Reduced-motion preferences shorten transitions.

The tokens and primitives live in [styles.css](../../frontend/src/styles.css) and [ui.tsx](../../frontend/src/ui.tsx). The navigation model and launcher live in [navigation.tsx](../../frontend/src/navigation.tsx).
