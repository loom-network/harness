# Harness dashboard

This is an independent addon. Keep authentication, routes, session state, chart history
and presentation inside this directory. Use the Harness SDK for game permissions,
storage and operations. Keep the host bridge generic.

Use React and Vite, Tailwind CSS v4 with the Vite plugin, Zod contracts, TanStack Query,
TanStack Table, TanStack Router file routes and ShadCN components. Use the checked-in
Bun lockfile. Keep the stack verifier in the Vite configuration and run it for CI.
Keep application files below 300 lines.

Prefer utility classes in React for layout, responsive styling, typography, spacing and
states. Use the Tailwind v4 theme for shared tokens and custom CSS for specific visual
effects. Add reusable controls through the ShadCN registry and keep the generated
components under web/src/components/ui. Do not edit the generated route tree by hand.
Do not store tokens in localStorage, query parameters or logged application data.

Run `bun install --frozen-lockfile` and `bun run check` under web. Test the addon
against an isolated proxy before deploying. Keep both the login flow and the public
status route usable on narrow screens.
