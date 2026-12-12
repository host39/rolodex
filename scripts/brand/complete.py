"""Completes the Rolodex kit: PNGs at every size, favicon.ico, Android/Apple icons, social images, colour tokens.
python3 complete.py KIT_DIR Outfit.ttf Inter.ttf   (needs fonttools, cairosvg, Pillow)"""
import os, sys, re, json, shutil, io
import cairosvg
from PIL import Image
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
K, OUTFIT, INTER = sys.argv[1:4]
INK='#23303A'; PAPER='#F7F5F0'; INDEX='#6B97B8'; SAGE='#6FA287'; MUTED='#5B6670'
def P(*a): p=os.path.join(K,*a); os.makedirs(os.path.dirname(p),exist_ok=True); return p
def mv(name, *dest):
    src=os.path.join(K,name)
    if os.path.exists(src): shutil.move(src,P(*dest))
# 1. reorganise into the org kit's layout
for n in ['rolodex-icon-a-cards.svg','rolodex-icon-a-light.svg','rolodex-wordmark-light.svg','rolodex-wordmark-dark.svg','rolodex-lockup-light.svg','rolodex-lockup-dark.svg','rolodex-lockup-endorsed-light.svg','rolodex-lockup-endorsed-dark.svg','rolodex-monochrome.svg']:
    new=n.replace('rolodex-icon-a-cards','rolodex-icon').replace('rolodex-icon-a-light','rolodex-icon-light')
    mv(n,'logo','svg',new)
mv('rolodex-favicon.svg','icons','favicon.svg')
mv('rolodex-maskable.svg','icons','maskable.svg')
mv('rolodex-tokens.css','colors','tokens.css')
for z in ['rolodex-brand-kit.zip']:
    if os.path.exists(os.path.join(K,z)): os.remove(os.path.join(K,z))
read=lambda *a: open(os.path.join(K,*a)).read()
def png(svgtext, path, w, h=None, bg=None):
    cairosvg.svg2png(bytestring=svgtext.encode(), write_to=path, output_width=w, output_height=h or w, background_color=bg)
icon=read('logo','svg','rolodex-icon.svg'); fav=read('icons','favicon.svg'); mask=read('icons','maskable.svg')
# mark body without the tile, for full-bleed and avatar
mark=re.sub(r'^.*?<rect width="512" height="512" rx="112" fill="#23303A"/>','',icon,flags=re.S).replace('</svg>','').strip()
mark=re.sub(r'^<title>.*?</title>','',mark)
mark=re.sub(r'<metadata>.*?</metadata>','',mark,flags=re.S).strip()
def wrap(body,w=512,h=512,label='Rolodex'):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-label="{label}"><title>{label}</title>{body}</svg>\n'
# 2. app icons
for s in (16,32,48,64,128,256,512,1024):
    png(fav if s<=32 else icon, P('icons',f'icon-{s}.png'), s)
full=wrap(f'<rect width="512" height="512" fill="{INK}"/>{mark}')   # full bleed, iOS rounds the corners
open(P('icons','apple-touch-icon.svg'),'w').write(full)
png(full,P('icons','apple-touch-icon-180.png'),180)
for s in (192,512):
    png(icon,P('icons',f'android-chrome-{s}.png'),s)
    png(mask,P('icons',f'maskable-{s}.png'),s)
mono=read('logo','svg','rolodex-monochrome.svg')
open(P('icons','monochrome.svg'),'w').write(mono)
png(mono,P('icons','monochrome-432.png'),432)
ims=[]
for s in (16,32,48):
    b=io.BytesIO(); cairosvg.svg2png(bytestring=fav.encode(),write_to=b,output_width=s,output_height=s); ims.append(Image.open(io.BytesIO(b.getvalue())).convert('RGBA'))
ims[-1].save(P('icons','favicon.ico'),sizes=[(16,16),(32,32),(48,48)],append_images=ims[:-1])
# 3. logo PNGs (@2x of the SVG size, 1024 for square ones)
for n in os.listdir(P('logo','svg','x')[:-2]):
    t=read('logo','svg',n); w,h=[float(x) for x in re.search(r'width="([\d.]+)" height="([\d.]+)"',t).groups()]
    sc=1024/w if w==h else 4
    png(t,P('logo','png',n.replace('.svg','.png')),round(w*sc),round(h*sc))
# 4. social
def text_path(font,axes,txt,size,x0,base,track=0):
    f=instantiateVariableFont(TTFont(font),axes); gs=f.getGlyphSet(); cmap=f.getBestCmap(); s=size/f['head'].unitsPerEm
    pen=SVGPathPen(gs); x=x0
    for ch in txt:
        g=cmap[ord(ch)]; gs[g].draw(TransformPen(pen,(s,0,0,-s,x,base))); x+=gs[g].width*s+track
    return pen.getCommands(), x
av=wrap(f'<rect width="500" height="500" fill="{INK}"/><g transform="translate(250 250) scale(1.06) translate(-256 -252)">{mark}</g>',500,500)
open(P('social','github-avatar-500.svg'),'w').write(av); png(av,P('social','github-avatar-500.png'),500)
dots=''.join(f'<circle cx="{x}" cy="{y}" r="1.4" fill="#E3DED3"/>' for x in range(14,1280,28) for y in range(14,640,28))
wm,_=text_path(OUTFIT,{'wght':600},'rolodex',150,112,288,-1.5)
l1,_=text_path(INTER,{'wght':400,'opsz':24},'Contact management you own.',30,116,370)
l2,_=text_path(INTER,{'wght':400,'opsz':24},'Self-hosted, on a server you run.',30,116,414)
l3,_=text_path(INTER,{'wght':600,'opsz':14},'github.com/host39/rolodex',22,138,486)
ban=wrap(f'<rect width="1280" height="640" fill="{PAPER}"/>{dots}'
  f'<path d="{wm}" fill="{INK}"/><path d="{l1}" fill="#3A4650"/><path d="{l2}" fill="#3A4650"/>'
  f'<circle cx="122" cy="478" r="6" fill="{SAGE}"/><path d="{l3}" fill="{MUTED}"/>'
  f'<g transform="translate(852 168) scale(0.5625)"><rect width="512" height="512" rx="112" fill="{INK}"/>{mark}</g>',1280,640)
open(P('social','banner-1280x640.svg'),'w').write(ban); png(ban,P('social','banner-1280x640.png'),1280,640)
# 5. colours
tok={"color":{
 "index":{"value":"#6B97B8","usage":"Rolodex Index Blue: logo back card and large artwork only (2.9:1 on Paper, never text)"},
 "accent":{"light":"#3F6A88","dark":"#8DB6D3","usage":"Buttons, selection, links"},
 "accent-hover":{"light":"#33576F","dark":"#A9CAE1","usage":"Hover and pressed"},
 "accent-text":{"light":"#3F6A88","dark":"#8DB6D3","usage":"Accent words on the page background"},
 "on-accent":{"light":"#F7F5F0","dark":"#23303A","usage":"Text and icons on an accent fill"},
 "canvas":{"light":"#F7F5F0","dark":"#171E24","usage":"Page background"},
 "surface":{"light":"#FFFFFF","dark":"#23303A","usage":"Cards, dialogs"},
 "line":{"light":"#DCE3E8","dark":"#34424D","usage":"Borders, dividers"},
 "fg":{"light":"#23303A","dark":"#ECE9E2","usage":"Body text"},
 "muted":{"light":"#5B6670","dark":"#A3ABB3","usage":"Secondary text"},
 "ok":{"light":"#47735C","dark":"#8FC3A2","usage":"Success (Host39 Sage, darkened for text)"},
 "danger":{"light":"#A54E32","dark":"#F0907A","usage":"Errors, delete (Host39 Ember, darkened for text)"},
 "host39":{"ink":"#23303A","paper":"#F7F5F0","ember":"#E07A5F","sage":"#6FA287","mist":"#DCE3E8"}},
 "font":{"heading":"Outfit","body":"Inter"}}
json.dump(tok,open(P('colors','tokens.json'),'w'),indent=2)
sw=[('Index Blue','#6B97B8',INK),('Accent','#3F6A88',PAPER),('Accent dark','#8DB6D3',INK),('Ink','#23303A',PAPER),('Paper','#F7F5F0',INK),('Mist','#DCE3E8',INK),('Sage','#6FA287',INK),('Ember','#E07A5F',INK)]
body=f'<rect width="1200" height="300" fill="{PAPER}"/>'
for i,(n,h,fg) in enumerate(sw):
    x=24+i*146
    lab,_=text_path(INTER,{'wght':600,'opsz':14},n,17,x+14,220); hx,_=text_path(INTER,{'wght':400,'opsz':14},h,15,x+14,248)
    body+=f'<rect x="{x}" y="24" width="134" height="252" rx="16" fill="{h}" stroke="#DCE3E8"/><path d="{lab}" fill="{fg}"/><path d="{hx}" fill="{fg}"/>'
pal=wrap(body,1200,300,'Rolodex palette'); open(P('colors','palette.svg'),'w').write(pal); png(pal,P('colors','palette.png'),1200,300)
print('done')
