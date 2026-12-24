# Moby Market analytics demo

Run the portfolio and risk cards locally with synthetic data. Nothing is deployed.
Privacy is mock-only. There is no wallet connection, signing, or trading.

From the repository root with Node 22 or 24:

```sh
cd examples/analytics-demo
npm install
npm run dev
```

Open the loopback address printed by Vite. Select Risk, switch to Portfolio,
sort by Allocation and open Demo asset 2. Its portfolio weight is 35%.

## Checks

```sh
npm run build
npx playwright install chromium
npm test
```

Alternatively, set CHROMIUM_PATH to an existing Chromium executable instead of
downloading one. The browser test starts Vite on 127.0.0.1:4178 and blocks
requests to other origins.

This entry point is intentionally separate from the full frontend, which still
needs its routes and wallet dependencies restored. Vite copies the existing
cards and UI components into an ignored directory when it starts so that
imports resolve against this package. Restart Vite after editing those sources.
