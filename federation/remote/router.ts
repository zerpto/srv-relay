import { BASE_ROUTE } from "./extension";

export type Route = { page: "overview" } | { page: "not-found" };

/** App paths of the extension's pages. Build every link with these. */
export const paths = {
  overview: BASE_ROUTE,
};

/** Which page the host's current pathname asks for. */
export function matchRoute(path: string): Route {
  const clean = path.replace(/\/+$/, "") || "/";
  return clean === BASE_ROUTE ? { page: "overview" } : { page: "not-found" };
}
