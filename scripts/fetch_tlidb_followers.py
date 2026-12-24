#!/usr/bin/env python3
"""從火炬編年史下載 SS14 追隨者引薦信、塔羅斯技能、始源塔羅斯技能的資料與圖示。

輸出位置：
- tli-desktop-rust/assets/followers/icons/                   (PNG / WebP 圖示檔)
- tli-desktop-rust/assets/followers/tlidb_followers_raw.json (結構化全量資料)

使用方式：
    python scripts/fetch_tlidb_followers.py
"""

from __future__ import annotations

import html
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

BASE = "https://tlidb.com"
PAGES = {
    "followers": f"{BASE}/tw/Follower",
    "tartarus_skills": f"{BASE}/tw/Tartarus_Skill",
    "origin_tartarus_skills": f"{BASE}/tw/Origin_Tartarus_Skill",
}

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = (
    ROOT / "tli-desktop-rust" / "assets" / "followers"
    if (ROOT / "tli-desktop-rust").exists()
    else ROOT / "assets" / "followers"
)
ICON_DIR = OUT_DIR / "icons"

HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36"
    )
}


def fetch_text(url: str) -> str:
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=20) as resp:
        return resp.read().decode("utf-8", errors="replace")


def download_file(url: str, dest: Path) -> bool:
    if dest.exists() and dest.stat().st_size > 0:
        return True
    try:
        req = urllib.request.Request(url, headers=HEADERS)
        with urllib.request.urlopen(req, timeout=20) as resp:
            data = resp.read()
        dest.write_bytes(data)
        return True
    except Exception as exc:  # noqa: BLE001
        print(f"  [WARN] 下載圖示失敗 {url}: {exc}")
        return False


def strip_tags(raw: str) -> str:
    text = re.sub(r"<br\s*/?>", "\n", raw, flags=re.IGNORECASE)
    text = re.sub(r"<[^>]+>", "", text)
    return html.unescape(text).strip()


def normalize_url(raw_url: str) -> str:
    if raw_url.startswith("//"):
        return "https:" + raw_url
    if raw_url.startswith("/"):
        return BASE + raw_url
    return raw_url


def extract_items_and_icons(page_html: str) -> tuple[list[dict], list[str]]:
    """從清單頁擷取條目名稱、詳情頁 URL 與所有圖片 URL。"""
    items: list[dict] = []
    seen_hrefs: set[str] = set()
    icon_urls: set[str] = set()

    for match in re.finditer(
        r'<a[^>]+href="(/tw/[^"]+)"[^>]*>(.*?)</a>', page_html, flags=re.DOTALL
    ):
        href, inner = match.group(1), match.group(2)
        if any(skip in href for skip in ("#", "?", "Action", "Login", "Privacy")):
            continue
        name = strip_tags(inner).strip()
        if not name or href in seen_hrefs:
            continue
        img_match = re.search(r'<img[^>]+src="([^"]+)"', inner)
        icon_url = normalize_url(img_match.group(1)) if img_match else ""
        if icon_url:
            icon_urls.add(icon_url)
        seen_hrefs.add(href)
        items.append(
            {
                "name": re.sub(r"\s+", " ", name),
                "url": BASE + href,
                "icon_url": icon_url,
            }
        )

    for raw_img in re.findall(
        r'<img[^>]+src="([^"]+\.(?:png|webp|jpg))"', page_html, flags=re.IGNORECASE
    ):
        if any(k in raw_img.lower() for k in ("icon", "mercenary", "follower", "tartarus")):
            icon_urls.add(normalize_url(raw_img))

    return items, sorted(icon_urls)


def is_follower_or_tartarus_link(name: str, url: str) -> bool:
    slug = url.split("/tw/")[-1]
    return (
        "Recommendation_Letter" in slug
        or slug.startswith("Tartarus_")
        or slug.startswith("Origin_Tartarus_")
        or name.startswith("引薦信：")
        or name.startswith("塔羅斯：")
        or name.startswith("始源塔羅斯：")
    )


def parse_detail_affixes(detail_html: str) -> dict:
    clean = re.sub(r"<script.*?</script>", "", detail_html, flags=re.DOTALL | re.IGNORECASE)
    clean = re.sub(r"<style.*?</style>", "", clean, flags=re.DOTALL | re.IGNORECASE)
    text = strip_tags(clean)
    lines = [re.sub(r"\s+", " ", ln).strip() for ln in text.splitlines() if ln.strip()]
    return {
        "raw_line_count": len(lines),
        "lines": lines[:220],
    }


def main() -> None:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    ICON_DIR.mkdir(parents=True, exist_ok=True)

    result: dict = {
        "source": "tlidb.com/tw",
        "followers": [],
        "tartarus_skills": [],
        "origin_tartarus_skills": [],
        "downloaded_icons": [],
    }
    all_icon_urls: set[str] = set()

    for key, url in PAGES.items():
        print(f"[INFO] 抓取清單頁：{url}")
        page_html = fetch_text(url)
        items, icons = extract_items_and_icons(page_html)
        all_icon_urls.update(icons)

        filtered = [it for it in items if is_follower_or_tartarus_link(it["name"], it["url"])]
        print(f"  -> 找到 {len(filtered)} 筆相關項目、{len(icons)} 個圖示 URL")

        for idx, item in enumerate(filtered, start=1):
            print(f"  [{idx}/{len(filtered)}] 詳情頁：{item['name']}")
            try:
                d_html = fetch_text(item["url"])
                item["detail"] = parse_detail_affixes(d_html)
                time.sleep(0.12)
            except Exception as exc:  # noqa: BLE001
                print(f"    [WARN] 詳情頁抓取失敗: {exc}")
            result[key].append(item)

    print(f"[INFO] 開始下載 {len(all_icon_urls)} 個圖示至 {ICON_DIR}")
    for icon_url in sorted(all_icon_urls):
        filename = os.path.basename(urllib.parse.urlparse(icon_url).path)
        if not filename:
            continue
        dest = ICON_DIR / filename
        if download_file(icon_url, dest):
            result["downloaded_icons"].append(filename)

    out_json = OUT_DIR / "tlidb_followers_raw.json"
    out_json.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[DONE] 已輸出：{out_json}（圖示 {len(result['downloaded_icons'])} 張）")


if __name__ == "__main__":
    main()
