// Refreshes site/content/versions.json from the public registries and from the
// CHANGELOG.md of each tool's GitHub repository (English only, by design).
//
// Design rules:
// - never fails the caller: on any network/parse error the committed value is kept
// - the whole CHANGELOG.md is re-parsed each time (idempotent, no incremental state)
// - writes only when something really changed (no timestamp, stable key order)
// - VERSIONS_OFFLINE=1 skips the network entirely
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const OUTPUT = join(
	dirname(fileURLToPath(import.meta.url)),
	"..",
	"content",
	"versions.json",
);
const TIMEOUT_MS = 4000;
const USER_AGENT = "version-refresh/1.0";

const TOOLS = {
	standardizer: {
		repository: "BezotCorp/standardizer",
		registry: { kind: "crate", name: "standardizer" },
	},
	"standardizer-common": {
		repository: "BezotCorp/standardizer-common",
		registry: { kind: "crate", name: "standardizer-common" },
	},
	"standardizer-generate-data": {
		repository: "BezotCorp/standardizer-generate-data",
		registry: { kind: "crate", name: "standardizer-generate-data" },
	},
	"bezotcorp-ai": {
		repository: "BezotCorp/vscode-extension-ai",
		registry: {
			kind: "extension",
			publisher: "bezotcorp",
			name: "bezotcorp-ai",
		},
	},
};

async function request(url, init = {}) {
	const response = await fetch(url, {
		...init,
		headers: { "User-Agent": USER_AGENT, ...(init.headers ?? {}) },
		signal: AbortSignal.timeout(TIMEOUT_MS),
	});
	if (!response.ok) {
		throw new Error(`${url} -> HTTP ${response.status}`);
	}
	return response;
}

async function crateVersion({ name }) {
	const data = await (
		await request(`https://crates.io/api/v1/crates/${name}`)
	).json();
	return data.crate.max_stable_version ?? data.crate.newest_version;
}

async function marketplaceVersion({ publisher, name }) {
	const data = await (
		await request(
			"https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery",
			{
				method: "POST",
				headers: {
					"Content-Type": "application/json",
					Accept: "application/json;api-version=3.0-preview.1",
				},
				body: JSON.stringify({
					filters: [
						{ criteria: [{ filterType: 7, value: `${publisher}.${name}` }] },
					],
					flags: 914,
				}),
			},
		)
	).json();
	return data.results[0].extensions[0].versions[0].version;
}

async function openVsxVersion({ publisher, name }) {
	const data = await (
		await request(`https://open-vsx.org/api/${publisher}/${name}`)
	).json();
	return data.version;
}

async function firstSuccess(label, attempts) {
	for (const attempt of attempts) {
		try {
			const value = await attempt();
			if (value !== undefined && value !== null && value !== "") {
				return value;
			}
		} catch (error) {
			console.warn(`versions: ${label}: ${error.message}`);
		}
	}
	return undefined;
}

// Strips the markdown that conventional-changelog puts in commit messages so
// the stored text is plain and can be rendered as a text node.
function toPlainText(markdown) {
	return markdown
		.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
		.replace(/\*\*([^*]+)\*\*/g, "$1")
		.replace(/`([^`]+)`/g, "$1")
		.replace(/\s+/g, " ")
		.trim();
}

// Two heading styles coexist: the generated one, "## [1.2.0](compare-url) (2026-11-29)",
// and the hand-written one, "## 1.0.1 - 2026-11-20".
const RELEASE_HEADINGS = [
	/^#{1,2}\s+\[?v?(\d+\.\d+\.\d+[0-9A-Za-z.+-]*)\]?(?:\([^)]*\))?\s*\((\d{4}-\d{2}-\d{2})\)\s*$/,
	/^#{1,2}\s+v?(\d+\.\d+\.\d+[0-9A-Za-z.+-]*)\s+-\s+(\d{4}-\d{2}-\d{2})\s*$/,
];
const SECTION_HEADING = /^#{3,4}\s+(.+?)\s*$/;
const ITEM = /^[-*]\s+(.*)$/;
const TRAILING_COMMIT = /\s*\(\[([0-9a-f]{7,40})\]\([^)]*\)\)\s*$/;

export function parseChangelog(markdown) {
	const releases = [];
	let release;
	let section;

	for (const line of markdown.split(/\r?\n/)) {
		const heading = RELEASE_HEADINGS.map((pattern) => pattern.exec(line)).find(Boolean);
		if (heading) {
			release = { version: heading[1], date: heading[2], sections: [] };
			releases.push(release);
			section = undefined;
			continue;
		}
		if (!release) {
			continue;
		}
		const sectionHeading = SECTION_HEADING.exec(line);
		if (sectionHeading) {
			section = { title: sectionHeading[1], items: [] };
			release.sections.push(section);
			continue;
		}
		const item = ITEM.exec(line);
		if (item && section) {
			const commit = TRAILING_COMMIT.exec(item[1]);
			const text = toPlainText(item[1].replace(TRAILING_COMMIT, ""));
			if (text) {
				section.items.push(commit ? { text, hash: commit[1] } : { text });
			}
		}
	}

	return releases.filter((entry) => entry.sections.length > 0);
}

async function fetchChangelog(repository) {
	const response = await request(
		`https://raw.githubusercontent.com/${repository}/main/CHANGELOG.md`,
	);
	const releases = parseChangelog(await response.text());
	return releases.length > 0 ? releases : undefined;
}

function readCurrent() {
	if (!existsSync(OUTPUT)) {
		return {};
	}
	try {
		return JSON.parse(readFileSync(OUTPUT, "utf8"));
	} catch {
		return {};
	}
}

async function refreshTool(id, definition, previous = {}) {
	const { registry, repository } = definition;
	const versionAttempts =
		registry.kind === "crate"
			? [() => crateVersion(registry)]
			: [() => marketplaceVersion(registry), () => openVsxVersion(registry)];

	const [version, changelog] = await Promise.all([
		firstSuccess(`${id} version`, versionAttempts),
		firstSuccess(`${id} changelog`, [() => fetchChangelog(repository)]),
	]);

	return {
		repository,
		version: version ?? previous.version,
		changelog: changelog ?? previous.changelog ?? [],
	};
}

async function main() {
	const current = readCurrent();
	const tools = { ...(current.tools ?? {}) };

	if (process.env.VERSIONS_OFFLINE !== "1") {
		const refreshed = await Promise.all(
			Object.entries(TOOLS).map(async ([id, definition]) => [
				id,
				await refreshTool(id, definition, tools[id]),
			]),
		);
		for (const [id, tool] of refreshed) {
			tools[id] = tool;
		}
	}

	const sorted = Object.fromEntries(
		Object.entries(tools).sort(([a], [b]) => a.localeCompare(b)),
	);
	const serialized = `${JSON.stringify({ tools: sorted }, null, "\t")}\n`;

	if (!existsSync(OUTPUT) || readFileSync(OUTPUT, "utf8") !== serialized) {
		writeFileSync(OUTPUT, serialized);
		console.log("versions: updated", OUTPUT);
	} else {
		console.log("versions: unchanged");
	}
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	main().catch((error) => {
		console.warn(`versions: skipped (${error.message})`);
	});
}
