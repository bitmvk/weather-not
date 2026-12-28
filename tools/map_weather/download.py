import hashlib
import pathlib
import re
import time
import urllib.error
import urllib.parse
import urllib.request

ATTEMPTS = 4
NOT_PUBLISHED = (403, 404)


class NotPublished(Exception):
    pass


def fetch(url, first=None, last=None):
    headers = {"User-Agent": "weather-not map job (open source)"}
    if first is not None:
        headers["Range"] = f"bytes={first}-{last}"
    for attempt in range(ATTEMPTS):
        is_last_attempt = attempt == ATTEMPTS - 1
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as answer:
                return answer.read()
        except urllib.error.HTTPError as error:
            if error.code in NOT_PUBLISHED:
                raise NotPublished(url) from error
            if is_last_attempt:
                raise
        except OSError:
            if is_last_attempt:
                raise
        time.sleep(2**attempt)


class KeptDownloads:
    def __init__(self, folder):
        self.folder = pathlib.Path(folder)

    def fetch(self, url, first=None, last=None):
        kept = self.folder / hashlib.sha256(repr((url, first, last)).encode()).hexdigest()
        if not kept.exists():
            unfinished = kept.with_name(f"{kept.name}.{time.monotonic_ns()}")
            unfinished.write_bytes(fetch(url, first, last))
            unfinished.rename(kept)
        return kept.read_bytes()


def first_published(runs, ask):
    for run in runs:
        try:
            return run, ask(run)
        except NotPublished:
            pass
    return None


def find_keys(bucket, prefix, pattern):
    page = fetch(f"{bucket}/?list-type=2&prefix={urllib.parse.quote(prefix)}").decode()
    return re.findall(f"<Key>{pattern}</Key>", page)
