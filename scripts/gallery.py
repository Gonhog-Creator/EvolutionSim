"""Render scripted Bevy preview scenes and collect a visual review sheet."""
from pathlib import Path
import os, subprocess, shutil, sys
from PIL import Image, ImageDraw, ImageOps

ROOT = Path(__file__).resolve().parents[1]
SCENES = dict(creatures="creatures", plants="plants", world="world", tiles="tiles", ui="ui_gallery", swimmers="swimmers", menu="menu", worldgen="worldgen", reef="reef")

def contact_sheet(paths, output):
    sheet = Image.new('RGB', (1280, 392*((len(paths)+1)//2)), '#091624')
    draw = ImageDraw.Draw(sheet)
    for i, path in enumerate(paths):
        x, y = (i%2)*640, (i//2)*392
        with Image.open(path) as img:
            thumb = ImageOps.contain(img.convert('RGB'), (640,360), Image.Resampling.LANCZOS)
            sheet.paste(thumb, (x+(640-thumb.width)//2,y+26))
            draw.text((x+12,y+5),path.stem.upper(),fill='#83dfce')
    sheet.save(output)

def main():
    out = ROOT/'target'/'gallery'
    out.mkdir(parents=True,exist_ok=True)
    cargo = shutil.which('cargo') or str(Path.home()/'.cargo/bin/cargo.exe')
    scenes = sys.argv[1:] or list(SCENES)
    if set(scenes)-SCENES.keys():
        sys.exit('Choose from '+', '.join(SCENES))
    binaries = {s:'render_'+('menu' if s=='worldgen' else s) for s in scenes}
    args = [v for binary in sorted(set(binaries.values())) for v in ['--bin', binary]]
    subprocess.run([cargo,'build','--locked','--release',*args],cwd=ROOT,check=True)
    paths = []
    config = out/'assets/config'
    config.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(ROOT/'assets/config/settings.ron',config/'settings.ron')
    for scene in scenes:
        path = out/'test_output'/(SCENES[scene]+'.png')
        path.unlink(missing_ok=True)
        exe = ROOT/'target/release'/(binaries[scene]+('.exe' if os.name=='nt' else ''))
        log = out/(scene+'.log')
        extra = [scene,str(path)] if binaries[scene]=='render_menu' else []
        with log.open('w') as f:
            subprocess.run([exe,*extra],cwd=out,env=dict(os.environ,BEVY_ASSET_ROOT=str(ROOT),RUST_LOG='error'),stdout=f,stderr=subprocess.STDOUT,check=True,timeout=100)
        if not path.exists() or 'ERROR' in log.read_text(errors='replace'):
            sys.exit('Review '+str(log))
        with Image.open(path) as frame:
            if max(hi-lo for lo,hi in frame.convert("RGB").getextrema()) < 10:
                sys.exit("Blank frame: "+str(path))
        paths.append(path)
    contact_sheet(paths,out/'overview.png')
    print(out/'overview.png')

if __name__ == '__main__':
    main()
