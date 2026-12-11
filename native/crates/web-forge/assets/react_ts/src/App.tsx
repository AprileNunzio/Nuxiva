import { useEffect } from "react";
import content from "./content.json";
import type { Site } from "./types";
import { Section } from "./Blocks";
import { Link } from "./Link";
import { useSlug } from "./routing";

const site = content as Site;

export function App() {
  const slug = useSlug();
  const page = site.pages.find((p) => p.slug === slug) ?? site.pages.find((p) => p.slug === "index");
  useEffect(() => {
    document.title = !page || page.slug === "index" ? site.title : `${page.title} · ${site.title}`;
  }, [page]);
  return (
    <>
      <a className="skip" href="#contenuto">
        Vai al contenuto
      </a>
      <header>
        <Link href="index.html" className="brand">
          {site.title}
        </Link>
        <nav aria-label="principale">
          <ul>
            {site.pages
              .filter((p) => p.nav !== false)
              .map((p) => (
                <li key={p.slug}>
                  <Link href={`${p.slug}.html`} current={p.slug === page?.slug}>
                    {p.title}
                  </Link>
                </li>
              ))}
          </ul>
        </nav>
      </header>
      <main id="contenuto">
        {page?.blocks.map((block, index) => (
          <Section key={`${page.slug}-${index}`} block={block} index={index} />
        ))}
      </main>
      <footer>
        <p>{site.footer || site.title}</p>
      </footer>
    </>
  );
}
