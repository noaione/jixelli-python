#!/usr/bin/env python3
"""Sample original manga images from explicitly selected Komga series (Python 3.10+)."""

# SPDX-License-Identifier: MPL-2.0
import argparse
import hashlib
import json
import os
import random
import re
import sys
from collections import Counter, deque
from pathlib import Path
from urllib.parse import urlsplit

import requests
from PIL import Image
from requests.adapters import HTTPAdapter
from urllib3.util.retry import Retry

FORMATS = {
    "PNG": "png",
    "JPEG": "jpg",
    "WEBP": "webp",
    "TIFF": "tiff",
    "BMP": "bmp",
    "AVIF": "avif",
    "GIF": "gif",
}
MIMES = {
    "image/png": "png",
    "image/jpeg": "jpg",
    "image/webp": "webp",
    "image/tiff": "tiff",
    "image/bmp": "bmp",
    "image/avif": "avif",
    "image/gif": "gif",
}


class SkipPage(Exception):
    pass


def safe_id(value):
    if not re.fullmatch(r"[A-Za-z0-9_-]+", value):
        raise ValueError(f"Invalid ID: {value!r}")
    return value


class Komga:
    def __init__(self, base, key, user, password):
        self.base = base.rstrip("/")
        u = urlsplit(self.base)
        if (
            u.scheme not in ("http", "https")
            or not u.hostname
            or u.username
            or u.password
            or u.query
            or u.fragment
        ):
            raise ValueError(
                "Use an HTTP(S) Komga base URL without credentials, query or fragment"
            )
        self.s = requests.Session()
        self.s.headers["User-Agent"] = "komga-benchmark-sampler/1.0"
        if key:
            self.s.headers["X-API-Key"] = key
        elif user and password:
            self.s.auth = (user, password)
        else:
            raise ValueError("Set KOMGA_API_KEY or KOMGA_USER and KOMGA_PASSWORD")
        retry = Retry(
            total=3,
            backoff_factor=1,
            status_forcelist=(429, 500, 502, 503, 504),
            allowed_methods={"GET", "POST"},
            raise_on_status=False,
        )
        self.s.mount("http://", HTTPAdapter(max_retries=retry))
        self.s.mount("https://", HTTPAdapter(max_retries=retry))

    def request(self, method, path, **kw):
        # Do not forward API keys to redirected origins.
        r = self.s.request(
            method,
            self.base + "/api/v1" + path,
            timeout=(15, 120),
            allow_redirects=False,
            **kw,
        )
        if not 200 <= r.status_code < 300:
            status = r.status_code
            r.close()
            raise requests.HTTPError(f"HTTP {status} for {method} {path}", response=r)
        return r

    def json(self, method, path, **kw):
        with self.request(method, path, **kw) as r:
            return r.json()

    def books(self, sid):
        # Prefer the current search API; older servers may only support the legacy endpoint.
        legacy = False
        page = 0
        seen = set()
        while True:
            params = {"page": page, "size": 100, "sort": "metadata.numberSort,asc"}
            try:
                if legacy:
                    data = self.json("GET", f"/series/{sid}/books", params=params)
                else:
                    data = self.json(
                        "POST",
                        "/books/list",
                        params=params,
                        json={
                            "condition": {"seriesId": {"operator": "is", "value": sid}}
                        },
                    )
            except requests.HTTPError as e:
                if (
                    not legacy
                    and page == 0
                    and e.response.status_code in (400, 404, 405)
                ):
                    legacy = True
                    continue
                raise
            items = data if isinstance(data, list) else data["content"]
            for b in items:
                bid = safe_id(str(b["id"]))
                if b.get("seriesId", sid) != sid:
                    raise ValueError(
                        "Server returned a book outside the requested series"
                    )
                if bid not in seen:
                    seen.add(bid)
                    yield b
            if (
                isinstance(data, list)
                or not items
                or data.get("last") is True
                or page + 1 >= data.get("totalPages", page + 2)
            ):
                break
            page += 1

    def pages(self, bid):
        data = self.json("GET", f"/books/{bid}/pages")
        if not isinstance(data, list):
            raise ValueError("Unexpected book page list response")
        return data

    def download(self, bid, number, target, max_bytes):
        path = f"/books/{bid}/pages/{number}"
        with self.request(
            "GET",
            path,
            params={"zero_based": "false", "contentNegotiation": "false"},
            headers={"Accept": "image/*"},
            stream=True,
        ) as r:
            if r.headers.get("Content-Type", "").split(";")[0] in (
                "text/html",
                "application/json",
                "application/pdf",
            ):
                raise SkipPage("Server did not return an image")
            length = r.headers.get("Content-Length")
            if length and int(length) > max_bytes:
                raise SkipPage("File exceeds size limit")
            h = hashlib.sha256()
            size = 0
            with target.open("wb") as f:
                for chunk in r.iter_content(256 * 1024):
                    size += len(chunk)
                    if size > max_bytes:
                        raise SkipPage("File exceeds size limit")
                    h.update(chunk)
                    f.write(chunk)
        return h.hexdigest(), size


def digest(path):
    with path.open("rb") as f:
        h = hashlib.sha256()
        for chunk in iter(lambda: f.read(256 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def inspect_image(path):
    with Image.open(path) as im:
        ext = FORMATS.get(im.format)
        if not ext or getattr(im, "n_frames", 1) != 1:
            raise SkipPage("Unsupported or animated image")
        meta = {"format": ext, "width": im.width, "height": im.height, "mode": im.mode}
        if im.format == "PNG":
            with path.open("rb") as f:
                header = f.read(26)
            meta.update(bit_depth=header[24], png_color_type=header[25])
        im.verify()
    return meta


def records(path):
    if path.exists():
        with path.open(encoding="utf-8") as f:
            for n, line in enumerate(f, 1):
                if line.strip():
                    try:
                        yield json.loads(line)
                    except ValueError as e:
                        raise ValueError(f"Invalid manifest line {n} in {path}") from e


def record_path(out, rec):
    p = (out / rec["path"]).resolve()
    if not p.is_relative_to(out.resolve()):
        raise ValueError("Manifest path escapes output directory")
    return p


def restore(api, out, rec, max_bytes):
    dest = record_path(out, rec)
    if dest.is_file() and digest(dest) == rec["sha256"]:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    temp = dest.with_suffix(dest.suffix + ".part")
    try:
        sha, _ = api.download(
            safe_id(rec["book_id"]), int(rec["page_number"]), temp, max_bytes
        )
        if sha != rec["sha256"]:
            raise ValueError(
                f"Original page changed: {rec['book_id']}/{rec['page_number']}"
            )
        temp.replace(dest)
    finally:
        temp.unlink(missing_ok=True)


def sample_series(api, sid, args, out, manifest, existing, hashes):
    rng = random.Random(f"{args.seed}:{sid}")
    series = api.json("GET", f"/series/{sid}")
    title = series.get("metadata", {}).get("title") or series.get("name") or sid
    prior = [r for r in existing if r["series_id"] == sid]
    used = {(r["book_id"], r["page_number"]) for r in prior}
    per_book = Counter(r["book_id"] for r in prior)
    target = args.count
    count = len(prior)
    print(f"[{title}] {count}/{target} already saved", flush=True)
    if count >= target:
        return True
    books = sorted(api.books(sid), key=lambda b: b["id"])
    rng.shuffle(books)
    queue = deque(
        (b, None)
        for b in books
        if b.get("media", {}).get("status", "READY") == "READY"
        and not b.get("deleted", False)
        and b.get("media", {}).get("mediaType") != "application/pdf"
    )
    while queue and count < target:
        book, pages = queue.popleft()
        bid = book["id"]
        if args.max_per_book and per_book[bid] >= args.max_per_book:
            continue
        if pages is None:
            all_pages = sorted(api.pages(bid), key=lambda p: int(p["number"]))
            end = len(all_pages) - args.skip_last
            pages = [
                p
                for p in all_pages[args.skip_first : max(args.skip_first, end)]
                if (bid, int(p["number"])) not in used
                and (
                    not p.get("mediaType")
                    or MIMES.get(p["mediaType"].lower()) in args.formats
                )
            ]
            rng.shuffle(pages)
        if not pages:
            continue
        page = pages.pop()
        number = int(page["number"])
        if pages:
            queue.append((book, pages))
        tmp = out / "images" / f"{sid}_{bid}_p{number:04d}.part"
        try:
            sha, size = api.download(bid, number, tmp, args.max_mib * 1024 * 1024)
            if sha in hashes:
                raise SkipPage("Duplicate image")
            try:
                meta = inspect_image(tmp)
            except (OSError, ValueError, Image.DecompressionBombError) as e:
                raise SkipPage(f"Invalid image: {e}") from e
            if meta["format"] not in args.formats:
                raise SkipPage("Format not selected")
            expected = MIMES.get(str(page.get("mediaType", "")).lower())
            if expected and expected != meta["format"]:
                raise SkipPage("Response format differs from source metadata")
            if min(meta["width"], meta["height"]) < args.min_side:
                raise SkipPage("Image too small")
            if args.portrait_only and meta["width"] >= meta["height"]:
                raise SkipPage("Not a portrait page")
            dest = tmp.with_suffix("." + meta["format"])
            rec = {
                "source": "komga",
                "category": args.category,
                "series_id": sid,
                "series_title": title,
                "book_id": bid,
                "book_title": book.get("metadata", {}).get("title") or book.get("name"),
                "page_number": number,
                "original_filename": page.get("fileName"),
                "sha256": sha,
                "file_size_bytes": size,
                "path": dest.relative_to(out).as_posix(),
                **meta,
            }
            tmp.replace(dest)
            manifest.write(json.dumps(rec, ensure_ascii=False) + "\n")
            manifest.flush()
            hashes.add(sha)
            existing.append(rec)
            used.add((bid, number))
            per_book[bid] += 1
            count += 1
            print(
                f"  {count}/{target} {dest.name} ({meta['width']}x{meta['height']})",
                flush=True,
            )
        except SkipPage as e:
            print(f"  Skip {bid}/{number}: {e}", file=sys.stderr)
        except requests.HTTPError as e:
            if e.response.status_code not in (404, 415, 422):
                raise
            print(f"  Skip {bid}/{number}: {e}", file=sys.stderr)
        finally:
            tmp.unlink(missing_ok=True)
    if count < target:
        print(
            f"Warning: {title}: only {count}/{target} eligible unique pages",
            file=sys.stderr,
        )
    return count >= target


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("series_ids", nargs="*", help="Explicit Komga series IDs")
    p.add_argument(
        "--series-file", type=Path, help="One series ID per line; # comments allowed"
    )
    p.add_argument(
        "--url", default=os.getenv("KOMGA_URL"), help="Komga base URL (or KOMGA_URL)"
    )
    p.add_argument("--out", type=Path, default=Path("dataset/manga"))
    p.add_argument(
        "--count", type=int, default=20, help="Target pages PER series (default 20)"
    )
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("--skip-first", type=int, default=2)
    p.add_argument("--skip-last", type=int, default=2)
    p.add_argument(
        "--max-per-book", type=int, default=0, help="Maximum per book; 0 = unlimited"
    )
    p.add_argument(
        "--formats", default="png,jpeg,webp", help="Comma-separated source formats"
    )
    p.add_argument("--min-side", type=int, default=512)
    p.add_argument("--max-mib", type=int, default=128)
    p.add_argument("--portrait-only", action="store_true")
    p.add_argument("--category", default="manga")
    p.add_argument(
        "--replay", type=Path, help="Restore exact files from a previous manifest"
    )
    a = p.parse_args()
    if not a.url:
        p.error("Specify --url or KOMGA_URL")
    if (
        min(a.count, a.min_side, a.max_mib) < 1
        or min(a.skip_first, a.skip_last, a.max_per_book) < 0
    ):
        p.error("Invalid count, dimensions, size or skip arguments")
    a.formats = {
        "jpg" if x.strip().lower() == "jpeg" else x.strip().lower()
        for x in a.formats.split(",")
    }
    if not a.formats or not a.formats <= set(FORMATS.values()):
        p.error("Unknown image format")
    ids = list(a.series_ids)
    if a.series_file:
        ids += [
            s
            for line in a.series_file.read_text(encoding="utf-8").splitlines()
            if (s := line.split("#", 1)[0].strip())
        ]
    ids = list(dict.fromkeys(safe_id(s) for s in ids))
    if not ids and not a.replay:
        p.error("Supply series IDs, --series-file or --replay")
    if ids and a.replay:
        p.error("--replay cannot be combined with series IDs")
    api = Komga(
        a.url,
        os.getenv("KOMGA_API_KEY"),
        os.getenv("KOMGA_USER"),
        os.getenv("KOMGA_PASSWORD"),
    )
    out = a.out
    (out / "images").mkdir(parents=True, exist_ok=True)
    mf = out / "manifest.jsonl"
    existing = list(records(mf))
    hashes = {r["sha256"] for r in existing}
    for rec in existing:
        restore(api, out, rec, a.max_mib * 1024 * 1024)
    with mf.open("a", encoding="utf-8") as f:
        if a.replay:
            by_page = {(r["book_id"], r["page_number"]): r for r in existing}
            for rec in records(a.replay):
                key = (rec["book_id"], rec["page_number"])
                if key in by_page:
                    if by_page[key]["sha256"] != rec["sha256"]:
                        raise ValueError(f"Conflicting manifest record: {key}")
                    continue
                restore(api, out, rec, a.max_mib * 1024 * 1024)
                f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                f.flush()
                by_page[key] = rec
            return 0
        ok = True
        for sid in ids:
            ok = sample_series(api, sid, a, out, f, existing, hashes) and ok
    return 0 if ok else 2


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, requests.RequestException) as e:
        print(f"Error: {e}", file=sys.stderr)
        sys.exit(1)
