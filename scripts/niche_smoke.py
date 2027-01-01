"""Optional UI smoke test. Needs Playwright and a local Chromium browser."""
import argparse
import shutil
from pathlib import Path

from playwright.sync_api import sync_playwright


def check(page, errors, path, filename):
    if errors:
        raise RuntimeError(errors)
    if page.evaluate("document.documentElement.scrollWidth > innerWidth"):
        raise RuntimeError(f"Horizontal overflow at {filename}")
    if "NaN" in page.locator("body").inner_text():
        raise RuntimeError(f"Missing numerical value at {filename}")
    if page.evaluate("""Array.from(document.querySelectorAll('svg *')).some(
        e=>Array.from(e.attributes).some(a=>/NaN|undefined|Infinity/.test(a.value)))"""):
        raise RuntimeError(f"Invalid SVG at {filename}")
    if path:
        page.screenshot(path=path / f"{filename}.png", full_page=True)


def check_button(button):
    """Verify opaque button labels both at rest and under the pointer."""
    for hover in (False, True):
        if hover:
            button.hover()
        ratio = button.evaluate("""b => {
            function luminance(color) {
                if (!color.startsWith("rgb(")) throw Error("Expected an opaque label and fill");
                const [r, g, blue] = color.match(/[0-9.]+/g).map(c => {
                    const v = Number(c) / 255;
                    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
                });
                return 0.2126 * r + 0.7152 * g + 0.0722 * blue;
            }
            const style = getComputedStyle(b);
            const fg = luminance(style.color), bg = luminance(style.backgroundColor);
            return (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05);
        }""")
        if ratio < 4.5:
            raise RuntimeError(f"Low contrast {ratio:.2f} on {button.inner_text()}")


def exercise(browser, file, size, path):
    w, h = size
    page = browser.new_page(viewport={"width": w, "height": h})
    errors, requests = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("request", lambda r: requests.append(r.url))
    page.set_default_timeout(5000)
    page.goto(file.as_uri())
    check(page, errors, path, f"{w}-bite")
    page.keyboard.press("Tab")
    page.keyboard.press("Tab")
    if not page.locator("#play").evaluate("b => b.matches(':focus-visible') && getComputedStyle(b).outlineStyle !== 'none'"):
        raise RuntimeError("Keyboard focus indicator missing on Play")
    check_button(page.locator("#play"))
    check_button(page.locator("#source button[aria-pressed=true]"))
    page.click("#play")
    page.wait_for_function("Number(document.getElementById('clock').value)>0")
    page.click("#play")
    page.locator("#clock").press("End")
    for actor in (1, 0):
        page.locator("#actor button").nth(actor).click()
        for source in (1, 0):
            page.locator("#source button").nth(source).click()
            if "4.00 / 4 s" not in page.locator("#timestamp").inner_text():
                raise RuntimeError("Comparison did not keep the same time")
            check(page, errors, path, f"{w}-end-{actor}-{source}")
    page.locator("#biteTab").press("ArrowRight")
    page.wait_for_selector("#families", state="visible")
    check(page, errors, path, f"{w}-families")
    # At minute 60 the two readings disagree. At 70 Belene leads on both.
    for minute, share_winner, shares, rates in [
            (60, "Lorilen", ("41%", "30%"), ("0.193", "0.355")),
            (70, "Belene", ("52%", "59%"), ("0.341", "0.627"))]:
        page.locator("#minute").get_by_role("button", name=str(minute), exact=True).click()
        for index, values, winner in [(0, shares, share_winner), (1, rates, "Belene")]:
            page.locator("#basis button").nth(index).click()
            rows = page.locator("#wildNote .row").all_inner_texts()
            if len(rows) != 2 or any(value not in row for value, row in zip(values, rows)):
                raise RuntimeError(f"Incorrect readings for minute {minute}: {rows}")
            if not page.locator("#basisNote").inner_text().startswith(winner):
                raise RuntimeError(f"Contradictory explanation for minute {minute}")
            check(page, errors, None, f"{w}-basis-{minute}-{index}")
    page.click("#contrast")
    if "Minute 100" not in page.locator("#wildNote").text_content():
        raise RuntimeError("Jump to the observed crossover failed")
    page.click("#contrast")
    page.evaluate("""for(const b of document.querySelectorAll('#minute button,#dose button,#single button'))
                      b.click()""")
    page.click("#recoveryTab")
    page.click("#reveal")
    page.wait_for_selector("#duration", state="visible")
    check(page, errors, path, f"{w}-recovery")
    page.evaluate("""for(const b of document.querySelectorAll('#rare button,#mix button,#draw button,#band button'))
                      b.click()""")
    check(page, errors, None, f"{w}-last")
    if requests != [file.as_uri()]:
        raise RuntimeError("Unexpected fetch " + str(requests))
    print(f"Passed {w} × {h}, {page.locator('#recoveryNote').inner_text()}")
    page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--screens", type=Path)
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(exist_ok=True, parents=True)

    with sync_playwright() as api:
        exe = next((p for p in (shutil.which("google-chrome"), shutil.which("chromium"),
                                api.chromium.executable_path) if p and Path(p).is_file()), None)
        with api.chromium.launch(executable_path=exe) as chrome:
            for width in (1360, 768, 390, 320):
                exercise(chrome, args.file.resolve(), (width, 870),
                         args.screens if width in (1360, 390) else None)
