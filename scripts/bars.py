"""Makes photos of bar codes that are crooked, small, dark or blurred, for bars.mjs. Needs python-barcode and Pillow.
Usage: bars.py <folder>"""
import pathlib, sys
import barcode, random
from barcode.writer import ImageWriter
from PIL import Image, ImageFilter, ImageDraw, ImageEnhance
random.seed(4); n=0
out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
def one(kind,val):
    c=barcode.get_barcode_class(kind)(val,writer=ImageWriter(),**({'add_checksum':False} if kind=='code39' else {}))
    return c.render({'module_width':.3,'module_height':12,'quiet_zone':4,'font_size':8,'text_distance':4}).convert('L')
codes=[('upca','04590189392','045901893924'),('ean13','400638133393','4006381333931'),('code128','WPW10321304','WPW10321304'),('code128','12345678','12345678'),('code39','WP3392519','WP3392519'),('code128','DC47-00019A','DC47-00019A')]
for kind,val,want in codes:
    im=one(kind,val)
    for name,deg,w,blur,noise in [('flat',0,700,0,0),('tilt',6,640,1,8),('side',90,600,1,6),('down',180,560,1.2,10),('small',3,420,.8,6),('far',-4,900,2,14)]:
        big=Image.new('L',(1500,2000),random.randint(120,190)); d=ImageDraw.Draw(big)
        for _ in range(40): x,y=random.randint(0,1500),random.randint(0,2000); d.rectangle([x,y,x+random.randint(5,200),y+random.randint(5,60)],fill=random.randint(20,240))
        s=im.resize((w,int(im.height*w/im.width)),Image.LANCZOS); m=Image.new('L',s.size,255).rotate(deg,expand=True); s=s.rotate(deg,expand=True,fillcolor=255,resample=Image.BICUBIC)
        big.paste(s,(750-s.width//2+random.randint(-60,60),1000-s.height//2+random.randint(-90,90)),m)
        g=Image.linear_gradient('L').resize(big.size); big=Image.composite(big,ImageEnhance.Brightness(big).enhance(.55),g)
        if blur: big=big.filter(ImageFilter.GaussianBlur(blur))
        if noise: big=Image.blend(big,Image.effect_noise(big.size,noise*8),.06)
        big.save(f"{out}/{kind}{n:02d}_{want.replace('-','~')}_{name}.jpg",quality=82); n+=1
# nothing to read
Image.effect_noise((900,1200),90).convert('L').save(f'{out}/z99_null_none.jpg')
