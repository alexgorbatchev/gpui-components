# gpui-components

A library of GPUI components that extend Ely.

## Commands

- Prepare dependencies: `just setup`.
- Full checks: `just check`. Tests: `just test [name]`. Coverage: `just coverage`.
- Open an example: `just example column_tree`.
- Draw an example without a display: `just screenshot column_tree <file.png>`.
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
- Runtime changes need behavioral tests and at least 90% line and function
  coverage. Inspect a fresh screenshot of each changed component, and refresh
  its image in `docs/`.
- One directory per component under `src/`, one example per component.
- Update `README.md` with any public API change.
- Never commit private internal domains, hostnames or credentials.
