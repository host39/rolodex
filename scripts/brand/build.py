import os, sys, math
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
"""Builds the Rolodex logo SVGs from one geometry.  python3 build.py OUT_DIR Outfit.ttf  (needs fonttools)"""
OUT=sys.argv[1]; FONT=sys.argv[2]; os.makedirs(OUT,exist_ok=True)
INK='#23303A'; PAPER='#F7F5F0'; EMBER='#E07A5F'; MIST='#DCE3E8'; INDEX='#6B97B8'; INDEX_D='#8DB6D3'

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

# ---- Option A: card stack (recommended)
def markA(card=PAPER, back=INDEX, cut=INK, detail=True):
    b=[]
    b.append(f'<rect x="150" y="110" width="252" height="190" rx="28" fill="{back}" transform="rotate(-8 276 205)"/>')
    b.append(f'<rect x="104" y="170" width="304" height="212" rx="34" fill="{card}"/>')
    b.append(f'<circle cx="220" cy="382" r="19" fill="{cut}"/><circle cx="292" cy="382" r="19" fill="{cut}"/>')
    b.append(f'<circle cx="188" cy="246" r="31" fill="{cut}"/>')
    b.append(f'<path d="M136 334C136 302 159 284 188 284C217 284 240 302 240 334Z" fill="{cut}"/>')
    if detail:
        b.append(f'<rect x="268" y="232" width="104" height="20" rx="10" fill="{cut}"/>')
        b.append(f'<rect x="268" y="274" width="68" height="20" rx="10" fill="{cut}"/>')
    return ''.join(b)
def tile(fill=INK, rx=112, full=False):
    return f'<rect width="512" height="512" fill="{fill}"/>' if full else f'<rect width="512" height="512" rx="{rx}" fill="{fill}"/>'

# ---- Option B: the wheel (rotary file seen from the side)
def markB():
    b=[]; hx,hy=256,318
    b.append(f'<rect x="170" y="372" width="172" height="40" rx="20" fill="{INDEX}"/>')
    b.append(f'<rect x="246" y="318" width="20" height="64" fill="{INDEX}"/>')
    for i,a in enumerate([-72,-48,-24,0,24,48,72]):
        fill = PAPER
        b.append(f'<rect x="{hx-26}" y="{hy-196}" width="52" height="150" rx="14" fill="{fill}" transform="rotate({a} {hx} {hy})"/>')
    b.append(f'<circle cx="{hx}" cy="{hy}" r="34" fill="{INDEX}"/><circle cx="{hx}" cy="{hy}" r="13" fill="{INK}"/>')
    return ''.join(b)

# ---- Option C: line card
def markC():
    sw=22
    b=[]
    b.append(f'<path d="M166 150 L 372 121 A 24 24 0 0 1 399 141 L 404 176" fill="none" stroke="{INDEX}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"/>')
    b.append(f'<rect x="114" y="180" width="284" height="194" rx="30" fill="none" stroke="{PAPER}" stroke-width="{sw}"/>')
    b.append(f'<circle cx="190" cy="248" r="26" fill="none" stroke="{PAPER}" stroke-width="{sw}"/>')
    b.append(f'<path d="M146 326C150 304 167 292 190 292C213 292 230 304 234 326" fill="none" stroke="{PAPER}" stroke-width="{sw}" stroke-linecap="round"/>')
    b.append(f'<path d="M276 246H356M276 290H326" stroke="{PAPER}" stroke-width="{sw}" stroke-linecap="round"/>')
    b.append(f'<path d="M220 374V352M292 374V352" stroke="{PAPER}" stroke-width="{sw}" stroke-linecap="round"/>')
    return ''.join(b)

files={}
files['rolodex-icon-a-cards.svg']=svg(512,512,tile()+markA(),'Rolodex')
files['rolodex-icon-b-wheel.svg']=svg(512,512,tile()+markB(),'Rolodex')
files['rolodex-icon-c-line.svg']=svg(512,512,tile()+markC(),'Rolodex')
files['rolodex-icon-a-light.svg']=svg(512,512,tile(PAPER)+markA(card='#FFFFFF',back=INDEX,cut=INK).replace(f'fill="#FFFFFF"','fill="#FFFFFF" stroke="#23303A" stroke-width="0"'),'Rolodex')
# light tile variant: ink card on paper
files['rolodex-icon-a-light.svg']=svg(512,512,tile(PAPER)+markA(card=INK,back=INDEX,cut=PAPER),'Rolodex')
# favicon: no text lines, bigger shapes, scaled up a little
fav=tile(rx=120)+f'<g transform="translate(256 262) scale(1.12) translate(-256 -262)">'+markA(detail=False)+'</g>'
files['rolodex-favicon.svg']=svg(512,512,fav,'Rolodex')
# maskable: full bleed, content inside the 80% safe circle
files['rolodex-maskable.svg']=svg(512,512,tile(full=True)+'<g transform="translate(256 256) scale(0.8) translate(-256 -252)">'+markA()+'</g>','Rolodex')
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
def lockup(fg, tilefill=INK):
    s=ICON/512
    m=markA() if tilefill==INK else markA(card=INK,back=INDEX,cut=PAPER)
    g=f'<g transform="scale({s})">{tile(tilefill)}{m}</g>'
    wd2,ww=text_path('rolodex',600,WM_SIZE,ICON+gap,base,track=-1)
    body=g+f'<path d="{wd2}" fill="{fg}"/>'
    width=ICON+gap+math.ceil(ww-(ICON+gap))+4
    return svg(width,ICON,body,'Rolodex')
files['rolodex-lockup-light.svg']=lockup(INK)
files['rolodex-lockup-dark.svg']=lockup(PAPER,tilefill=PAPER)
for n,c in files.items(): open(os.path.join(OUT,n),'w').write(c)
print('\n'.join(sorted(files)))
