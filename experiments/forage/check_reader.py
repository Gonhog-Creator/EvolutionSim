"""Smoke test the offline field notes using an installed Chromium browser."""
import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TEST = r"""
<script>
const errors = [];
function check(v, detail){if(!v) errors.push(detail)}
const setSelection=(key,v)=>{el(key).value=v;el(key).dispatchEvent(new Event("change"))};
function visible(){return document.documentElement.scrollWidth<=innerWidth}
for(const seed of Object.keys(db.long)){
  setSelection("world", seed);
  for(const cutoff of Object.keys(db.long[seed])){
    document.querySelector('[data-value="'+cutoff+'"]').click();
    for(const t of [20,21,60,120]){
      el("time").value=t;
      el("time").dispatchEvent(new Event("input"));
      const point=db.long[seed][cutoff].h[t-20];
      check(el("stamp").textContent==="Min "+t, "scrubber");
      check(el("readout").querySelector("b").textContent===String(point[0]), "head count");
      check(el("endings").querySelectorAll(".chosen").length===1, "rule");
      check(visible(),"history overflow at "+innerWidth);
    }
  }
}
for(const batch of ["short","repeat"]){
  setSelection("duration",batch);
  for(const layout of Object.keys(db[batch])){
    document.querySelector('[data-value="'+layout+'"]').click();
    for(const seed of Object.keys(db[batch][layout])){
      setSelection("sample",seed);
      check(el("meals").children.length===(layout==="native"?3:2),"arms");
      check(visible(),"meal overflow at "+innerWidth);
    }
  }
}
check(!/NaN|undefined/.test(document.body.innerText),"unset values");
check(performance.getEntriesByType("resource").length===0,"external dependency");
document.title=errors.length?"FAIL "+JSON.stringify(errors):"CHECKED";
</script>
"""


def test(browser, folder, shots):
    source = (HERE / "watch.html").read_text(encoding="utf8")
    raw = source.split('id="measurements" type="application/json">')[1].split("</script>")[0]
    assert set(json.loads(raw)) == {"short", "long", "repeat"}
    page = folder / "check.html"
    page.write_text(source.replace("</html>", TEST + "</html>"), encoding="utf8")
    for width, height in [(1280, 1950), (390, 2360), (320, 2600)]:
        args = [browser, "--headless", "--disable-gpu", "--disable-background-networking",
                "--no-first-run", f"--user-data-dir={folder / 'profile'}",
                f"--window-size={width},{height}"]
        doc = subprocess.check_output([*args, "--dump-dom", page.as_uri()], text=True, timeout=40)
        if "<title>CHECKED</title>" not in doc:
            raise RuntimeError(doc.partition("<title>")[2].partition("</title>")[0])
        print(f"Checked all worlds at {width}px")
        if shots:
            shots.mkdir(exist_ok=True, parents=True)
            subprocess.run([*args, f"--screenshot={shots.resolve() / f'field-{width}.png'}",
                            (HERE / "watch.html").as_uri()], check=True, timeout=40)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--browser", default=shutil.which("google-chrome") or shutil.which("chromium"))
    cli.add_argument("--screenshots", type=Path)
    opts = cli.parse_args()
    if not opts.browser:
        cli.error("choose a local Chromium executable with --browser")
    with tempfile.TemporaryDirectory() as tmp:
        test(opts.browser, Path(tmp), opts.screenshots)
