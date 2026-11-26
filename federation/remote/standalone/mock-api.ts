import type { ExtensionApiFetch } from "@zerpto/ui/extension";

/**
 * Stands in for the platform API. No page calls it yet, so every request is answered `404`. Add
 * canned answers here with the first call.
 */
export const mockApiFetch: ExtensionApiFetch = async () =>
  new Response(JSON.stringify({ error: { message: "Not mocked" } }), {
    status: 404,
    headers: { "Content-Type": "application/json" },
  });
