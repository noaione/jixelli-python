#!/usr/bin/env python3
"""Sample original, general-rated Danbooru PNGs for image-codec benchmarks.
Python 3.10+; install requests. See --help for usage.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import random
import re
import struct
import sys
import time
from collections import Counter
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from pathlib import Path
from urllib.parse import urlparse

import requests

BASE = "https://danbooru.donmai.us"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
DEFAULT_EXCLUDE = {
    "ai-generated",
    "ai-assisted",
    "upscaled",
    "waifu2x",
    "jpeg_artifacts",
    "animated",
}


class HTTPFailure(RuntimeError):
    def __init__(self, code, url, message):
        self.code = code
        super().__init__(f"HTTP {code}: {url} {message}")


class Client:
    def __init__(self, args):
        self.delay = args.delay
        self.api_base = args.api_base
        self.rng = random.Random(args.seed)
        self.max_ids = {}
        self.relaxed_queries = set()
        self.last_request = None
        self.session = requests.Session()
        self.session.headers["User-Agent"] = args.user_agent
        login, key = os.getenv("DANBOORU_LOGIN"), os.getenv("DANBOORU_API_KEY")
        if bool(login) != bool(key):
            raise ValueError(
                "Set both DANBOORU_LOGIN and DANBOORU_API_KEY, or neither."
            )
        self.auth = (login, key) if login else None

    def get(self, url, *, api=False, **kwargs):
        for attempt in range(5):
            if self.last_request is not None:
                time.sleep(max(0, self.delay - (time.monotonic() - self.last_request)))
            self.last_request = time.monotonic()
            try:
                response = self.session.get(
                    url, auth=self.auth if api else None, timeout=(15, 90), **kwargs
                )
            except (requests.ConnectionError, requests.Timeout):
                if attempt == 4:
                    raise
                time.sleep(2**attempt)
                continue
            if api and response.status_code == 500:
                error = HTTPFailure(500, response.url, response.text[:500])
                response.close()
                raise error
            if response.status_code not in (429, 500, 502, 503, 504):
                if not response.ok:
                    message = response.text[:300] if api else ""
                    error = HTTPFailure(response.status_code, response.url, message)
                    response.close()
                    raise error
                return response
            retry = response.headers.get("Retry-After")
            code = response.status_code
            error = HTTPFailure(
                code, response.url, response.text[:500] if api else "after retries"
            )
            response.close()
            if attempt == 4:
                raise error
            wait = 2 ** (attempt + 1)
            if retry:
                try:
                    wait = max(wait, float(retry))
                except ValueError:
                    try:
                        wait = max(
                            wait,
                            (
                                parsedate_to_datetime(retry)
                                - datetime.now(timezone.utc)
                            ).total_seconds(),
                        )
                    except (ValueError, TypeError):
                        pass
            print(f"HTTP {code}; retrying in {wait:.0f}s", file=sys.stderr)
            time.sleep(wait)
        raise AssertionError("unreachable")

    def _posts(self, query, limit, page=None):
        params = {"tags": query, "limit": limit}
        if page is not None:
            params["page"] = page
        with self.get(
            self.api_base + "/posts.json", api=True, params=params
        ) as response:
            data = response.json()
        if not isinstance(data, list):
            raise RuntimeError(f"Unexpected API response: {str(data)[:300]}")
        return data

    def posts(self, query, limit):
        # Use default descending ID order and a random cursor. This samples
        # across upload history without a server-side random sort.
        # Resolution, PNG type and all other eligibility checks still run locally.
        query = " ".join(t for t in query.split() if not t.startswith("mpixels:"))
        relaxed = " ".join(t for t in query.split() if t != "filetype:png")
        active = relaxed if query in self.relaxed_queries else query
        try:
            return self._sample(active, limit)
        except HTTPFailure as exc:
            if exc.code != 500 or active == relaxed:
                raise
            print(
                f"{exc}\nRetrying with a simpler query and smaller batch.",
                file=sys.stderr,
            )
            self.relaxed_queries.add(query)
            return self._sample(relaxed, min(limit, 20))

    def _sample(self, query, limit):
        if query not in self.max_ids:
            newest = self._posts(query, 1)
            self.max_ids[query] = int(newest[0]["id"]) if newest else 0
        newest_id = self.max_ids[query]
        if not newest_id:
            return []
        pivot = self.rng.randint(1, newest_id + 1)
        posts = self._posts(query, limit, page=f"b{pivot}")
        self.rng.shuffle(posts)
        return posts


def read_manifest(path):
    if not path.exists():
        return []
    return [
        json.loads(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def append_manifest(path, row):
    with path.open("a", encoding="utf-8") as f:
        f.write(json.dumps(row, ensure_ascii=False) + "\n")
        f.flush()
        os.fsync(f.fileno())


def png_info(path):
    """Read IHDR and reject APNG without decoding/re-encoding the image."""
    size = path.stat().st_size
    with path.open("rb") as f:
        if f.read(8) != PNG_SIGNATURE:
            raise ValueError("Not a PNG file")
        info = None
        while f.tell() + 12 <= size:
            length, kind = struct.unpack(">I4s", f.read(8))
            if f.tell() + length + 4 > size:
                raise ValueError("Truncated PNG chunk")
            if kind == b"IHDR":
                if length != 13:
                    raise ValueError("Invalid IHDR")
                w, h, depth, color, *_ = struct.unpack(">IIBBBBB", f.read(13))
                info = {
                    "width": w,
                    "height": h,
                    "bit_depth": depth,
                    "png_color_type": color,
                }
                f.seek(4, 1)
                continue
            if kind == b"acTL":
                raise ValueError("Animated PNG")
            f.seek(length + 4, 1)
            if kind == b"IEND":
                if info is None:
                    break
                return info
    raise ValueError("Missing PNG header or end chunk")


def hashes(path):
    md5, sha = hashlib.md5(usedforsecurity=False), hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            md5.update(chunk)
            sha.update(chunk)
    return md5.hexdigest(), sha.hexdigest()


def record(post, category, query):
    return {
        "post_id": post["id"],
        "category": category,
        "query": query,
        "post_url": f"{BASE}/posts/{post['id']}",
        "file_url": post["file_url"],
        "source": post.get("source", ""),
        "md5": post["md5"].lower(),
        "rating": post["rating"],
        "score": post.get("score"),
        "tags": post.get("tag_string", "").split(),
        "artists": post.get("tag_string_artist", "").split(),
        "width": post["image_width"],
        "height": post["image_height"],
        "file_size_bytes": post.get("file_size"),
        "path": f"images/{post['id']}_{post['md5'].lower()}.png",
    }


def download(client, row, root, max_bytes):
    # Reconstruct the local path from validated metadata, including on replay.
    if row.get("rating") != "g" or not re.fullmatch(r"[0-9a-f]{32}", row["md5"]):
        raise ValueError("Invalid rating or MD5 in record")
    pid = int(row["post_id"])
    relative = f"images/{pid}_{row['md5']}.png"
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    url = row["file_url"]
    parsed = urlparse(url)
    if (
        parsed.scheme != "https"
        or not parsed.hostname
        or not (
            parsed.hostname == "donmai.us" or parsed.hostname.endswith(".donmai.us")
        )
    ):
        raise ValueError("Original URL is not on a Danbooru HTTPS host")
    tmp = path.with_suffix(".png.part")
    try:
        if path.exists():
            md5, sha = hashes(path)
            if md5 == row["md5"]:
                info = png_info(path)
                if row.get("sha256") and row["sha256"] != sha:
                    raise ValueError("Existing file SHA-256 mismatch")
                return {
                    **row,
                    **info,
                    "path": relative,
                    "sha256": sha,
                    "file_size_bytes": path.stat().st_size,
                }
        with client.get(url, stream=True) as response, tmp.open("wb") as f:
            size = 0
            for chunk in response.iter_content(1024 * 256):
                size += len(chunk)
                if size > max_bytes:
                    raise ValueError("File exceeds --max-mib")
                f.write(chunk)
        md5, sha = hashes(tmp)
        if md5 != row["md5"] or (row.get("sha256") and sha != row["sha256"]):
            raise ValueError("Original file checksum mismatch")
        info = png_info(tmp)
        if (info["width"], info["height"]) != (row["width"], row["height"]):
            raise ValueError("PNG dimensions differ from metadata")
        tmp.replace(path)
        return {**row, **info, "path": relative, "sha256": sha, "file_size_bytes": size}
    finally:
        tmp.unlink(missing_ok=True)


def eligible(p, args, exclude, seen_ids, seen_md5):
    tags = set(p.get("tag_string", "").split())
    w, h = p.get("image_width") or 0, p.get("image_height") or 0
    md5 = str(p.get("md5") or "").lower()
    return (
        p.get("rating") == "g"
        and p.get("file_ext") == "png"
        and p.get("file_url")
        and not p.get("is_deleted")
        and not p.get("is_banned")
        and not p.get("is_pending")
        and re.fullmatch(r"[0-9a-f]{32}", md5)
        and p.get("id") not in seen_ids
        and md5 not in seen_md5
        and not tags.intersection(exclude)
        and min(w, h) >= args.min_side
        and args.min_mp <= w * h / 1_000_000 <= args.max_mp
        and (p.get("file_size") or 0) <= args.max_mib * 1024**2
        and (p.get("score") or 0) >= args.min_score
    )


def parse_group(value):
    try:
        tag, count = value.rsplit("=", 1)
        if not tag.strip() or int(count) < 1:
            raise ValueError
        return tag.strip(), int(count)
    except ValueError:
        raise argparse.ArgumentTypeError(
            "Expected TAG=COUNT, e.g. flat_color=20"
        ) from None


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.ArgumentDefaultsHelpFormatter
    )
    parser.add_argument("--out", type=Path, default=Path("danbooru-corpus"))
    parser.add_argument(
        "--tags", default="", help="Danbooru search tags (single-group mode)"
    )
    parser.add_argument(
        "--count", type=int, default=50, help="Target total in single-group mode"
    )
    parser.add_argument(
        "--group",
        action="append",
        type=parse_group,
        help="Repeat TAG=COUNT for stratified sampling",
    )
    parser.add_argument(
        "--replay",
        type=Path,
        help="Restore the exact post set from a previous manifest.jsonl",
    )
    parser.add_argument("--min-mp", type=float, default=1)
    parser.add_argument("--max-mp", type=float, default=20)
    parser.add_argument("--min-side", type=int, default=512)
    parser.add_argument("--min-score", type=int, default=0)
    parser.add_argument("--max-mib", type=int, default=64)
    parser.add_argument(
        "--exclude",
        action="append",
        default=[],
        help="Additional exact tag to skip; repeatable",
    )
    parser.add_argument(
        "--batch", type=int, default=20, help="API results per cursor query (max 200)"
    )
    parser.add_argument(
        "--seed",
        type=int,
        help="Seed the local random sampler (database changes can alter results)",
    )
    parser.add_argument(
        "--api-base",
        choices=[BASE, "https://safebooru.donmai.us"],
        default=BASE,
        help="Danbooru API host",
    )
    parser.add_argument(
        "--max-rounds", type=int, default=100, help="Maximum sampling rounds per group"
    )
    parser.add_argument(
        "--delay",
        type=float,
        default=1.0,
        help="Minimum seconds between requests (>= 1)",
    )
    parser.add_argument(
        "--user-agent",
        default="danbooru-codec-benchmark/1.1",
        help="Descriptive user agent, optionally with contact",
    )
    args = parser.parse_args()
    if not (
        1 <= args.batch <= 200
        and args.count > 0
        and args.max_rounds > 0
        and args.delay >= 1
        and 0 <= args.min_mp <= args.max_mp
        and args.min_side >= 1
        and args.max_mib > 0
    ):
        parser.error("Invalid count, batch, size bounds, rounds or delay")
    if args.group and args.tags:
        parser.error("Use either --group or --tags, not both")
    if args.replay and (args.group or args.tags):
        parser.error("--replay cannot be combined with --group or --tags")
    if args.replay and not args.replay.is_file():
        parser.error("--replay manifest does not exist")
    groups = args.group or [(args.tags.strip() or "all", args.count)]
    if len({tag for tag, _ in groups}) != len(groups):
        parser.error("Group names must be unique")
    args.out.mkdir(parents=True, exist_ok=True)
    manifest = args.out / "manifest.jsonl"
    rows = read_manifest(manifest)
    client = Client(args)
    max_bytes = args.max_mib * 1024**2
    # Restore missing files on rerun before counting prior samples.
    for row in rows:
        download(client, row, args.out, max_bytes)
    seen_ids = {r["post_id"] for r in rows}
    seen_md5 = {r["md5"] for r in rows}
    counts = Counter(r["category"] for r in rows)

    def save(row):
        result = download(client, row, args.out, max_bytes)
        append_manifest(manifest, result)
        seen_ids.add(result["post_id"])
        seen_md5.add(result["md5"])
        counts[result["category"]] += 1
        return result

    if args.replay:
        failures = 0
        for row in read_manifest(args.replay):
            if row["post_id"] in seen_ids or row["md5"] in seen_md5:
                continue
            try:
                result = save(row)
                print(f"Restored {result['path']}")
            except (ValueError, RuntimeError, requests.RequestException) as exc:
                failures += 1
                print(f"Skipped {row['post_id']}: {exc}", file=sys.stderr)
        return 1 if failures else 0

    exclude = DEFAULT_EXCLUDE.union(args.exclude)
    incomplete = False
    for category, target in groups:
        tags = "" if category == "all" else category
        if any(
            t.startswith(("order:", "random:", "limit:", "id:")) for t in tags.split()
        ):
            parser.error(
                "Cursor sampling does not support order:, random:, limit: or id: tags"
            )
        query = f"{tags} rating:g filetype:png mpixels:{args.min_mp:g}..{args.max_mp:g}".strip()
        attempted = set()
        print(f"\n[{category}] {counts[category]}/{target}: {query}", flush=True)
        for _ in range(args.max_rounds):
            if counts[category] >= target:
                break
            try:
                posts = client.posts(query, args.batch)
            except HTTPFailure as exc:
                print(f"Search failed: {exc}", file=sys.stderr)
                break
            if not posts:
                continue
            for post in posts:
                if counts[category] >= target:
                    break
                if post.get("id") in attempted or not eligible(
                    post, args, exclude, seen_ids, seen_md5
                ):
                    continue
                attempted.add(post["id"])
                try:
                    result = save(record(post, category, query))
                    print(
                        f"[{category}] {counts[category]}/{target} {result['path']} "
                        f"({result['width']}x{result['height']})",
                        flush=True,
                    )
                except (ValueError, RuntimeError, requests.RequestException) as exc:
                    print(f"Skipped {post['id']}: {exc}", file=sys.stderr)
        if counts[category] < target:
            incomplete = True
            print(
                f"WARNING: {category}: only {counts[category]}/{target} collected",
                file=sys.stderr,
            )
    print(f"\n{len(seen_ids)} unique posts in {manifest}")
    return 1 if incomplete else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (ValueError, RuntimeError, OSError, requests.RequestException) as exc:
        print(f"Error: {exc}", file=sys.stderr)
        sys.exit(1)
