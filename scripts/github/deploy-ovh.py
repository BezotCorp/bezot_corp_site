import base64
import hashlib
import hmac
import json
import os
import re
import stat
import sys
import uuid
from contextlib import contextmanager
from pathlib import Path
from errno import ENOENT

import paramiko

HOST = "ftp.cluster129.hosting.ovh.net"
FINGERPRINT = "DTQYo+GOA5ncfUmCJVivj459wuB7bSFU66FLvYhys+I"
PRIVATE = "deployment-state"
SITEMAP = PRIVATE + "/sitemap.json"
INVENTORY = PRIVATE + "/website-files.json"
LEGACY = "www/.ftp-deploy-sync-state.json"
DIST = Path("site/prebuild/dist")
LIMIT = 16 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class PinnedHost(paramiko.MissingHostKeyPolicy):
    def missing_host_key(self, client, hostname, key):
        digest = base64.b64encode(
            hashlib.sha256(key.asbytes()).digest()
        ).decode().rstrip("=")

        require(
            hostname == HOST
            and key.get_name() == "ssh-ed25519"
            and hmac.compare_digest(digest, FINGERPRINT),
            "OVH SSH host key does not match the official cluster 129 ED25519 fingerprint",
        )


@contextmanager
def connection():
    require(os.environ["OVH_FTP_SERVER"] == HOST, "Unexpected OVH server")

    with paramiko.SSHClient() as client:
        client.set_missing_host_key_policy(PinnedHost())
        client.connect(
            HOST,
            port=22,
            username=os.environ["OVH_FTP_USERNAME"],
            password=os.environ["OVH_FTP_PASSWORD"],
            look_for_keys=False,
            allow_agent=False,
            timeout=30,
            banner_timeout=30,
            auth_timeout=30,
            disabled_algorithms={"keys": [
                "ssh-rsa",
                "rsa-sha2-256",
                "rsa-sha2-512",
                "ecdsa-sha2-nistp256",
                "ecdsa-sha2-nistp384",
                "ecdsa-sha2-nistp521",
                "ssh-dss",
            ]},
        )

        with client.open_sftp() as sftp:
            sftp.get_channel().settimeout(120)
            yield sftp


def attrs(sftp, path):
    try:
        return sftp.lstat(path)
    except OSError as error:
        if error.errno == ENOENT:
            return None
        raise


def directory(sftp, path, create=False):
    info = attrs(sftp, path)

    if info is None and create:
        sftp.mkdir(path, mode=0o700 if path == PRIVATE else 0o755)
        info = attrs(sftp, path)

    if info is None:
        return False

    require(stat.S_ISDIR(info.st_mode), f"Not a real directory: {path}")
    return True


def regular(sftp, path):
    info = attrs(sftp, path)

    if info is not None:
        require(stat.S_ISREG(info.st_mode), f"Not a regular file: {path}")

    return info


def safe_name(name):
    require(
        isinstance(name, str)
        and name
        and "\\" not in name
        and not any(ord(c) < 32 or ord(c) == 127 for c in name),
        f"Invalid managed path: {name!r}",
    )

    parts = name.split("/")

    require(
        all(
            p not in ("", ".", "..", "node_modules")
            and not p.startswith(".git")
            for p in parts
        )
        and parts[0] != ".ftp-deploy-sync-state.json",
        f"Invalid managed path: {name!r}",
    )

    return name


def parents(sftp, name, create=False):
    current = "www"
    require(directory(sftp, current), "Missing www")

    for part in name.split("/")[:-1]:
        current += "/" + part

        if not directory(sftp, current, create):
            return False

    return True


def read_remote(sftp, path):
    info = regular(sftp, path)

    if info is None:
        return None

    require(info.st_size <= LIMIT, f"State file too large: {path}")

    with sftp.open(path, "rb") as source:
        data = source.read(LIMIT + 1)

    require(len(data) <= LIMIT, f"State file too large: {path}")
    return data


def unique_object(pairs):
    result = {}

    for key, value in pairs:
        require(key not in result, f"Duplicate JSON key: {key}")
        result[key] = value

    return result


def decode(data):
    return json.loads(data, object_pairs_hook=unique_object)


def encode(data):
    return (json.dumps(data, sort_keys=True, indent=2) + "\n").encode()


def valid_hash(value):
    return (
        isinstance(value, str)
        and re.fullmatch(r"[a-f0-9]{64}", value) is not None
    )


def ownership(sftp):
    data = read_remote(sftp, INVENTORY)

    if data is not None:
        document = decode(data)

        require(
            document["schema_version"] == 1
            and isinstance(document["files"], dict),
            "Invalid SFTP inventory",
        )

        files = document["files"]

        for name, hashes in files.items():
            safe_name(name)

            require(
                isinstance(hashes, list)
                and hashes
                and all(map(valid_hash, hashes)),
                f"Invalid inventory digest: {name}",
            )

        return files

    data = read_remote(sftp, LEGACY)

    require(
        data is not None,
        "Missing FTP inventory; refusing automatic migration",
    )

    document = decode(data)

    require(
        document["version"] == "1.0.0"
        and isinstance(document["data"], list),
        "Unsupported FTP inventory",
    )

    files = {}

    for entry in document["data"]:
        if entry["type"] == "folder":
            continue

        require(entry["type"] == "file", "Unknown FTP inventory entry")

        name = safe_name(entry["name"])

        require(
            name not in files and valid_hash(entry["hash"]),
            f"Invalid FTP entry: {name}",
        )

        files[name] = [entry["hash"]]

    return files


def hash_stream(source):
    digest = hashlib.sha256()

    while chunk := source.read(1024 * 1024):
        digest.update(chunk)

    return digest.hexdigest()


def remote_hash(sftp, path):
    if regular(sftp, path) is None:
        return None

    with sftp.open(path, "rb") as source:
        return hash_stream(source)


def website_hash(sftp, name):
    if not parents(sftp, name):
        return None

    return remote_hash(sftp, "www/" + name)


@contextmanager
def staging(sftp):
    path = PRIVATE + "/sftp-" + uuid.uuid4().hex
    sftp.mkdir(path, mode=0o700)

    try:
        yield path
    finally:
        # Only this invocation's private scratch directory is removed.
        for entry in sftp.listdir_attr(path):
            require(
                stat.S_ISREG(entry.st_mode),
                "Unexpected scratch entry",
            )
            sftp.remove(path + "/" + entry.filename)

        sftp.rmdir(path)


def write_new(sftp, path, data):
    with sftp.open(path, "wx") as output:
        output.write(data)


def probe(sftp, stage):
    source = stage + "/source"
    target = stage + "/target"

    write_new(sftp, source, b"source")
    write_new(sftp, target, b"target")

    try:
        sftp.rename(source, target)
    except OSError:
        pass
    else:
        raise RuntimeError(
            "Standard SFTP rename unexpectedly overwrote a file"
        )

    require(
        read_remote(sftp, source) == b"source"
        and read_remote(sftp, target) == b"target",
        "Non-overwriting rename probe failed",
    )

    sftp.posix_rename(source, target)

    require(
        read_remote(sftp, target) == b"source"
        and attrs(sftp, source) is None,
        "Atomic replacement probe failed",
    )


def persist(sftp, stage, target, data):
    require(len(data) <= LIMIT, "State exceeds size limit")

    temp = stage + "/" + uuid.uuid4().hex
    write_new(sftp, temp, data)
    sftp.chmod(temp, 0o600)

    require(
        read_remote(sftp, temp) == data,
        "State upload verification failed",
    )

    if regular(sftp, target) is None:
        sftp.rename(temp, target)
    else:
        sftp.posix_rename(temp, target)

    require(
        read_remote(sftp, target) == data,
        "State replacement verification failed",
    )


def previous_state(sftp):
    data = read_remote(sftp, SITEMAP)

    if data is not None:
        return data

    metadata = json.loads(
        Path("site/content/website-metadata.json").read_text(
            encoding="utf-8"
        )
    )

    return encode({
        "schema_version": 1,
        "site": metadata["baseUrl"],
        "routes": {},
    })


def local_files():
    require(
        DIST.is_dir() and not DIST.is_symlink(),
        "Missing production output",
    )

    result = {}

    for path in DIST.rglob("*"):
        require(
            not path.is_symlink(),
            f"Symbolic link in production output: {path}",
        )

        name = safe_name(path.relative_to(DIST).as_posix())

        if path.is_dir():
            continue

        require(path.is_file(), f"Unexpected production output: {path}")

        with path.open("rb") as source:
            result[name] = hash_stream(source)

    require(
        "index.html" in result or "sitemap.xml" in result,
        "Invalid production output",
    )

    return result


def publish(sftp, stage, state_dir, old):
    candidate = (state_dir / "candidate.json").read_bytes()
    require(len(candidate) <= LIMIT, "Publication candidate too large")
    decode(candidate)

    previous = (state_dir / "previous.json").read_bytes()

    require(
        previous_state(sftp) == previous,
        "Publication state changed since assembly",
    )

    desired = local_files()
    actual = {}

    for name in sorted(set(old) | set(desired)):
        digest = website_hash(sftp, name)

        require(
            digest is None or digest in old.get(name, []),
            f"Unmanaged or externally modified file: {name}",
        )

        actual[name] = digest

    # Persist a recovery inventory before the first website mutation.
    # After an interrupted run either the old or the new file is recognized.
    journal = {}

    for name, digest in actual.items():
        hashes = sorted({
            value
            for value in (digest, desired.get(name))
            if value is not None
        })

        if hashes:
            journal[name] = hashes

    persist(
        sftp,
        stage,
        INVENTORY,
        encode({"schema_version": 1, "files": journal}),
    )

    # New assets before HTML; remove obsolete managed files last.
    for name in sorted(desired, key=lambda n: (n.endswith(".html"), n)):
        if actual[name] == desired[name]:
            continue

        require(
            website_hash(sftp, name) == actual[name],
            f"Concurrent modification: {name}",
        )

        parents(sftp, name, create=True)
        temp = stage + "/" + uuid.uuid4().hex

        with (
            (DIST / name).open("rb") as source,
            sftp.open(temp, "wx") as output,
        ):
            while chunk := source.read(1024 * 1024):
                output.write(chunk)

        sftp.chmod(temp, 0o644)

        require(
            remote_hash(sftp, temp) == desired[name],
            f"Upload mismatch: {name}",
        )

        require(
            website_hash(sftp, name) == actual[name],
            f"Concurrent modification: {name}",
        )

        if actual[name] is None:
            sftp.rename(temp, "www/" + name)
        else:
            sftp.posix_rename(temp, "www/" + name)

        require(
            website_hash(sftp, name) == desired[name],
            f"Published file mismatch: {name}",
        )

    for name in sorted(set(old) - set(desired)):
        require(
            website_hash(sftp, name) == actual[name],
            f"Concurrent modification: {name}",
        )

        if actual[name] is not None:
            sftp.remove("www/" + name)

    require(
        previous_state(sftp) == previous,
        "Publication state changed during upload",
    )

    persist(sftp, stage, SITEMAP, candidate)

    persist(
        sftp,
        stage,
        INVENTORY,
        encode({
            "schema_version": 1,
            "files": {
                name: [digest]
                for name, digest in desired.items()
            },
        }),
    )

    print("Website and publication state persisted.")


def main():
    require(
        len(sys.argv) == 2
        and sys.argv[1] in ("preflight", "prepare", "publish"),
        "Expected preflight, prepare or publish",
    )

    operation = sys.argv[1]

    require(
        os.environ["GITHUB_REF"] == "refs/heads/main",
        "Production requires main",
    )

    state_dir = Path(os.environ["RUNNER_TEMP"]) / "publication-state"

    with connection() as sftp:
        require(directory(sftp, "www"), "Missing www")

        directory(
            sftp,
            PRIVATE,
            create=operation != "preflight",
        )

        require(
            directory(sftp, PRIVATE),
            "Missing private publication directory",
        )

        with staging(sftp) as stage:
            probe(sftp, stage)
            old = ownership(sftp)

            if operation == "publish":
                publish(sftp, stage, state_dir, old)
            else:
                data = previous_state(sftp)
                decode(data)

                if operation == "preflight":
                    for name, hashes in old.items():
                        digest = website_hash(sftp, name)

                        require(
                            digest is None or digest in hashes,
                            f"Externally modified managed file: {name}",
                        )

                if operation == "prepare":
                    state_dir.mkdir(mode=0o700)
                    (state_dir / "previous.json").write_bytes(data)

                print(
                    "Verified OVH host, private storage, "
                    "atomic replacement and inventory."
                )


if __name__ == "__main__":
    main()
