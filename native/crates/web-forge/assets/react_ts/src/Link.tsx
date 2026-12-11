import type { MouseEvent, ReactNode } from "react";
import { internal, navigate } from "./routing";

type Props = { href: string; className?: string; current?: boolean; children: ReactNode };

export function Link({ href, className, current, children }: Props) {
  const route = internal(href);
  const external = href.startsWith("https://");
  const onClick = (event: MouseEvent<HTMLAnchorElement>) => {
    if (route && !event.metaKey && !event.ctrlKey && !event.shiftKey && event.button === 0) {
      event.preventDefault();
      navigate(route);
    }
  };
  return (
    <a
      href={route ?? href}
      className={className}
      aria-current={current ? "page" : undefined}
      rel={external ? "noopener noreferrer external" : undefined}
      onClick={onClick}
    >
      {children}
    </a>
  );
}
