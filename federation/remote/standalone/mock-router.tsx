import type { ExtensionLinkProps, ExtensionNavigate } from "@zerpto/ui/extension";
import { useSyncExternalStore } from "react";

const CHANGE = "mock-navigation";

export const navigate: ExtensionNavigate = (href, options) => {
  window.history[options?.replace ? "replaceState" : "pushState"](null, "", href);
  window.dispatchEvent(new Event(CHANGE));
};

export function MockLink({ href, replace, onClick, ...props }: ExtensionLinkProps) {
  return (
    <a
      {...props}
      href={href}
      onClick={(event) => {
        onClick?.(event);
        const modified = event.metaKey || event.ctrlKey || event.shiftKey || event.altKey;
        if (event.defaultPrevented || event.button !== 0 || modified) return;
        event.preventDefault();
        navigate(href, { replace });
      }}
    />
  );
}

function subscribe(onChange: () => void) {
  window.addEventListener("popstate", onChange);
  window.addEventListener(CHANGE, onChange);
  return () => {
    window.removeEventListener("popstate", onChange);
    window.removeEventListener(CHANGE, onChange);
  };
}

export function useLocation() {
  const path = useSyncExternalStore(subscribe, () => window.location.pathname);
  const search = useSyncExternalStore(subscribe, () => window.location.search);
  return { path, search };
}
