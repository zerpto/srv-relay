/**
 * Builds the federated UI (`remote/`) into `public/mf/`, which Next.js serves.
 *
 * `STANDALONE=true` is the mock host instead: its own Rsbuild server (or static build in
 * `dist-standalone/`) with fallback copies of the shared libraries, without Next.js or the web app.
 */
import { pluginModuleFederation } from "@module-federation/rsbuild-plugin";
import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";
import tailwindcss from "@tailwindcss/postcss";
import { remoteName, remoteShared, ROUTES_EXPOSE } from "@zerpto/ui/federation";
import extension from "./extension.json" with { type: "json" };

const standalone = process.env.STANDALONE === "true";

export default defineConfig({
  // Hosted: also under `--watch`, because a production web app can load production builds only.
  mode: standalone ? undefined : "production",
  plugins: [
    pluginReact(),
    pluginModuleFederation({
      name: remoteName(extension.key),
      exposes: { [ROUTES_EXPOSE]: "./remote/Routes.tsx" },
      // Hosted, no shared library is bundled; the host provides them all.
      shared: remoteShared({ fallback: standalone }),
      dts: false,
    }),
  ],
  source: {
    // The host never loads the entry, only the exposed module.
    entry: { index: standalone ? "./remote/standalone/index.ts" : "./remote/hosted.ts" },
    tsconfigPath: "./tsconfig.remote.json",
  },
  resolve: { dedupe: ["react", "react-dom", "@headlessui/react", "@heroicons/react", "clsx"] },
  html: {
    title: `Standalone: ${extension.key}`,
    // `assetPrefix: "auto"` makes the page's asset URLs relative; this keeps deep links working.
    tags: [{ tag: "base", attrs: { href: "/" }, head: true, append: false }],
  },
  server: {
    // Rsbuild would copy `public/`, which holds the hosted output, into the output.
    publicDir: false,
    // Used by the standalone run only.
    port: Number(process.env.PORT) || extension.port,
    strictPort: true,
  },
  // Modules compiled on demand fail to load across a federated boundary (and on the first
  // standalone load).
  dev: { assetPrefix: "auto", lazyCompilation: false },
  tools: {
    // The host loads no page.
    htmlPlugin: standalone ? {} : false,
    // Here and not in a postcss.config file, which Next.js would read too.
    postcss: {
      postcssOptions: {
        plugins: [
          tailwindcss(),
          {
            // Writes the extension key into the scope selector of `remote/styles.css`.
            postcssPlugin: "zerpto-extension-key",
            Rule(rule: { selector: string }) {
              if (rule.selector.includes("__EXTENSION_KEY__")) {
                rule.selector = rule.selector.replaceAll("__EXTENSION_KEY__", extension.key);
              }
            },
          },
        ],
      },
    },
  },
  output: {
    // Chunks load relative to wherever the host fetched the remote from.
    assetPrefix: "auto",
    // Kept apart so a standalone build is never deployed for the host.
    distPath: { root: standalone ? "dist-standalone" : "public/mf" },
  },
});
