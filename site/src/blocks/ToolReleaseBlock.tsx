import { useLocation } from 'react-router-dom';
import { useSite } from '../application/use-site';

type Props = {
  props?: Readonly<Record<string, unknown>>;
};

function getString(value: unknown) {
  return typeof value === 'string' && value.length > 0 ? value : undefined;
}

export function ToolReleaseBlock({ props }: Props) {
  const site = useSite();
  const location = useLocation();
  const locale = site.getActiveLocale(location.pathname);

  const title = getString(props?.title);
  const tool = site.content.versions.tools[getString(props?.tool) ?? ''];
  const install = getString(props?.install);
  const linkUrl = getString(props?.linkUrl);
  const linkLabel = getString(props?.linkLabel);
  const docLabel = getString(props?.docLabel);

  if (!title || !tool) {
    return null;
  }

  const latest = tool.changelog[0];

  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <p>
        <strong>v{tool.version}</strong>
        {latest && latest.version === tool.version ? (
          <>
            {' '}
            <time dateTime={latest.date}>
              {new Intl.DateTimeFormat(locale, {
                year: 'numeric',
                month: 'long',
                day: 'numeric',
              }).format(new Date(latest.date))}
            </time>
          </>
        ) : null}
      </p>
      {install ? (
        <pre>
          <code>{install}</code>
        </pre>
      ) : null}
      {linkUrl && linkLabel ? (
        <p>
          <a href={linkUrl} rel="noopener">
            {linkLabel}
          </a>
        </p>
      ) : null}
      {docLabel ? (
        <p>
          <a href={`https://github.com/${tool.repository}#readme`} hrefLang="en" rel="noopener">
            {docLabel}
          </a>
        </p>
      ) : null}
    </section>
  );
}
