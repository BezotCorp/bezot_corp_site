import { Link } from 'react-router-dom';
import { useSite } from '../application/use-site';

type Props = {
  props?: Readonly<Record<string, unknown>>;
};

type Card = {
  title: string;
  text: string;
  tool?: string;
  href?: string;
};

function isOptionalString(value: unknown) {
  return value === undefined || typeof value === 'string';
}

function isCard(value: unknown): value is Card {
  if (!value || typeof value !== 'object') {
    return false;
  }

  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.title === 'string' &&
    typeof candidate.text === 'string' &&
    isOptionalString(candidate.tool) &&
    isOptionalString(candidate.href)
  );
}

function CardTitle({ title, href }: { title: string; href?: string }) {
  if (!href) {
    return <h2>{title}</h2>;
  }

  return (
    <h2>
      {href.startsWith('/') ? (
        <Link to={href}>{title}</Link>
      ) : (
        <a href={href} rel="noopener">
          {title}
        </a>
      )}
    </h2>
  );
}

export function CardGridBlock({ props }: Props) {
  const site = useSite();
  const source = Array.isArray(props?.items) ? props.items : Array.isArray(props?.cards) ? props.cards : [];
  const items = source.filter(isCard);

  if (!items.length) {
    return null;
  }

  return (
    <section>
      {items.map((item) => {
        const version = item.tool ? site.content.versions.tools[item.tool]?.version : undefined;

        return (
          <article key={item.title}>
            <CardTitle title={item.title} href={item.href} />
            {version ? <p className="version-badge">v{version}</p> : null}
            <p>{item.text}</p>
          </article>
        );
      })}
    </section>
  );
}
