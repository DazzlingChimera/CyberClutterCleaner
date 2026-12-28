"""Makes core/src/data/closing-pages.json from JustDeleteMe's list of account-closing pages.

    python tools/closing-pages.py sites.json core/src/data/closing-pages.json

sites.json is _data/sites.json from https://github.com/jdm-contrib/jdm (MIT license).
"""
import html, json, re, sys
from urllib.parse import urlsplit


def plain(text):
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)      # links become their words
    text = html.unescape(re.sub(r"<[^>]*>", " ", text))
    text = re.sub(r"[*`_]{2,}|`", "", text).replace("\u2b95", ">").replace("\u2b62", ">").replace("\u2192", ">")
    return re.sub(r"\s+", " ", text).strip()


def within(host, domain):
    return host == domain or host.endswith("." + domain)


out, elsewhere = [], 0
for s in json.load(open(sys.argv[1], encoding="utf-8")):
    domains = sorted({d.lower().removeprefix("www.") for d in s["domains"]})
    url = urlsplit(s["url"])
    # Old names get bought by strangers, so a link has to stay on the company's own site.
    own = url.scheme == "https" and url.hostname and any(within(url.hostname, d) for d in domains)
    elsewhere += not own
    out.append({"name": s["name"], "sites": domains, "url": s["url"] if own else "",
                "how": s["difficulty"], "notes": plain(s.get("notes", "")) if own else ""})
json.dump(out, open(sys.argv[2], "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=0)
print(len(out), "companies,", elsewhere, "without a link because it wasn't https on their own site")
