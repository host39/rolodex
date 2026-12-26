import os, sys, math
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
"""Builds the Rolodex logo SVGs from one geometry.  python3 build.py OUT_DIR Outfit.ttf  (needs fonttools)"""
OUT=sys.argv[1]; FONT=sys.argv[2]; os.makedirs(OUT,exist_ok=True)
INK='#23303A'; PAPER='#F7F5F0'
# Logo colours: cobalt card, gold back card. The main logo has no box; the square version has an off-white tile.
TILE='#F6F3EC'
CARD='#3A5BB8'; INDEX='#EBC05C'; PERSON='#FFFDF8'; LINES='#F3D58C'

def text_path(txt, wght, size, x0=0, base=0, track=0):
    f=TTFont(FONT); f=instantiateVariableFont(f,{'wght':wght})
    gs=f.getGlyphSet(); cmap=f.getBestCmap(); upm=f['head'].unitsPerEm; s=size/upm
    pen=SVGPathPen(gs); x=x0
    for ch in txt:
        g=cmap[ord(ch)]
        tp=TransformPen(pen,(s,0,0,-s,x,base)); gs[g].draw(tp)
        x+=gs[g].width*s+track
    return pen.getCommands(), x-track

def svg(w,h,body,title='Rolodex',vb=None):
    vb=vb or f'0 0 {w} {h}'
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{vb}" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>\n'

# ---- the mark: a contact card in front of a second card that leans back
# front card with the two Rolodex notches cut out of its lower edge
FRONT=('M138 170H374A34 34 0 0 1 408 204V348A34 34 0 0 1 374 382H311A19 19 0 0 0 273 382'
       'H239A19 19 0 0 0 201 382H138A34 34 0 0 1 104 348V204A34 34 0 0 1 138 170Z')
def markA(detail=True):
    b=[]
    b.append(f'<rect x="150" y="110" width="252" height="190" rx="28" fill="{INDEX}" transform="rotate(-8 276 205)"/>')
    b.append(f'<path d="{FRONT}" fill="{CARD}"/>')
    b.append(f'<circle cx="188" cy="246" r="31" fill="{PERSON}"/>')
    b.append(f'<path d="M136 334C136 302 159 284 188 284C217 284 240 302 240 334Z" fill="{PERSON}"/>')
    if detail:
        b.append(f'<rect x="268" y="232" width="104" height="20" rx="10" fill="{LINES}"/>')
        b.append(f'<rect x="268" y="274" width="68" height="20" rx="10" fill="{LINES}"/>')
    return ''.join(b)
# the drawing spans 306.5 x 285 units around (257.25, 239.5)
def placed(scale, detail=True, at=256):
    return f'<g transform="translate({at} {at}) scale({scale}) translate(-257.25 -239.5)">{markA(detail)}</g>'
FILL=1.57      # mark fills 94% of a square file
FAVFILL=1.637  # favicon fills 98%
SAFE=0.798     # inside the maskable / adaptive icon safe zone

files={}
files['rolodex-icon-a-cards.svg']=svg(512,512,placed(FILL),'Rolodex')
# square version, for sites that need a square picture
files['rolodex-icon-square.svg']=svg(512,512,f'<rect width="512" height="512" rx="112" fill="{TILE}"/>'+markA(),'Rolodex')
# favicon: no text lines, scaled up a little
files['rolodex-favicon.svg']=svg(512,512,placed(FAVFILL,detail=False),'Rolodex')
# maskable: platforms that force a background get plain white, mark inside the safe zone
files['rolodex-maskable.svg']=svg(512,512,'<rect width="512" height="512" fill="#FFFFFF"/>'+placed(SAFE),'Rolodex')
# monochrome (Android themed icon / print): mark only, one colour, holes knocked out
CARD_HOLES=('M138 170H374A34 34 0 0 1 408 204V348A34 34 0 0 1 374 382H311A19 19 0 0 0 273 382H239A19 19 0 0 0 201 382H138A34 34 0 0 1 104 348V204A34 34 0 0 1 138 170Z'
  'M219 246A31 31 0 1 1 157 246A31 31 0 1 1 219 246Z'
  'M136 334C136 302 159 284 188 284C217 284 240 302 240 334Z'
  'M278 232H362A10 10 0 0 1 362 252H278A10 10 0 0 1 278 232Z'
  'M278 274H326A10 10 0 0 1 326 294H278A10 10 0 0 1 278 274Z')
mono_body=(f'<defs><clipPath id="top"><rect width="512" height="154"/></clipPath></defs>'
  f'<g clip-path="url(#top)"><rect x="150" y="110" width="252" height="190" rx="28" fill="{INK}" transform="rotate(-8 276 205)"/></g>'
  f'<path d="{CARD_HOLES}" fill="{INK}" fill-rule="evenodd"/>')
files['rolodex-monochrome.svg']=svg(512,512,mono_body,'Rolodex')

# wordmark + lockups
WM_SIZE=96; base=78
d,wd=text_path('rolodex',600,WM_SIZE,0,base,track=-1)
W=math.ceil(wd)+4
files['rolodex-wordmark-light.svg']=svg(W,104,f'<path d="{d}" fill="{INK}"/>','Rolodex')
files['rolodex-wordmark-dark.svg']=svg(W,104,f'<path d="{d}" fill="{PAPER}"/>','Rolodex')
ICON=104; gap=28
def lockup(fg):
    s=ICON/512
    g=f'<g transform="scale({s})">{placed(FILL)}</g>'
    wd2,ww=text_path('rolodex',600,WM_SIZE,ICON+gap,base,track=-1)
    body=g+f'<path d="{wd2}" fill="{fg}"/>'
    width=ICON+gap+math.ceil(ww-(ICON+gap))+4
    return svg(width,ICON,body,'Rolodex')
files['rolodex-lockup-light.svg']=lockup(INK)
files['rolodex-lockup-dark.svg']=lockup(PAPER)
for n,c in files.items(): open(os.path.join(OUT,n),'w').write(c)
print('\n'.join(sorted(files)))
