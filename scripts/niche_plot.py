"""Render the two-source comparison directly from measured reserve changes."""
import html

from niche_guide import load
from niche_report import BASE, MINUTES, check


def chart(source):
    rows = {(r["minute"], r["dose"]): r for r in load(source, "gaps")
            if r["mode"] == "free"}
    ink, muted, cell, plankton = "#f3f4e8", "#b5cfd0", "#ffbf7c", "#6be1d1"
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1100 532" role="img" '
             'aria-labelledby="title desc" font-family="system-ui,sans-serif">',
             '<title id="title">Who earned more reserve in four seconds?</title>',
             '<desc id="desc">In the standard ration Lorilen led on both foods in all six '
             'snapshots. At a high ration Belene led on both in the first three and Lorilen '
             'in the next two. Only at minute 100 did the predicted split appear.</desc>',
             '<rect width="1100" height="532" rx="14" fill="#0a2027"/>']

    def label(x, y, text, size=16, color=muted, anchor="start", weight=400):
        parts.append(f'<text x="{x}" y="{y}" font-size="{size}" text-anchor="{anchor}" '
                     f'fill="{color}" font-weight="{weight}">{html.escape(str(text))}</text>')

    def line(x1, y1, x2, y2, color, width=1):
        parts.append(f'<path d="M{x1:g} {y1:g}L{x2:g} {y2:g}" stroke="{color}" '
                     f'stroke-width="{width}"/>')

    def point(x, y, round_):
        if round_:
            parts.append(f'<circle cx="{x:g}" cy="{y:g}" r="6" fill="{cell}"/>')
        else:
            parts.append(f'<path d="M{x:g} {y-7:g}l7 7 -7 7 -7 -7Z" fill="{plankton}"/>')

    label(34, 46, "Which family earned more reserve?", 29, ink, weight=600)
    label(34, 79, "Lorilen minus Belene, in percentage points of nominal capacity after four seconds", 17)
    for x, text, shape in [(802, "Cells", True), (914, "Plankton", False)]:
        point(x, 41, shape)
        label(x+17, 47, text, 18, ink)
    line(34, 101, 1066, 101, "#35515a")
    label(34, 170, "Minute", 15)
    for j, minute in enumerate(MINUTES):
        label(67, 211 + 42*j, minute, 17, ink, "middle", 600)
    for left, dose in [(126, 1.5), (614, 6)]:
        mid = left+152
        label(left, 136, f"{dose:g} energy per tile", 21, ink, weight=600)
        label(left, 170, "Belene leads", 15)
        label(mid+32, 170, "Lorilen leads", 15)
        for j, m in enumerate(MINUTES):
            if rows[m, dose]["screen"] == "predicted":
                parts.append(f'<rect x="{left-10}" y="{188+42*j}" width="440" '
                             'height="36" fill="#234748" rx="6"/>')
            y = 205 + j*42
            line(left, y, left+420, y, "#254047")
        for n in (-3, 0, 3, 5):
            x = mid+n*49
            line(x, 182, x, 435, "#99b7b6" if n == 0 else "#27464d")
            label(x, 457, ("+" if n > 0 else "") + str(n).replace("-", "−"), 15, anchor="middle")
        for j, m in enumerate(MINUTES):
            r = rows[m, dose]
            y = 205 + 42*j
            a, b = (mid+4900*r[k] for k in ("cell_gap", "plankton_gap"))
            check(left <= min(a, b) and max(a, b) <= left+420, "expand plot domain")
            line(a, y-6, b, y+6, "#b7cdd0", 2)
            point(a, y-6, True)
            point(b, y+6, False)
    label(34, 504, "Only minute 100 at the higher ration produced a different winner on each food.", 19, ink)
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


if __name__ == "__main__":
    (BASE / "comparison.svg").write_text(chart(BASE / "data"), encoding="utf8")
