import { useLocation } from 'react-router-dom';
import { useSite } from '../application/use-site';

type Props = {
  props?: Readonly<Record<string, unknown>>;
};

function getString(value: unknown) {
  return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function getLimit(value: unknown) {
  return typeof value === 'number' && Number.isFinite(value) && value > 0 ? Math.floor(value) : undefined;
}

function toAnchor(tool: string, version: string) {
  return `${tool}-v${version.replace(/[^0-9A-Za-z]+/g, '-')}`;
}

function getFlag(value: unknown) {
  return value === true;
}

// The changelog comes straight from each repository's CHANGELOG.md and is not
// translated, so the list is declared as English whatever the page language.
export function ToolChangelogBlock({ props }: Props) {
  const site = useSite();
  const location = useLocation();
  const locale = site.getActiveLocale(location.pathname);

  const title = getString(props?.title);
  const toolId = getString(props?.tool);
  const tool = site.content.versions.tools[toolId ?? ''];

  if (!title || !toolId || !tool || tool.changelog.length === 0) {
    return null;
  }

  const releases = tool.changelog.slice(0, getLimit(props?.limit));
  const fullLabel = getString(props?.fullLabel);
  const fullLink = fullLabel ? (
    <p>
      <a href={`https://github.com/${tool.repository}/blob/main/CHANGELOG.md`} hrefLang="en" rel="noopener">
        {fullLabel}
      </a>
    </p>
  ) : null;

  if (getFlag(props?.versionsOnly)) {
    const formatDate = new Intl.DateTimeFormat(locale, {
      year: 'numeric',
      month: 'long',
      day: 'numeric',
    });

    return (
      <section aria-label={title}>
        <h2>{title}</h2>
        <ul className="version-list">
          {releases.map((release) => (
            <li key={release.version}>
              <strong>v{release.version}</strong>{' '}
              <time dateTime={release.date}>{formatDate.format(new Date(release.date))}</time>
            </li>
          ))}
        </ul>
        {fullLink}
      </section>
    );
  }

  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <div lang="en" className="changelog">
        {releases.map((release) => (
          <div key={release.version} id={toAnchor(toolId, release.version)} className="changelog-release">
            <h3>
              v{release.version} <time dateTime={release.date}>{release.date}</time>
            </h3>
            {release.sections.map((section) => (
              <div key={section.title}>
                <h4>{section.title}</h4>
                <ul>
                  {section.items.map((item) => (
                    <li key={item.hash ?? item.text}>
                      {item.text}
                      {item.hash ? (
                        <>
                          {' '}
                          <a href={`https://github.com/${tool.repository}/commit/${item.hash}`} rel="noopener">
                            {item.hash}
                          </a>
                        </>
                      ) : null}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        ))}
      </div>
      {fullLink}
    </section>
  );
}
