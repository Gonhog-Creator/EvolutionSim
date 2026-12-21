"""Bake the continuous mantle, ray fins and tails used by the desktop composer."""
import numpy as np
from PIL import Image
from pathlib import Path

# One shared texture. Each 384x160 cell uses a local surface coordinate system.
W,H=384,160
y,x=np.mgrid[:H,:W]
u=(x+0.5)/W
v=(y+0.5)/H*2-1
atlas=np.zeros((H*5,W*4,4),dtype=np.uint8)
def cell(col,row,light,alpha):
    # Cool shadows with a warm nacreous ridge.
    rgb=np.stack([light*1.08-0.07,light,light*.84+.16],axis=-1)
    pixels=np.dstack((rgb,alpha))
    atlas[row*H:(row+1)*H,col*W:(col+1)*W]=(pixels.clip(0,1)*255).astype('uint8')

def glow(x,width):
    return np.exp(-(x/width)**2)

for style in range(4):
    # Peduncle, shoulder and snout share one envelope.
    radius=np.interp(u,[0,.14,.32,.52,.68,.79,.9,.97,1],[
        [.12,.26,.54,.84,.98,.96,.79,.49,0],
        [.13,.20,.38,.58,.76,.82,.71,.39,0],
        [.09,.14,.27,.68,.99,.86,.48,.21,0],
        [.13,.34,.46,.50,.56,.59,.56,.43,0]][style])
    z=v/radius
    edge=abs(z)
    base=.30+.55*np.sqrt(np.maximum(0,1-z*z))-.14*z
    for pattern in range(3):
        phase=u*(8+style)-.23*z*z+.08*np.sin(7*z)
        if pattern==0:
            mark=glow(np.sin(phase*np.pi),.52)*.38
        elif pattern==1:
            d=np.hypot(((u*7)%1-.5)*2,(edge-.44)*4)
            mark=.44*glow(d,.46)-.21*glow(d-.56,.09)
        else:
            mark=.4*glow(edge-.37-.1*np.sin(u*23),.14)+.19*glow(np.sin(phase*np.pi),.27)
        light=base-mark*np.clip((.8-u)*12,0,1)
        # Staggered crescents follow the contour instead of screen coordinates.
        band=(z+1)*6
        arc=(u*27+.5*(np.floor(band)%2)+.85*(band%1-.5)**2)%1
        light+=.14*glow(arc-.30,.09)*(u<.76)
        light+=.22*glow(z+.29,.09)+.24*glow(z+.76,.045)
        light-=.34*glow(edge-.965,.047)
        light-=.27*glow(u-.778-.046*z*z,.009)*(edge<.85)
        light+=.18*glow(u-.793-.046*z*z,.007)
        cell(style,pattern,light,(1-edge)*65)
    # The trailing edge is cut away between the lobes on forked tails.
    reach=1-u
    width=[.14+.82*np.sin(reach*2.25),.13+.87*reach,.08+.24*u,.16+.83*reach][style]
    tip=[.97-.34*v*v,.47+.58*abs(v),1,.94-.14*v*v+.042*np.cos(23*v)][style]
    ray=np.arctan2(v,reach+.12)
    vein=glow(np.sin(ray*15),.23)
    cell(style,3,.54+.34*vein+.22*glow(reach-tip,.04)+.13*u,
        np.minimum(width-abs(v),tip-reach)*55*(1 if style==2 else .92))
    # Fins point aft. Root at bottom, reflected for opposite flank.
    t=(1-v)*.5
    mid=.71-t*[.40,.56,.31,.45][style]
    half=[.29,.25,.33,.32][style]*np.maximum(0,1-t*t)**[.48,1.1,.6,.7][style]
    if style==2: half*=.92+.08*np.cos(32*t)
    d=(u-mid)/(half+.0001)
    cell(style,4,.58+.34*glow(np.sin(d*14),.25)+.23*glow(d-.8,.15),
        np.minimum((1-abs(d))*14,1)*(.94-.26*t))
Image.fromarray(atlas).save(Path(__file__).resolve().parents[1]/'assets/creatures/mantles.png')
