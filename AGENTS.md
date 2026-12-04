# gpui-components

A library of GPUI components that extend Ely.

## Commands

- Prepare dependencies: `just setup`.
- Full checks: `just check`. Tests: `just test [name]`. Coverage: `just coverage`.
- Open an example: `just example column_tree`.
- List the GPUI scene for an example with `just screenshots <example> list`.
- Render a scene to `<example>.png` without a display using `gpui-screenshots`
  through `just screenshots <example> capture <directory>`.
- On Linux run cargo commands through `just`: its recipes find libraries whose
  `-dev` packages are not installed.

## Contracts

- Before adding a component, check that Ely and gpui-kit have none that fits.
- Read every color, size and font from Ely's theme. Use Ely's primitives where
  one exists, such as `Disclosure`.
- Components are controlled: the owner keeps state such as what is open and
  selected, and hears every change.
- Draw only rows in view in any list.
- Pin `ely-core` and the exact `gpui-pre` release it requires. The two cannot
  mix with another GPUI release in one app.
- Keep the public API small and documented; `missing_docs` is an error.
- For executable behavior changes, add or update meaningful behavioral tests and apply the coverage scope and metrics in the `programming` skill.
  Render before and after at the same scene, size, and theme. Use
  `agent-snip image diff <before.png> <after.png>` to compare and inspect the
  PNGs. Use `agent-snip screen capture` to verify OS window behavior. Refresh
  the affected component's image in `docs/`.
- One directory per component under `src/`, one example per component.
- Update `README.md` with any public API change.
- Never commit private internal domains, hostnames or credentials.
