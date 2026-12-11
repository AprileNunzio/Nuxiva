import type { Action, Block, Item } from "./types";
import { Link } from "./Link";

function Paragraphs({ text }: { text: string }) {
  return (
    <>
      {text
        .split("\n\n")
        .map((part) => part.trim())
        .filter(Boolean)
        .map((part, index) => (
          <p key={index}>{part}</p>
        ))}
    </>
  );
}

function Heading({ text }: { text?: string | undefined }) {
  return text ? <h2>{text}</h2> : null;
}

function Button({ action }: { action?: Action | null | undefined }) {
  return action ? (
    <Link href={action.href} className="button">
      {action.label}
    </Link>
  ) : null;
}

function Cards({ items }: { items: Item[] }) {
  return (
    <div className="grid">
      {items.map((item) => (
        <article className="card" key={item.title}>
          <h3>{item.title}</h3>
          <Paragraphs text={item.text} />
        </article>
      ))}
    </div>
  );
}

function dial(phone: string): string {
  return phone.replace(/[^0-9+]/g, "");
}

function Body({ block }: { block: Block }) {
  switch (block.kind) {
    case "hero":
      return (
        <>
          <h1>{block.heading}</h1>
          <Paragraphs text={block.text ?? ""} />
          <Button action={block.action} />
        </>
      );
    case "text":
      return (
        <>
          <Heading text={block.heading} />
          {block.paragraphs.map((p, index) => (
            <Paragraphs key={index} text={p} />
          ))}
        </>
      );
    case "features":
      return (
        <>
          <Heading text={block.heading} />
          <Cards items={block.items} />
        </>
      );
    case "gallery":
      return (
        <>
          <Heading text={block.heading} />
          <div className="grid">
            {block.images.map((image) => (
              <figure key={image.src}>
                <img src={image.src} alt={image.alt} loading="lazy" decoding="async" referrerPolicy="no-referrer" />
                <figcaption>{image.alt}</figcaption>
              </figure>
            ))}
          </div>
        </>
      );
    case "faq":
      return (
        <>
          <Heading text={block.heading} />
          {block.items.map((item) => (
            <details key={item.title}>
              <summary>{item.title}</summary>
              <Paragraphs text={item.text} />
            </details>
          ))}
        </>
      );
    case "pricing":
      return (
        <>
          <Heading text={block.heading} />
          <div className="grid">
            {block.plans.map((plan) => (
              <article className="card plan" key={plan.name}>
                <h3>{plan.name}</h3>
                <p className="price">{plan.price}</p>
                <ul>
                  {(plan.features ?? []).map((feature) => (
                    <li key={feature}>{feature}</li>
                  ))}
                </ul>
                <Button action={plan.action} />
              </article>
            ))}
          </div>
        </>
      );
    case "quote":
      return (
        <blockquote>
          <Paragraphs text={block.text} />
          {block.author ? <cite>{block.author}</cite> : null}
        </blockquote>
      );
    case "contact":
      return (
        <>
          <Heading text={block.heading} />
          <address>
            {block.email ? (
              <p>
                <a href={`mailto:${block.email}`}>{block.email}</a>
              </p>
            ) : null}
            {block.phone ? (
              <p>
                <a href={`tel:${dial(block.phone)}`}>{block.phone}</a>
              </p>
            ) : null}
            {block.address ? <p>{block.address}</p> : null}
          </address>
        </>
      );
  }
}

export function Section({ block, index }: { block: Block; index: number }) {
  return (
    <section id={`s${index}`} className={block.kind}>
      <Body block={block} />
    </section>
  );
}
