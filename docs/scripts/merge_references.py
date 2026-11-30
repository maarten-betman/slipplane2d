"""Collect the "## References" sections of all pages into docs/references.md.

Run from the repository root:  python3 docs/scripts/merge_references.py
One entry per publication (first author and year); where pages word an entry
differently, the longest wording is kept. Each entry lists the pages citing it.
"""
import re
from pathlib import Path

DOCS = Path("docs")
entries = {}  # key -> (text, set of pages)
titles = {}

for page in sorted(DOCS.rglob("*.md")):
    if page.name == "references.md":
        continue
    text = page.read_text(encoding="utf-8")
    titles[page] = re.search(r"^# (.+)$", text, re.M).group(1)
    m = re.search(r"^## References\s*$(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not m:
        continue
    # an entry is a list item or a paragraph; continuation lines are joined
    for block in re.split(r"\n\s*\n|\n(?=[-*] )", m.group(1)):
        item = " ".join(line.strip() for line in block.strip().splitlines())
        item = re.sub(r"^[-*] +", "", item)
        key = re.match(r"([^\s,]+).*?\((\d{4}[a-z]?)\)", item)
        if not key:
            continue  # prose such as "This page cites no publications."
        k = (key.group(1).lower(), key.group(2))
        old = entries.get(k, ("", set()))
        entries[k] = (max(old[0], item, key=len), old[1] | {page})

out = [
    "# References",
    "",
    "All publications cited in this documentation, merged from the reference",
    "lists of the pages. Remarks such as \"not opened\" mean that the publication",
    "is cited for attribution but could not be read while the page was written;",
    "numbers were then taken from the secondary source that the citing page names. The pages",
    "that cite an entry are listed after it.",
    "",
]
for k in sorted(entries):
    item, pages = entries[k]
    links = ", ".join(
        f"[{titles[p]}]({p.relative_to(DOCS).as_posix()})" for p in sorted(pages)
    )
    out += [f"- {item}  ", f"  Cited in: {links}", ""]
(DOCS / "references.md").write_text("\n".join(out), encoding="utf-8")
print(len(entries), "entries")
