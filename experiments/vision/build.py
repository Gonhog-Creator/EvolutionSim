"""Create a local, self-contained optics study. Requires rustup target add wasm32-unknown-unknown."""
import base64
from pathlib import Path
import subprocess
import tempfile

here = Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as work:
    wasm = Path(work) / "optics.wasm"
    subprocess.run(["rustc", "--edition", "2024", "-O", "--target", "wasm32-unknown-unknown",
                    "-C", "strip=symbols", "--crate-type=cdylib", str(here / "web.rs"),
                    "-o", str(wasm)], check=True)
    template = (here / "index.in.html").read_text(encoding="utf-8")
    Path("EvolutionSim-Optics.html").write_text(
        template.replace("{{WASM}}", base64.b64encode(wasm.read_bytes()).decode("ascii")),
        encoding="utf-8")
