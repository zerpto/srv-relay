import path from "node:path";
import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  devIndicators: false,
  poweredByHeader: false,
  // Keeps `next dev` from writing its own blocks into AGENTS.md and CLAUDE.md.
  agentRules: false,
  // The monorepo root lets Turbopack resolve the linked package (../../web.ui). The scripts run
  // from this directory.
  turbopack: { root: path.join(process.cwd(), "../..") },
};

export default nextConfig;
