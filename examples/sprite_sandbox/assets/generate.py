"""Original procedural forest tiles. Run with Python 3, no dependencies."""
from pathlib import Path
import math, struct, random, json, zlib
root = Path(__file__).parent
random.seed(42)
rand = random.randint
pick = random.choice

def save(name, rows):
    def u(n):
        return struct.pack(">I", n)
    def chunk(tag, data):
        return u(len(data)) + tag + data + u(zlib.crc32(tag+data))
    raw = b"".join(b"\0" + b"".join(row) for row in rows)
    header = u(len(rows[0])) + u(len(rows)) + bytes([8,6,0,0,0])
    (root / (name+".png")).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b'IHDR',header)
        + chunk(b'IDAT',zlib.compress(raw,9)) + chunk(b'IEND',b''))

def dot(x,y,c):
    if 0<=x<w and 0<=y<h:
        pixels[y][x]=bytes.fromhex(c+("ff" if len(c)==6 else ""))

def oval(x,y,a,b,c):
    for j in range(-b,b+1):
        for i in range(-a,a+1):
            if (i/a)**2+(j/b)**2<=1:
                dot(x+i,y+j,c)

w,h=512,320
pixels=[[bytes.fromhex("689657ff")]*w for _ in range(h)]
for _ in range(4200):
    x,y=rand(0,w),rand(0,h)
    oval(x,y,rand(1,9),rand(1,4),pick(["699757","729e58","639255","679557"]))
for _ in range(6300):
    x,y=rand(0,w),rand(0,h)
    dot(x,y,"508553")
    dot(x+1,y-1,pick(["92b954","7daa59","94b55f"]))
for y in range(0,h,6):
    for x in range(0,w,9):
        a,b=x+rand(-2,2),y+rand(-1,1)
        if min(abs(a-256-24*math.sin((y-160)/35)),abs(b-160-12*math.sin((x-256)/38)))<rand(11,21):
            oval(a,b+1,5,3,"746e52")
            oval(a,b,5,3,pick(["bcaa7c","ae9f74","a69872","c6b385"]))
            oval(a-1,b-2,3,1,"d4c194")
save("meadow",pixels)
w=h=48
atlas=[[] for _ in range(h)]
regions={}
for k,name in enumerate(["oak","ash","bush","rock","flowers","hero","mushroom","fern"]):
    pixels=[[bytes(4)]*w for _ in range(h)]
    oval(25,41,[19,18,12,10,5,8,6,6][k],4,"152e385c")
    if k<3:
        if k<2:
            for i,c in enumerate(["293b36","513c32","876345","a97a4e","644537","442f2e","2a3031"]):
                for y in range(21,42):
                    dot(21+i,y,c)
            oval(21,41,3,1,"543f32")
        colors=(["163d3b","21564a","36754b","579348","86af51","a3c35a"] if k!=1 else
                ["173c40","23534c","346857","43866a","62a570","93bd68"])
        for j in range(4 if k<2 else 1):
            r=17-3*j if k<2 else 10
            y=(25-5*j if k<2 else 34)
            oval(24,y,r+3,r//2+2,colors[0])
            for i in range(24):
                dx=rand(-r,r)
                a,b=24+dx,y+rand(-4,4)+abs(dx)//5
                t=min(4,max(1,2+j//2+rand(-1,1)-dx//9))
                oval(a,b,4,4,colors[t-1])
                oval(a-1,b-2,4,3,colors[t])
                oval(a-2,b-4,2,1,colors[t+1])
    elif k==3:
        for i,c in enumerate(["364744","677470","8b9480","c0bba0"]):
            oval(24-i,37-i,9-i,6-i,c)
        oval(30,40,4,2,"566358")
    elif k==5:
        palette=dict(o="202e39",r="bb403c",a="f27043",y="ffcc65",b="396481",s="ffd3a0",w="fff4cc")
        for y,row in enumerate([
            "    ooooo    ","   oaaayao   ","  oayaaaarao "," oayaaaarrro "," oaarooooorro",
            " oraossswsoro"," orososoosoro"," oroossssorro","  orrrrrrrro "," orryyaaaabo ",
            "orrobbybbbos o","oroobbbbbboo ","oo oooooooo  ","   oo    oo  "]):
            for x,ch in enumerate(row):
                if ch in palette:
                    for dx in range(2):
                        for dy in range(2):
                            dot(11+x*2+dx,14+y*2+dy,palette[ch])
    else:
        for i in range(5):
            x,y=rand(18,30),rand(34,40)
            oval(x,y,1,3,"427041")
            oval(x-1,y-3,2,1,"92bb60")
            if k!=7:
                oval(x,y-5,2,2,"d45539" if k==6 else "fff4ac")
                dot(x,y-6,"ffdf73")
    save(name,pixels)
    for row,tile in zip(atlas,pixels):
        row.extend(tile)
    regions[name]=dict(x=k*w,y=0,width=w,height=h)
save("forest",atlas)
(root/"forest.json").write_text(json.dumps(dict(texture="forest.png",regions=regions),indent=2)+"\n")
