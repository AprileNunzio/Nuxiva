import { useEffect, useState } from "react";

export function pathOf(slug: string): string {
  return slug === "index" ? "/" : `/${slug}`;
}

export function slugOf(path: string): string {
  const clean = path.replace(/\/+$/, "").replace(/^\//, "");
  return clean === "" ? "index" : clean.replace(/\.html$/, "");
}

export function internal(href: string): string | null {
  const match = /^([a-z0-9-]+)\.html$/.exec(href);
  return match?.[1] ? pathOf(match[1]) : null;
}

export function navigate(path: string): void {
  if (window.location.pathname !== path) {
    window.history.pushState(null, "", path);
    window.dispatchEvent(new PopStateEvent("popstate"));
    window.scrollTo({ top: 0 });
  }
}

export function useSlug(): string {
  const [slug, setSlug] = useState(() => slugOf(window.location.pathname));
  useEffect(() => {
    const update = () => setSlug(slugOf(window.location.pathname));
    window.addEventListener("popstate", update);
    return () => window.removeEventListener("popstate", update);
  }, []);
  return slug;
}
