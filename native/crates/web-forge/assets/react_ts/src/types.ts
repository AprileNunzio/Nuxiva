export type Action = { label: string; href: string };
export type Item = { title: string; text: string };
export type Picture = { src: string; alt: string };
export type Plan = { name: string; price: string; features?: string[]; action?: Action | null };

export type Block =
  | { kind: "hero"; heading: string; text?: string; action?: Action | null }
  | { kind: "text"; heading?: string; paragraphs: string[] }
  | { kind: "features"; heading?: string; items: Item[] }
  | { kind: "gallery"; heading?: string; images: Picture[] }
  | { kind: "faq"; heading?: string; items: Item[] }
  | { kind: "pricing"; heading?: string; plans: Plan[] }
  | { kind: "quote"; text: string; author?: string }
  | { kind: "contact"; heading?: string; email?: string; phone?: string; address?: string };

export type Page = { slug: string; title: string; nav?: boolean; blocks: Block[] };

export type Site = {
  title: string;
  lang?: string;
  description?: string;
  footer?: string;
  pages: Page[];
};
